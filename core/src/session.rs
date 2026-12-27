//! A console with its debugger, its last minute, and its symbols: what an
//! app, an agent or the command line drives. Anything that isn't needed
//! every frame is a named command, in and out as JSON.

use crate::board::HZ;
use crate::cart::{Boot, Cart, Turn, TURNS};
use crate::console::{Console, Setup, Stop, MODELS};
use crate::debug::{self, Breakpoint, Debugger, Goal, Kind, Reason, View, KINDS, SOURCES};
use crate::pads::BUTTONS;
use crate::rewind::Rewinder;
use crate::symbols::Symbols;
use crate::{asm, disasm, expr, inspect, names, png};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

struct Kept {
    state: Vec<u8>,
    at: u64,
}

pub struct Session {
    pub console: Console,
    pub debug: Debugger,
    pub rewind: Rewinder,
    pub symbols: Symbols,
    snapshots: BTreeMap<String, Kept>,
    path: PathBuf,
    /// The names of what's in a program that was assembled, which come back if symbols are cleared.
    source: Option<asm::Program>,
    /// The picture the right way up, if it's been turned.
    view: Vec<u32>,
}

type Answer = Result<Value, String>;

/// Whether a file's a program to be assembled, by its name.
fn is_source(p: &Path) -> bool {
    p.extension().is_some_and(|e| ["asm", "s"].iter().any(|x| e.eq_ignore_ascii_case(x)))
}
/// A program from its source: where each part of it went, and it as a cartridge.
fn build(p: &Path) -> Result<(asm::Program, Cart), String> {
    let made = asm::assemble_file(p, &expr::Nothing)?;
    let mut cart = made.cart();
    if made.title.is_empty() {
        cart.title = p.file_stem().unwrap_or_default().to_string_lossy().into();
    }
    Ok((made, cart))
}
/// Someone's own boot ROM, if there's one said.
fn boot(a: &Value) -> Result<Option<Arc<Boot>>, String> {
    a["boot"].as_str().filter(|p| !p.is_empty()).map(|p| Boot::open(Path::new(p)).map(Arc::new)).transpose()
}
/// Which way up it's shown: none of them, if that's for the cartridge to say.
fn turn(a: &Value) -> Result<Option<Turn>, String> {
    match a["turn"].as_str().unwrap_or("") {
        "" | "auto" => Ok(None),
        t => TURNS.iter().find(|x| x.0 == t).map(|x| Some(x.1)).ok_or_else(|| format!("“{t}” isn’t a way to turn it: it’s auto, {}.", TURNS.map(|t| t.0).join(", "))),
    }
}
fn choice<T: Copy>(a: &Value, key: &str, from: &[(&str, T)]) -> Result<T, String> {
    let k = a[key].as_str().filter(|r| !r.is_empty()).unwrap_or(from[0].0);
    from.iter().find(|x| x.0 == k).map(|x| x.1).ok_or_else(|| format!("“{k}” isn’t one it can be: it’s {}.", from.iter().map(|x| x.0).collect::<Vec<_>>().join(", ")))
}

impl Session {
    /// From a description: a cartridge, a program or its source at `path`; which `console`: "auto", "lynx1" or "lynx2"; how its picture's
    /// to be turned, `turn`: "auto", "none", "right", "left" or "over"; and where there's a `boot` ROM to use instead of ours.
    pub fn new(a: &Value) -> Result<Session, String> {
        let path = PathBuf::from(text(a, "path")?);
        let setup = Setup { model: choice(a, "console", &MODELS)?, turn: turn(a)?, boot: boot(a)? };
        let (cart, source) = if is_source(&path) {
            let (p, cart) = build(&path)?;
            (cart, Some(p))
        } else {
            (Cart::open(&path)?, None)
        };
        let console = Console::new(Arc::new(cart), setup);
        let mut s = Session { symbols: Symbols::default(), console, debug: Debugger::default(), rewind: Rewinder::default(), snapshots: BTreeMap::new(), path, source, view: vec![] };
        s.names();
        if s.source.is_none() {
            // Symbols that are beside it, called what it's called.
            for e in ["dbg", "sym", "lbl", "map"] {
                let f = s.path.with_extension(e);
                if f.is_file() && s.symbols.load(&f).is_ok() {
                    break;
                }
            }
        }
        Ok(s)
    }
    /// The names it has of itself: those in its source.
    fn names(&mut self) {
        if let Some(p) = &self.source {
            self.symbols.take(p);
        }
    }

    /// Runs for up to so many clocks, or until a frame ends or the debugger stops it.
    pub fn run(&mut self, clocks: u64) -> Stop {
        let c = &mut self.console;
        self.rewind.truncate(c.board.now);
        self.rewind.capture_if_due(c);
        let target = c.board.now + clocks;
        let stop = if self.debug.active() {
            let stop = self.debug.run(c, target, &self.symbols);
            if stop == Stop::Debugger {
                // Going on from here doesn't stop here again.
                self.debug.pass = c.board.now;
            }
            stop
        } else {
            c.run(target)
        };
        c.settle();
        if stop == Stop::Debugger {
            c.compose();
        }
        stop
    }

    /// The last whole picture, the right way up: how wide, how high, and its dots.
    pub fn picture(&mut self) -> (usize, usize, &[u32]) {
        if self.console.board.turn == Turn::None {
            let f = &self.console.board.mikey.frame;
            return (f.width, f.height, &f.pixels);
        }
        let (w, h, px) = self.console.picture();
        self.view = px.into_owned();
        (w, h, &self.view)
    }

    pub fn input(&mut self, buttons: u16) {
        self.rewind.input(&mut self.console, buttons & 0x1FF);
    }

    /// Something from outside changed the machine: the past before it still leads up to it, but doesn't lead past it.
    fn changed(&mut self) {
        self.rewind.truncate(self.console.board.now);
        self.rewind.capture(&mut self.console, true);
        self.debug.refresh(&mut self.console.board);
    }
    /// It's a different machine now: there's no past.
    fn restarted(&mut self) {
        self.rewind.reset();
        self.debug.goal = None;
        self.debug.pass = u64::MAX;
        self.debug.trace.clear();
        self.debug.refresh(&mut self.console.board);
    }

    pub fn load_state(&mut self, data: &[u8]) -> Result<(), String> {
        // (What's held now matters more than what was.)
        let held = self.console.board.pad.buttons;
        self.console.load_state(data)?;
        self.console.board.pad.buttons = held;
        self.restarted();
        Ok(())
    }

    /// Puts back what was saved. Best before it's run.
    pub fn load_ram(&mut self, d: &[u8]) -> bool {
        let ram = &mut self.console.board.save;
        if ram.is_empty() || d.is_empty() {
            return false;
        }
        // (Other emulators' files can be of other sizes.)
        let n = d.len().min(ram.len());
        ram[..n].copy_from_slice(&d[..n]);
        self.changed();
        true
    }

    pub fn peek(&self, a: u32, out: &mut [u8]) {
        for (i, b) in out.iter_mut().enumerate() {
            *b = self.console.board.peek8(debug::along(a, i as u32));
        }
    }

    // MARK: Going back

    /// Steps back one instruction.
    fn back(&mut self) -> bool {
        let now = self.console.board.now;
        let Some(from) = self.rewind.before(now) else { return false };
        let mut last = None;
        let mut ran = u64::MAX;
        self.rewind.replay(&mut self.console, from, |c| {
            let there = c.board.now >= now;
            // (Not every moment of a wait.)
            if !there && c.cpu.instructions + c.cpu.interrupts != ran {
                ran = c.cpu.instructions + c.cpu.interrupts;
                last = Some(c.board.now);
            }
            there
        });
        match last {
            Some(at) => self.go_to(at),
            None => self.go_to(now) && false,
        }
    }

    fn go_to(&mut self, at: u64) -> bool {
        let ok = self.rewind.go_to(&mut self.console, at);
        if ok {
            self.debug.pass = self.console.board.now;
            self.debug.goal = None;
            self.debug.refresh(&mut self.console.board);
        }
        ok
    }

    /// Runs backwards to the last time a breakpoint would have stopped it.
    fn reverse_continue(&mut self) -> Option<Reason> {
        let now = self.console.board.now;
        let mut end = now;
        while let Some(from) = self.rewind.before(end) {
            let mut found = None;
            let (debug, symbols) = (&self.debug, &self.symbols);
            let mut was = 0;
            self.rewind.replay(&mut self.console, from, |c| {
                if c.board.now >= end {
                    return true;
                }
                if let Some(hit) = debug.would_stop(c, symbols, was) {
                    found = Some((c.board.now, hit));
                }
                was = c.pc();
                false
            });
            if let Some((at, (id, text))) = found {
                self.go_to(at);
                return Some(Reason { kind: "breakpoint".into(), text, breakpoint: Some(id) });
            }
            end = self.rewind.snapshots[from].at;
        }
        self.go_to(now);
        None
    }

    // MARK: Commands

    pub fn command(&mut self, name: &str, a: &Value) -> Answer {
        let c = &mut self.console;
        match name {
            "status" => Ok(self.status()),
            "registers" => Ok(inspect::registers(c)),
            "hardware" => Ok(inspect::hardware(c)),
            "sprites" => Ok(inspect::sprites(c)),
            "cartridge" => Ok(self.cartridge()),
            "set_register" => {
                let v = self.number(a, "value")?;
                let n = text(a, "name")?;
                if !debug::set_register(&mut self.console, n, v) {
                    return Err(format!("There’s no register called “{n}”."));
                }
                self.changed();
                Ok(json!({"name": n, "value": v}))
            }
            "peek" => {
                let at = self.number(a, "address")?;
                let n = (self.number_or(a, "length", 256)? as usize).min(1 << 20);
                let mut b = vec![0; n];
                self.peek_in(a["space"].as_str().unwrap_or("cpu"), at, &mut b)?;
                Ok(json!({"address": at, "hex": hex(&b)}))
            }
            "poke" => {
                let at = self.number(a, "address")?;
                let b = self.bytes(a)?;
                self.poke_in(a["space"].as_str().unwrap_or("cpu"), at, &b)?;
                Ok(json!({"address": at, "written": b.len()}))
            }
            "memories" => Ok(self.sizes()),
            "search" => self.search(a),
            "disassemble" => self.disassemble(a),
            "assemble" => {
                let at = self.where_is(a, "address")?;
                let view = View { c: &self.console, symbols: &self.symbols };
                let p = asm::assemble(text(a, "source")?, at as u16, &view)?;
                let labels: BTreeMap<&str, u32> = p.labels.iter().map(|l| (l.0.as_str(), l.1)).collect();
                let out: Vec<Value> = p.lines.iter().map(|l| json!({"address": l.address, "hex": hex(&l.bytes), "source": l.source})).collect();
                let write = flag(a, "write");
                if write {
                    let b = &mut self.console.board;
                    if let Some(l) = p.lines.iter().find(|l| !b.is_memory(l.address)) {
                        return Err(format!("There’s no memory at {}.", inspect::written(l.address)));
                    }
                    for l in &p.lines {
                        for (i, v) in l.bytes.iter().enumerate() {
                            b.poke8(l.address + i as u32, *v);
                        }
                    }
                }
                let bytes: usize = p.lines.iter().map(|l| l.bytes.len()).sum();
                let answer = json!({"lines": out, "labels": labels, "bytes": bytes, "written": write});
                if write {
                    self.changed();
                }
                Ok(answer)
            }
            "evaluate" => {
                let v = expr::eval(text(a, "expression")?, &View { c, symbols: &self.symbols })? as u32;
                Ok(json!({"value": v, "signed": v as i32, "symbol": self.symbols.describe(v)}))
            }
            "call_stack" => {
                let frames = debug::call_stack(c);
                Ok(frames.iter().map(|f| {
                    let l = self.symbols.line(f.pc);
                    json!({"pc": f.pc, "function": f.function, "sp": f.sp, "name": self.symbols.describe(f.pc), "file": l.map(|l| l.0), "line": l.map(|l| l.1)})
                }).collect())
            }
            "breakpoints" => Ok(self.debug.breakpoints.iter().map(|b| self.describe(b)).collect()),
            "add_breakpoint" => self.add_breakpoint(a),
            "update_breakpoint" => {
                let id = a["id"].as_u64().ok_or("Which one? It needs an “id”.")? as u32;
                self.check(a)?;
                let b = self.debug.breakpoints.iter_mut().find(|b| b.id == id).ok_or(format!("There’s no breakpoint {id}."))?;
                set(b, a);
                self.debug.refresh(&mut self.console.board);
                let b = self.debug.breakpoints.iter().find(|b| b.id == id).unwrap();
                Ok(self.describe(b))
            }
            "delete_breakpoint" => {
                let before = self.debug.breakpoints.len();
                match a["id"].as_u64() {
                    Some(id) => self.debug.breakpoints.retain(|b| b.id != id as u32),
                    None if flag(a, "all") => self.debug.breakpoints.clear(),
                    None => return Err("Which one? It needs an “id”, or “all”.".into()),
                }
                self.debug.refresh(&mut self.console.board);
                Ok(json!({"deleted": before - self.debug.breakpoints.len()}))
            }
            "step" => self.step(a),
            "cancel_step" => {
                self.debug.goal = None;
                Ok(Value::Null)
            }
            "stop_reason" => Ok(self.debug.reason.as_ref().map_or(Value::Null, reason)),
            "back" => {
                let n = self.number_or(a, "count", 1)?.clamp(1, 1000);
                let mut done = 0;
                while done < n && self.back() {
                    done += 1;
                }
                if done == 0 {
                    return Err("There’s nothing further back.".into());
                }
                Ok(self.place())
            }
            "reverse_continue" => match self.reverse_continue() {
                Some(r) => {
                    let mut p = self.place();
                    p["reason"] = reason(&r);
                    Ok(p)
                }
                None => Err("None of the breakpoints was met in the time there is to go back over.".into()),
            },
            "rewind" => {
                let s = a["seconds"].as_f64().unwrap_or(1.0).max(0.0);
                let at = c.board.now.saturating_sub((s * HZ as f64) as u64);
                let at = at.max(self.rewind.oldest().ok_or("There’s nothing to go back to.")?);
                self.go_to(at);
                Ok(self.place())
            }
            "go_to" => {
                let at = a["at"].as_u64().ok_or("It needs a time, “at”.")?;
                if !self.go_to(at) {
                    return Err("That’s too long ago.".into());
                }
                Ok(self.place())
            }
            "timeline" => {
                let s: Vec<u64> = self.rewind.snapshots.iter().map(|s| s.at).collect();
                Ok(json!({"now": c.board.now, "snapshots": s, "bytes": self.rewind.bytes(), "hz": HZ}))
            }
            "trace" => self.trace(a),
            "profile" => self.profile(a),
            "log" => {
                let since = a["since"].as_u64().unwrap_or(0);
                let hz = HZ as f64;
                let lines: Vec<Value> = self.debug.log.iter().filter(|l| l.number > since).map(|l| json!({"number": l.number, "seconds": l.at as f64 / hz, "text": l.text})).collect();
                Ok(json!({"lines": lines, "last": self.debug.log_total}))
            }
            "clear_log" => {
                self.debug.log.clear();
                Ok(Value::Null)
            }
            "load_symbols" => {
                if flag(a, "replace") {
                    self.symbols.clear();
                }
                let symbols = self.symbols.load(Path::new(text(a, "path")?))?;
                Ok(json!({"symbols": symbols, "total": self.symbols.len(), "files": self.symbols.files.len()}))
            }
            "clear_symbols" => {
                self.symbols.clear();
                self.names();
                Ok(Value::Null)
            }
            "add_symbol" => {
                let at = self.where_is(a, "address")?;
                self.symbols.add(text(a, "name")?, at);
                Ok(json!({"address": at}))
            }
            "find_symbols" => {
                let max = self.number_or(a, "max", 100)? as usize;
                let found = self.symbols.search(a["text"].as_str().unwrap_or(""), max);
                Ok(found.iter().map(|s| json!({"name": s.0, "address": s.1})).collect())
            }
            "source_line" => {
                let at = self.where_is(a, "address")?;
                Ok(self.symbols.line(at).map_or(Value::Null, |(f, l)| json!({"file": f, "line": l})))
            }
            "line_address" => {
                let l = self.symbols.line_address(text(a, "file")?, self.number(a, "line")?);
                Ok(l.map_or(Value::Null, |(at, line)| json!({"address": at, "line": line})))
            }
            "source_files" => Ok(json!(self.symbols.files)),
            "power_cycle" => {
                c.power_cycle();
                self.restarted();
                Ok(self.place())
            }
            "reset" => {
                c.reset();
                self.restarted();
                Ok(self.place())
            }
            "options" => {
                if let Some(v) = a["rewind"].as_bool() {
                    self.rewind.enabled = v;
                    if !v {
                        self.rewind.reset();
                    }
                }
                if let Some(v) = a["mutedVoices"].as_u64() {
                    c.board.mikey.sound.muted = v as u16 & 15;
                    c.board.mikey.mix();
                }
                if let Some(v) = a["logPicture"].as_bool() {
                    c.board.mikey.log_changes = v;
                }
                Ok(json!({"rewind": self.rewind.enabled, "mutedVoices": c.board.mikey.sound.muted, "logPicture": c.board.mikey.log_changes}))
            }
            // What was written to the display's registers in the last frame, and where the picture had got to.
            "picture_log" => {
                if !c.board.mikey.log_changes {
                    c.board.mikey.log_changes = true;
                    return Ok(json!({"on": true, "changes": []}));
                }
                let max = a["max"].as_u64().unwrap_or(2000) as usize;
                let v: Vec<Value> = c.board.mikey.last_changes.iter().take(max).map(|x| {
                    let (px, py) = c.board.mikey.on_picture(x.line, x.dot);
                    json!({"line": x.line, "dot": x.dot, "x": px, "y": py, "register": x.address, "name": names::hardware(x.address as u32), "address": x.address, "value": x.value})
                }).collect();
                Ok(json!({"on": true, "changes": v, "total": c.board.mikey.last_changes.len()}))
            }
            "save_picture" => {
                let (w, _, px) = inspect::picture(c, a["what"].as_str().unwrap_or("screen"), a)?;
                std::fs::write(text(a, "path")?, png::encode(&px, w, 1, 1)).map_err(|e| e.to_string())?;
                Ok(json!({"width": w, "height": px.len() / w.max(1)}))
            }
            "keep" => {
                let n = a["name"].as_str().unwrap_or("snapshot").to_string();
                self.snapshots.insert(n.clone(), Kept { state: c.save_state(), at: c.board.now });
                Ok(json!({"name": n, "seconds": self.console.seconds()}))
            }
            "restore" => {
                let n = a["name"].as_str().unwrap_or("snapshot");
                let state = self.snapshots.get(n).ok_or(format!("There’s no snapshot called “{n}”."))?.state.clone();
                self.load_state(&state)?;
                Ok(self.place())
            }
            "snapshots" => {
                let hz = HZ as f64;
                Ok(self.snapshots.iter().map(|(n, k)| json!({"name": n, "seconds": k.at as f64 / hz})).collect())
            }
            "input" => {
                if let Some(l) = a["buttons"].as_array() {
                    let l: Vec<&str> = l.iter().filter_map(|b| b.as_str()).collect();
                    self.input(crate::console::buttons(&l)?);
                }
                Ok(Value::Null)
            }
            "save_ram" => {
                if c.board.save.is_empty() {
                    return Err("This one has nothing to save in.".into());
                }
                std::fs::write(text(a, "path")?, &c.board.save).map_err(|e| e.to_string())?;
                Ok(json!({"size": self.console.board.save.len()}))
            }
            "load_ram" => {
                let b = std::fs::read(text(a, "path")?).map_err(|e| e.to_string())?;
                if !self.load_ram(&b) {
                    return Err("There’s nothing in it, or nothing to put it in.".into());
                }
                Ok(json!({"size": b.len()}))
            }
            "clear_ram" => {
                c.board.save.fill(0xFF);
                c.power_cycle();
                self.restarted();
                Ok(self.place())
            }
            "save_rom" => {
                // (A program that was assembled can be run by others too.)
                let d = self.source.as_ref().map_or(Ok(c.board.cart.rom.clone()), |p| p.object())?;
                std::fs::write(text(a, "path")?, d).map_err(|e| e.to_string())?;
                Ok(json!({"size": self.console.board.cart.rom.len()}))
            }
            _ => Err(format!("There’s no “{name}” command.")),
        }
    }

    fn cartridge(&self) -> Value {
        let mut v = inspect::cart(&self.console.board.cart);
        v["path"] = json!(self.path.to_string_lossy());
        v["assembled"] = json!(self.source.is_some());
        v
    }

    fn status(&self) -> Value {
        let c = &self.console;
        let b = &c.board;
        let pc = c.pc();
        json!({
            "cartridge": self.cartridge(), "seconds": c.seconds(), "cycles": b.now, "frame": b.mikey.frame_number, "pc": pc, "place": self.symbols.describe(pc), "crashed": self.crashed(),
            "width": if b.turn.upright() { b.mikey.frame.height } else { b.mikey.frame.width }, "height": if b.turn.upright() { b.mikey.frame.width } else { b.mikey.frame.height }, "refresh": b.refresh_rate(), "console": if b.mikey.second { "lynx2" } else { "lynx1" }, "turn": b.turn.name(), "boot": inspect::boot(&b.boot), "breakpoints": self.debug.breakpoints.len(), "symbols": self.symbols.len(),
            "canRewindSeconds": self.rewind.oldest().map_or(0.0, |o| (b.now.saturating_sub(o)) as f64 / HZ as f64),
        })
    }

    /// It's gone where there's no memory to run a program from.
    pub fn crashed(&self) -> bool {
        !self.console.board.is_memory(self.console.pc())
    }

    fn instruction(&self, at: u32) -> disasm::Instruction {
        let b = &self.console.board;
        disasm::disassemble(at, self.console.cpu.bits, &|a| b.peek8(a), &|a| self.symbols.label(a))
    }

    /// Where it's stopped, for the ends of steps.
    fn place(&self) -> Value {
        let c = &self.console;
        let pc = c.pc();
        let l = self.symbols.line(pc);
        json!({"pc": pc, "place": self.symbols.describe(pc), "instruction": self.instruction(pc).text, "seconds": c.seconds(), "cycles": c.board.now, "frame": c.board.mikey.frame_number, "file": l.map(|l| l.0), "line": l.map(|l| l.1)})
    }

    /// A number, or an expression that makes one.
    fn number(&self, a: &Value, key: &str) -> Result<u32, String> {
        match &a[key] {
            Value::Number(n) => n.as_i64().map(|v| v as u32).ok_or(format!("“{key}” should be a whole number.")),
            Value::String(s) => Ok(expr::eval(s, &View { c: &self.console, symbols: &self.symbols })? as u32),
            _ => Err(format!("It needs “{key}”.")),
        }
    }
    fn number_or(&self, a: &Value, key: &str, or: u32) -> Result<u32, String> {
        if a[key].is_null() { Ok(or) } else { self.number(a, key) }
    }

    /// An address.
    fn where_is(&self, a: &Value, key: &str) -> Result<u32, String> {
        let v = self.number(a, key)?;
        if v > 0xFFFF { Err(format!("${v:X} is past the end of its memory, which is at $FFFF.")) } else { Ok(v) }
    }

    /// Bytes as `hex`, `text`, or a `value` of a `size`.
    fn bytes(&self, a: &Value) -> Result<Vec<u8>, String> {
        if let Some(h) = a["hex"].as_str() {
            return unhex(h).ok_or("That isn’t hex bytes.".into());
        }
        if let Some(t) = a["text"].as_str() {
            return Ok(t.as_bytes().to_vec());
        }
        let v = self.number(a, "value").map_err(|_| "It needs “hex”, “text” or a “value”.")?;
        let n = self.number_or(a, "size", if v > 0xFFFF { 4 } else if v > 0xFF { 2 } else { 1 })?;
        if !(1..=4).contains(&n) {
            return Err("The size can be 1 to 4 bytes.".into());
        }
        Ok(v.to_le_bytes()[..n as usize].to_vec())
    }

    /// Reads one of the machine's memories: they're not all where the processor can see them.
    fn peek_in(&self, space: &str, at: u32, out: &mut [u8]) -> Result<(), String> {
        let b = &self.console.board;
        let at = at as usize;
        let from = |d: &[u8], out: &mut [u8]| out.iter_mut().enumerate().for_each(|(i, o)| *o = d.get(at + i).copied().unwrap_or(0));
        match space {
            "cpu" => self.peek(at as u32, out),
            "ram" => from(&b.ram, out),
            "rom" => from(&b.cart.rom, out),
            "bootrom" => from(&b.boot.rom, out),
            "eeprom" => from(&b.save, out),
            "palette" => from(&[b.mikey.greens, b.mikey.blue_reds].concat(), out),
            _ => return Err(format!("“{space}” isn’t one of its memories: they’re {}.", SPACES.join(", "))),
        }
        Ok(())
    }
    /// How big each of its memories is: none at all for ones it hasn't got.
    fn sizes(&self) -> Value {
        let b = &self.console.board;
        json!({"cpu": 0x1_0000, "ram": b.ram.len(), "rom": b.cart.rom.len(), "bootrom": b.boot.rom.len(), "eeprom": b.save.len(), "palette": 32})
    }
    fn poke_in(&mut self, space: &str, at: u32, d: &[u8]) -> Result<(), String> {
        if space == "cpu" {
            return if self.write(at, d) { Ok(()) } else { Err("There’s no memory there that can be changed.".into()) };
        }
        let size = self.sizes()[space].as_u64().ok_or_else(|| format!("“{space}” isn’t one of its memories: they’re {}.", SPACES.join(", ")))? as usize;
        let at = at as usize;
        if at + d.len() > size {
            return Err(if size == 0 { "This cartridge hasn’t any of that.".into() } else { format!("That’s past the end: there are {size} bytes.") });
        }
        // (What's been drawn already was drawn from what was there.)
        self.console.settle();
        let b = &mut self.console.board;
        for (i, v) in d.iter().enumerate().map(|(i, v)| (at + i, *v)) {
            match space {
                "ram" => b.ram[i] = v,
                "palette" => b.mikey.write(0xFDA0 + i as u16, v, &b.ram),
                "bootrom" => Arc::make_mut(&mut b.boot).rom[i] = v,
                "rom" => Arc::make_mut(&mut b.cart).rom[i] = v,
                _ => b.save[i] = v,
            }
        }
        self.changed();
        Ok(())
    }

    pub fn write(&mut self, at: u32, b: &[u8]) -> bool {
        let ok = b.iter().enumerate().all(|(i, v)| self.console.board.poke8(debug::along(at, i as u32), *v));
        self.changed();
        ok
    }

    /// Looks through all its memory.
    fn search(&self, a: &Value) -> Answer {
        let want = self.bytes(a)?;
        if want.is_empty() {
            return Err("What for?".into());
        }
        let max = self.number_or(a, "max", 100)? as usize;
        let b = &self.console.board;
        let mut found: Vec<u32> = Vec::new();
        if let Some(l) = a["within"].as_array() {
            // Narrowing down an earlier search.
            found.extend(l.iter().filter_map(|x| x.as_u64()).map(|x| x as u32).filter(|x| want.iter().enumerate().all(|(i, w)| b.ram[debug::along(*x, i as u32) as usize] == *w)));
        } else {
            let d = &b.ram;
            for i in 0..(d.len() + 1).saturating_sub(want.len()) {
                if d[i] == want[0] && d[i..i + want.len()] == want[..] {
                    found.push(i as u32);
                }
            }
        }
        let total = found.len();
        found.truncate(max);
        Ok(json!({"addresses": found, "total": total}))
    }

    fn disassemble(&self, a: &Value) -> Answer {
        let c = &self.console;
        let pc = c.pc();
        let target = if a["address"].is_null() { pc } else { self.where_is(a, "address")? };
        let mut at = target;
        let before = self.number_or(a, "before", 0)?.min(4096) as usize;
        let count = self.number_or(a, "count", 32)?.min(4096) as usize;
        if before > 0 {
            // Instructions are of any length: start well before, and it falls into step. From wherever comes out right, that is, if any does.
            let far = (before as u32 * 3 + 10).min(target);
            let mut best: Vec<u32> = vec![];
            for off in 0..7.min(far + 1) {
                let (mut starts, mut q) = (vec![], target - far + off);
                while q < target {
                    starts.push(q);
                    q += self.instruction(q).length();
                }
                if q == target || best.is_empty() {
                    best = starts;
                }
                if q == target {
                    break;
                }
            }
            at = best[best.len().saturating_sub(before)..].first().copied().unwrap_or(at);
        }
        let mut last = None;
        let mut out: Vec<Value> = vec![];
        for _ in 0..count {
            let i = self.instruction(at);
            let (mut n, mut text) = (i.bytes.len(), i.text.clone());
            // (If it never fell into step, make it. And what isn't memory isn't instructions.)
            let short = target.wrapping_sub(at) as usize;
            if at < target && short < n {
                n = short;
                text = format!(".byte {}", i.bytes[..n].iter().map(|b| format!("${b:02X}")).collect::<Vec<_>>().join(","));
            }
            if !c.board.is_memory(at) {
                (n, text) = (1, "—".into());
            }
            let current = at == pc;
            let mut v = json!({"address": at, "hex": spaced(&i.bytes[..n]), "current": current, "text": text});
            if let Some(s) = self.symbols.exact(at) {
                v["symbol"] = json!(s);
            }
            if let Some(l) = self.symbols.line(at) {
                if last != Some(l) {
                    v["file"] = json!(l.0);
                    v["line"] = json!(l.1);
                }
                last = Some(l);
            }
            if let Some(t) = i.target {
                v["target"] = json!(t);
            }
            if let Some(b) = self.debug.breakpoints.iter().find(|b| b.kind == Kind::Execute && at.wrapping_sub(b.address) < b.length) {
                v["breakpoint"] = json!(b.id);
                v["breakpointEnabled"] = json!(b.enabled);
            }
            if let Some(p) = self.debug.profile.get(&at) {
                v["count"] = json!(p.1);
                v["cycles"] = json!(p.0 / 4);
            }
            if current {
                if let Some(a) = disasm::address(&c.cpu, &|a| c.board.peek8(a)) {
                    v["note"] = json!(format!("{} = ${:02X}", self.symbols.name(a), c.board.peek8(a)));
                }
            }
            out.push(v);
            at = debug::along(at, n as u32);
        }
        Ok(json!(out))
    }

    /// Conditions are tried once, so mistakes show now and not later.
    fn check(&self, a: &Value) -> Result<(), String> {
        match a["condition"].as_str() {
            Some(s) if !s.is_empty() => {
                let r = expr::eval(s, &View { c: &self.console, symbols: &self.symbols });
                r.map(|_| ()).or_else(|e| if e.contains("zero") { Ok(()) } else { Err(e) })
            }
            _ => Ok(()),
        }
    }

    fn add_breakpoint(&mut self, a: &Value) -> Answer {
        let k = a["kind"].as_str().unwrap_or("execute");
        let kind = KINDS.iter().find(|x| x.0 == k).map(|x| x.1).ok_or(format!("“{k}” isn’t a kind of breakpoint: {}.", KINDS.map(|k| k.0).join(", ")))?;
        self.check(a)?;
        let address = match kind {
            Kind::Crash => 0,
            Kind::Interrupt => match a["source"].as_str() {
                // (The two that are nearly always for the same things have names for those.)
                Some(s) if !s.is_empty() => {
                    let n = match s { "vblank" => "timer2", "hblank" => "timer0", s => s };
                    SOURCES.iter().position(|x| x.eq_ignore_ascii_case(n)).map(|i| i as u32).ok_or(format!("“{s}” isn’t an interrupt: it’s vblank, hblank, {}.", SOURCES.join(", ")))?
                }
                _ => self.number_or(a, "address", 0)?.min(8),
            },
            Kind::Scanline => self.number(a, "address")?,
            _ => match (a["file"].as_str(), a["line"].as_u64()) {
                (Some(f), Some(l)) => self.symbols.line_address(f, l as u32).ok_or(format!("No code came from line {l} of {f}."))?.0,
                _ => self.where_is(a, "address")?,
            },
        };
        if kind == Kind::Execute && !self.console.board.is_memory(address) {
            return Err(format!("No code can run at {}.", inspect::written(address)));
        }
        let length = self.number_or(a, "length", 1)?;
        let id = {
            let b = self.debug.add(kind, address, length);
            set(b, a);
            b.id
        };
        self.debug.refresh(&mut self.console.board);
        let b = self.debug.breakpoints.iter().find(|b| b.id == id).unwrap();
        Ok(self.describe(b))
    }

    fn describe(&self, b: &Breakpoint) -> Value {
        let kind = KINDS.iter().find(|k| k.1 == b.kind).unwrap().0;
        let place = match b.kind {
            Kind::Interrupt => debug::source(b.address),
            Kind::Crash => "BRK, or where there’s no memory".into(),
            Kind::Scanline => format!("line {} of the picture", b.address),
            _ => self.symbols.name(b.address),
        };
        let l = if b.kind == Kind::Execute { self.symbols.line(b.address) } else { None };
        json!({
            "id": b.id, "kind": kind, "address": b.address, "length": b.length, "place": place, "condition": b.condition, "log": b.log, "ignore": b.ignore,
            "hits": b.hits, "enabled": b.enabled, "file": l.map(|l| l.0), "line": l.map(|l| l.1),
        })
    }

    /// Sets what to run to. The machine then has to be run: it stops when it's there.
    fn step(&mut self, a: &Value) -> Answer {
        let c = &self.console;
        let (pc, sp) = (c.pc(), c.cpu.s);
        let n = self.number_or(a, "count", 1)?.max(1) as u64;
        let line = self.symbols.line(pc).map(|(f, l)| (f.to_string(), l));
        let i = self.instruction(pc);
        let goal = match a["kind"].as_str().unwrap_or("into") {
            "into" => Goal::Instructions(n),
            // (And a loop to itself is gone past.)
            "over" if i.is_call || i.target == Some(pc) => Goal::At { pc: debug::along(pc, i.length()), sp },
            "over" => Goal::Instructions(1),
            "out" => {
                let stack = debug::call_stack(c);
                Goal::Out(stack.get(1).ok_or("It’s not clear where this returns to.")?.sp)
            }
            "frame" => Goal::Frame(c.board.mikey.frame_number + n),
            "scanline" => {
                let line = match a["line"].as_u64() {
                    Some(l) => l as u16,
                    None => c.board.mikey.line + n as u16,
                };
                Goal::Scanline(line % c.board.mikey.lines(), c.board.now)
            }
            "interrupt" => Goal::Interrupt(c.cpu.interrupts),
            "to" => Goal::At { pc: self.where_is(a, "address")?, sp: 0 },
            k @ ("line" | "line_over") => match line {
                Some((file, line)) => Goal::Line { file, line, over: k == "line_over", away: None },
                None => return self.step(&json!({"kind": if k == "line" { "into" } else { "over" }})),
            },
            k => return Err(format!("“{k}” isn’t a kind of step.")),
        };
        self.debug.goal = Some(goal);
        self.debug.pass = self.console.board.now;
        Ok(Value::Null)
    }

    fn trace(&mut self, a: &Value) -> Answer {
        if let Some(on) = a["on"].as_bool() {
            if on && !self.debug.trace_on {
                self.debug.trace.clear();
            }
            self.debug.trace_on = on;
        }
        let n = self.number_or(a, "count", 100)? as usize;
        let d = &self.debug;
        let lines: Vec<Value> = d.trace.iter().skip(d.trace.len().saturating_sub(n)).map(|t| {
            let i = disasm::disassemble(t.pc, self.console.cpu.bits, &|a| t.op[a.wrapping_sub(t.pc) as usize % 3], &|a| self.symbols.label(a));
            let r = format!("A {:02X}  X {:02X}  Y {:02X}  S {:02X}  {}", t.a, t.x, t.y, t.s, inspect::flags(t.p));
            json!({"address": t.pc, "hex": spaced(&i.bytes), "cycle": t.at, "text": i.text, "place": self.symbols.describe(t.pc), "registers": r})
        }).collect();
        Ok(json!({"on": d.trace_on, "lines": lines, "kept": d.trace.len()}))
    }

    fn profile(&mut self, a: &Value) -> Answer {
        if flag(a, "clear") {
            self.debug.profile.clear();
        }
        if let Some(on) = a["on"].as_bool() {
            self.debug.profile_on = on;
        }
        let d = &self.debug;
        let total: u64 = d.profile.values().map(|p| p.0).sum();
        let max = self.number_or(a, "max", 40)? as usize;
        // By routine: each symbol's, or without symbols, each 256 bytes.
        let mut by: BTreeMap<u32, (u64, u64, String)> = BTreeMap::new();
        for (&at, &(n, count)) in &d.profile {
            let (key, name) = match self.symbols.at(at) {
                Some((s, from, _)) => (from, s.to_string()),
                None => (at & !0xFF, inspect::written(at & !0xFF)),
            };
            let e = by.entry(key).or_insert((0, 0, name));
            e.0 += n;
            e.1 += count as u64;
        }
        let mut v: Vec<_> = by.into_iter().collect();
        v.sort_by_key(|x| std::cmp::Reverse(x.1 .0));
        let functions: Vec<Value> = v.iter().take(max).map(|(at, (n, count, name))| json!({
            "address": at, "name": name, "cycles": n / 4, "instructions": count, "percent": *n as f64 * 100.0 / total.max(1) as f64,
        })).collect();
        Ok(json!({"on": d.profile_on, "cycles": total / 4, "functions": functions}))
    }
}

pub const SPACES: [&str; 6] = ["cpu", "ram", "rom", "bootrom", "eeprom", "palette"];

/// Commands that don't need a machine.
pub fn lone_command(name: &str, a: &Value) -> Answer {
    match name {
        // What a file is: a cartridge, a program, or a program's source.
        "look" => {
            let p = Path::new(text(a, "path")?);
            if is_source(p) {
                let mut v = inspect::cart(&build(p)?.1);
                v["assembled"] = json!(true);
                return Ok(v);
            }
            Ok(inspect::cart(&Cart::open(p)?))
        }
        "build" => {
            let made = build(Path::new(text(a, "path")?))?.0;
            let d = made.object()?;
            std::fs::write(text(a, "to")?, &d).map_err(|e| e.to_string())?;
            Ok(json!({"size": d.len(), "labels": made.labels.len()}))
        }
        // Whether a file's a boot ROM, and which.
        "system" => Ok(match Boot::open(Path::new(text(a, "path")?)) {
            Ok(b) => {
                let mut v = inspect::boot(&b);
                v["valid"] = json!(true);
                v
            }
            Err(e) => json!({"valid": false, "why": e}),
        }),
        "save_system" => {
            let b = Boot::ours();
            std::fs::write(text(a, "path")?, &b.rom).map_err(|e| e.to_string())?;
            Ok(json!({"size": b.rom.len()}))
        }
        "buttons" => Ok(json!(BUTTONS)),
        _ => Err(format!("There’s no “{name}” command, without anything to run.")),
    }
}

fn set(b: &mut Breakpoint, a: &Value) {
    if let Some(s) = a["condition"].as_str() {
        b.condition = s.trim().into();
    }
    if let Some(s) = a["log"].as_str() {
        b.log = s.into();
    }
    if let Some(n) = a["ignore"].as_u64() {
        b.ignore = n as u32;
    }
    if let Some(v) = a["enabled"].as_bool() {
        b.enabled = v;
    }
    if let Some(v) = a["hits"].as_u64() {
        b.hits = v as u32;
    }
}

fn reason(r: &Reason) -> Value {
    json!({"kind": r.kind, "text": r.text, "breakpoint": r.breakpoint})
}
fn text<'a>(a: &'a Value, key: &str) -> Result<&'a str, String> {
    a[key].as_str().ok_or(format!("It needs “{key}”."))
}
fn flag(a: &Value, key: &str) -> bool {
    a[key].as_bool().unwrap_or(false)
}
fn spaced(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ")
}
pub fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02X}")).collect()
}
pub fn unhex(s: &str) -> Option<Vec<u8>> {
    let d: Vec<u8> = s.chars().filter(|c| !c.is_whitespace()).map(|c| c.to_digit(16).map(|d| d as u8)).collect::<Option<_>>()?;
    (d.len() % 2 == 0).then(|| d.chunks(2).map(|p| p[0] << 4 | p[1]).collect())
}
