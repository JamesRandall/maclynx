//! The debugger: breakpoints of every sort, stepping, tracing and profiling.
//! None of it changes what the machine does, only when it stops.

use crate::board::{Board, Seen, Watch};
use crate::console::{Console, Stop};
use crate::cpu;
use crate::isa;
use crate::expr::{self, Scope};
use crate::symbols::Symbols;
use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::{BuildHasherDefault, Hasher};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Execute,
    Read,
    Write,
    Access,
    /// One of the timers' or the serial port's, counting from 1; or any (0).
    Interrupt,
    /// A BRK, or it's gone where there's no memory: which means it's crashed.
    Crash,
    /// The picture gets to a line.
    Scanline,
}
pub const KINDS: [(&str, Kind); 7] =
    [("execute", Kind::Execute), ("read", Kind::Read), ("write", Kind::Write), ("access", Kind::Access), ("interrupt", Kind::Interrupt), ("crash", Kind::Crash), ("scanline", Kind::Scanline)];
/// What an interrupt breakpoint's address means.
pub const SOURCES: [&str; 9] = ["any", "timer0", "timer1", "timer2", "timer3", "serial", "timer5", "timer6", "timer7"];
/// What each of them's for, if it's always the same.
pub fn source(i: u32) -> String {
    match i {
        0 => "any interrupt".into(),
        1 => "Timer 0’s interrupt (each line)".into(),
        3 => "Timer 2’s interrupt (each frame)".into(),
        5 => "the serial port’s interrupt".into(),
        n => format!("Timer {}’s interrupt", n - 1),
    }
}

#[derive(Clone, Debug)]
pub struct Breakpoint {
    pub id: u32,
    pub kind: Kind,
    pub address: u32,
    pub length: u32,
    /// Only when this is true (if it isn't empty).
    pub condition: String,
    /// Write this to the log, and carry on.
    pub log: String,
    /// Let it pass this many times first.
    pub ignore: u32,
    pub hits: u32,
    pub enabled: bool,
}

/// What a step is waiting for.
#[derive(Clone, PartialEq, Debug)]
pub enum Goal {
    Instructions(u64),
    /// An address, with the stack at least this high (so not in a deeper call).
    At { pc: u32, sp: u8 },
    /// The stack above this: the call's returned.
    Out(u8),
    Frame(u64),
    /// A line of the picture, after a time.
    Scanline(u16, u64),
    Interrupt(u64),
    /// Another source line: `over` stays out of calls; `away` is where a call being stepped over returns to.
    Line { file: String, line: u32, over: bool, away: Option<(u32, u8)> },
}

#[derive(Clone, Debug, Default)]
pub struct Reason {
    /// "breakpoint" or "step".
    pub kind: String,
    pub text: String,
    pub breakpoint: Option<u32>,
}

#[derive(Clone, Copy)]
pub struct Traced {
    pub pc: u32,
    pub op: [u8; 3],
    pub at: u64,
    /// The registers after it.
    pub a: u8,
    pub x: u8,
    pub y: u8,
    pub s: u8,
    pub p: u8,
}

pub struct LogLine {
    pub number: u64,
    pub at: u64,
    pub text: String,
}

#[derive(Default)]
pub struct Quick(u64);
impl Hasher for Quick {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, b: &[u8]) {
        for b in b {
            self.write_u32(*b as u32);
        }
    }
    fn write_u32(&mut self, v: u32) {
        self.0 = (self.0 ^ v as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(23);
    }
}
type Set = HashSet<u32, BuildHasherDefault<Quick>>;
/// Clocks spent on, and times through, each address.
pub type Profile = HashMap<u32, (u64, u32), BuildHasherDefault<Quick>>;

pub struct Debugger {
    pub breakpoints: Vec<Breakpoint>,
    next_id: u32,
    /// Addresses with an execution breakpoint; and ranges of them.
    marked: Set,
    ranges: Vec<(u32, u32)>,
    any_execute: bool,
    any_interrupt: bool,
    any_crash: bool,
    any_line: bool,
    any_watch: bool,
    pub goal: Option<Goal>,
    pub reason: Option<Reason>,
    /// Don't stop at the instruction execution's resuming from (the time it was at).
    pub pass: u64,
    pub trace_on: bool,
    pub trace: VecDeque<Traced>,
    pub trace_size: usize,
    pub profile_on: bool,
    pub profile: Profile,
    pub log: VecDeque<LogLine>,
    pub log_total: u64,
    line_was: u16,
}

impl Default for Debugger {
    fn default() -> Self {
        Debugger {
            breakpoints: vec![], next_id: 1, marked: Set::default(), ranges: vec![], any_execute: false, any_interrupt: false, any_crash: false, any_line: false, any_watch: false, goal: None, reason: None, pass: u64::MAX,
            trace_on: false, trace: VecDeque::new(), trace_size: 1 << 16, profile_on: false, profile: Profile::default(), log: VecDeque::new(), log_total: 0, line_was: 0,
        }
    }
}

/// Registers, symbols and memory, for expressions.
pub struct View<'a> {
    pub c: &'a Console,
    pub symbols: &'a Symbols,
}
impl Scope for View<'_> {
    fn name(&self, n: &str) -> Option<i64> {
        // (A program's own Frame or Zero comes before the machine's.)
        let l = n.to_lowercase();
        let first = matches!(l.as_str(), "a" | "x" | "y" | "s" | "sp" | "pc" | "p");
        let theirs = || self.symbols.address(n);
        if first { None } else { theirs() }.or_else(|| register(self.c, n)).or_else(theirs).map(i64::from)
    }
    fn read(&self, a: u32, bytes: u32) -> u32 {
        read(self.c, a, bytes)
    }
}
pub fn read(c: &Console, a: u32, bytes: u32) -> u32 {
    (0..bytes).rev().fold(0, |v, i| v << 8 | c.board.peek8(along(a, i)) as u32)
}
/// Further on, wherever that is: after the end comes the start.
pub fn along(a: u32, by: u32) -> u32 {
    a.wrapping_add(by) & 0xFFFF
}

const FLAGS: [(&str, u8); 6] = [("carry", cpu::C), ("zero", cpu::Z), ("irqoff", cpu::I), ("decimal", cpu::D), ("overflow", cpu::V), ("negative", cpu::N)];

/// A register's value, or something else about the machine.
pub fn register(c: &Console, n: &str) -> Option<u32> {
    let l = n.to_lowercase();
    let z = &c.cpu;
    let b = &c.board;
    if let Some(f) = FLAGS.iter().find(|f| f.0 == l) {
        return Some((z.p & f.1 != 0) as u32);
    }
    Some(match l.as_str() {
        "a" => z.a as u32,
        "x" => z.x as u32,
        "y" => z.y as u32,
        "s" | "sp" => z.s as u32,
        "pc" => c.pc(),
        "p" => z.p as u32,
        "frame" => b.mikey.frame_number as u32,
        "scanline" => b.mikey.line as u32,
        "dot" => b.mikey.dot(b.now) as u32,
        "cycles" => b.now as u32,
        "vblank" => b.mikey.row().is_none() as u32,
        _ => return None,
    })
}

pub fn set_register(c: &mut Console, n: &str, v: u32) -> bool {
    let l = n.to_lowercase();
    let z = &mut c.cpu;
    match l.as_str() {
        "a" => z.a = v as u8,
        "x" => z.x = v as u8,
        "y" => z.y = v as u8,
        "s" | "sp" => z.s = v as u8,
        // (It's wanted there now, whatever it was waiting for.)
        "pc" => {
            z.pc = v as u16;
            c.board.asleep = false;
        }
        "p" => z.p = v as u8 & !cpu::B,
        l => match FLAGS.iter().find(|f| f.0 == l) {
            Some(f) => z.p = z.p & !f.1 | if v != 0 { f.1 } else { 0 },
            None => return false,
        },
    }
    c.cpu.notice(&c.board);
    true
}

pub struct CallFrame {
    pub pc: u32,
    /// Where it was called, on the stack.
    pub sp: u8,
    /// What was called: 0 if it can't be told.
    pub function: u32,
}

/// The calls that led here: addresses on the stack that come just after a JSR.
pub fn call_stack(c: &Console) -> Vec<CallFrame> {
    let b = &c.board;
    let mut out = vec![CallFrame { pc: c.pc(), sp: c.cpu.s, function: 0 }];
    let mut at = c.cpu.s as u16 + 1;
    let byte = |a: u16| b.peek8(a as u32);
    let word = |a: u16| u16::from_le_bytes([byte(a), byte(a.wrapping_add(1))]);
    let code = |a: u16| b.is_memory(a as u32);
    while at < 0xFF && out.len() < 40 {
        // (What's on the stack is the last byte of the call. It has to have been to somewhere there could be a program.)
        let from = word(0x100 + at).wrapping_sub(2);
        let function = word(from.wrapping_add(1));
        if !code(from) || byte(from) != 0x20 || !code(function) {
            at += 1;
            continue;
        }
        out.last_mut().unwrap().function = function as u32;
        out.push(CallFrame { pc: from as u32, sp: at as u8, function: 0 });
        at += 2;
    }
    out
}

impl Debugger {
    pub fn add(&mut self, kind: Kind, address: u32, length: u32) -> &mut Breakpoint {
        let id = self.next_id;
        self.next_id += 1;
        self.breakpoints.push(Breakpoint { id, kind, address, length: length.max(1), condition: String::new(), log: String::new(), ignore: 0, hits: 0, enabled: true });
        self.breakpoints.last_mut().unwrap()
    }

    /// Call after changing the breakpoints.
    pub fn refresh(&mut self, b: &mut Board) {
        self.marked.clear();
        self.ranges.clear();
        (self.any_execute, self.any_interrupt, self.any_crash, self.any_line, self.any_watch) = (false, false, false, false, false);
        b.watches.clear();
        b.seen.clear();
        for p in self.breakpoints.iter().filter(|b| b.enabled) {
            match p.kind {
                Kind::Execute => {
                    self.any_execute = true;
                    let from = p.address & 0xFFFF;
                    if p.length <= 1024 {
                        self.marked.extend(from..from + p.length);
                    } else {
                        self.ranges.push((from, p.length));
                    }
                }
                Kind::Interrupt => self.any_interrupt = true,
                Kind::Crash => self.any_crash = true,
                Kind::Scanline => self.any_line = true,
                Kind::Read | Kind::Write | Kind::Access => {
                    self.any_watch = true;
                    let from = p.address & 0xFFFF;
                    b.watches.push(Watch { id: p.id, from, length: p.length, read: p.kind != Kind::Write, write: p.kind != Kind::Read });
                }
            }
        }
        self.line_was = b.mikey.line;
    }

    pub fn active(&self) -> bool {
        self.any_execute || self.any_interrupt || self.any_crash || self.any_line || self.any_watch || self.goal.is_some() || self.trace_on || self.profile_on
    }

    pub fn write_log(&mut self, at: u64, text: String) {
        self.log_total += 1;
        self.log.push_back(LogLine { number: self.log_total, at, text });
        if self.log.len() > 10_000 {
            self.log.pop_front();
        }
    }

    /// `Console::run`, watching.
    pub fn run(&mut self, c: &mut Console, target: u64, symbols: &Symbols) -> Stop {
        self.reason = None;
        while c.board.now < target {
            // (While the processor's asleep it isn't at an instruction, but in the middle of one.)
            if c.board.now != self.pass && !c.board.asleep {
                if let Some(r) = self.before(c, symbols) {
                    self.reason = Some(r);
                    self.goal = None;
                    return Stop::Debugger;
                }
            }
            if self.step(c, symbols) {
                self.goal = None;
                return Stop::Debugger;
            }
            if matches!(self.goal, Some(Goal::Scanline(line, after)) if c.board.now > after && c.board.mikey.line_start > after && c.board.mikey.line == line) {
                return self.reached("a scanline");
            }
            if c.board.mikey.frame_ready {
                c.board.mikey.frame_ready = false;
                if matches!(self.goal, Some(Goal::Frame(n)) if c.board.mikey.frame_number >= n) {
                    return self.reached("a frame");
                }
                return Stop::Frame;
            }
        }
        Stop::Done
    }

    fn reached(&mut self, what: &str) -> Stop {
        self.goal = None;
        self.reason = Some(stepped(&format!("Stepped to {what}.")));
        Stop::Debugger
    }

    /// Sees whether any breakpoint of a kind that `suits` stops it.
    fn any(&mut self, c: &Console, symbols: &Symbols, text: &str, suits: impl Fn(&Breakpoint) -> bool) -> bool {
        for n in 0..self.breakpoints.len() {
            if self.breakpoints[n].enabled && suits(&self.breakpoints[n]) {
                if let Some(r) = self.hit(n, c, symbols, text) {
                    self.reason = Some(r);
                    return true;
                }
            }
        }
        false
    }

    /// One instruction, recorded. True if something in it should stop the machine.
    fn step(&mut self, c: &mut Console, symbols: &Symbols) -> bool {
        let (pc, at, sp, slept) = (c.pc(), c.board.now, c.cpu.s, c.board.asleep);
        let waiting = if self.any_interrupt { c.board.mikey.asking() } else { 0 };
        let (instructions, interrupts) = (c.cpu.instructions, c.cpu.interrupts);
        let over = matches!(self.goal, Some(Goal::Line { over: true, away: None, .. }));
        let first = if over || self.any_crash { c.board.peek8(pc) } else { 0 };
        let op = if self.trace_on { std::array::from_fn(|i| c.board.peek8(along(pc, i as u32))) } else { [0; 3] };
        c.step();
        let ran = c.cpu.instructions != instructions;
        if self.profile_on && ran {
            let e = self.profile.entry(pc).or_insert((0, 0));
            *e = (e.0 + c.board.now - at, e.1.saturating_add(1));
        }
        if self.trace_on && ran {
            if self.trace.len() >= self.trace_size {
                self.trace.pop_front();
            }
            let z = &c.cpu;
            self.trace.push_back(Traced { pc, op, at, a: z.a, x: z.x, y: z.y, s: z.s, p: z.p });
        }
        if !c.board.seen.is_empty() {
            for s in std::mem::take(&mut c.board.seen) {
                if self.any(c, symbols, &tell(symbols, pc, &s), |b| b.id == s.id) {
                    return true;
                }
            }
        }
        // (A BRK counts itself as one, but it isn't something that interrupted it.)
        if self.any_interrupt && c.cpu.interrupts != interrupts && !ran {
            // (There can be several at once: the one that's wanted, if one is.)
            let wanted = self.breakpoints.iter().find(|b| b.enabled && b.kind == Kind::Interrupt && b.address > 0 && waiting >> (b.address - 1) & 1 != 0).map(|b| b.address);
            let first = wanted.unwrap_or(waiting.trailing_zeros().min(7) + 1);
            let mut text = format!("{}, at {}", source(first), symbols.name(pc));
            text[..1].make_ascii_uppercase();
            if self.any(c, symbols, &text, |b| b.kind == Kind::Interrupt && (b.address == 0 || waiting >> (b.address - 1) & 1 != 0)) {
                return true;
            }
        }
        if self.any_crash && ran && (first == 0 || !c.board.is_memory(pc)) {
            let text = if first == 0 { format!("BRK at {}", symbols.name(pc)) } else { format!("It’s at {}, where there’s no memory", symbols.name(pc)) };
            if self.any(c, symbols, &text, |b| b.kind == Kind::Crash) {
                return true;
            }
        }
        if self.any_line {
            let line = c.board.mikey.line;
            if line != self.line_was {
                // (One instruction can go on for more than a line.)
                let from = if line > self.line_was { self.line_was + 1 } else { 0 };
                self.line_was = line;
                let text = format!("The picture got to line {line}, at {}", symbols.name(c.pc()));
                if self.any(c, symbols, &text, |b| b.kind == Kind::Scanline && b.address <= line as u32 && b.address.saturating_add(b.length) > from as u32) {
                    return true;
                }
            }
        }
        match &mut self.goal {
            Some(Goal::Instructions(n)) if !slept => {
                *n = n.saturating_sub(1);
                if *n == 0 {
                    self.reason = Some(stepped("Stepped."));
                    return true;
                }
            }
            Some(Goal::Out(slot)) if ran && c.cpu.s > *slot => {
                self.reason = Some(stepped("Stepped out."));
                return true;
            }
            Some(Goal::Interrupt(n)) if c.cpu.interrupts > *n => {
                self.reason = Some(stepped("Stepped to an interrupt."));
                return true;
            }
            Some(Goal::Line { over: true, away: away @ None, .. }) if !slept => {
                let to = if ran { along(pc, 1 + isa::mode(first, c.cpu.bits).size() as u32) } else { pc };
                if !ran || first == 0x20 {
                    *away = Some((to, sp));
                }
            }
            _ => {}
        }
        false
    }

    /// Whether to stop before the instruction at PC.
    #[inline(always)]
    fn before(&mut self, c: &Console, symbols: &Symbols) -> Option<Reason> {
        let pc = c.pc();
        match &mut self.goal {
            Some(Goal::At { pc: to, sp }) if c.cpu.s >= *sp && pc == *to => return Some(stepped("Stepped.")),
            Some(Goal::Line { file, line, away, .. }) => {
                if away.is_some_and(|(to, sp)| pc == to && c.cpu.s >= sp) {
                    *away = None;
                }
                if away.is_none() && symbols.line(pc).is_some_and(|(f, l)| l != *line || f != file) {
                    return Some(stepped("Stepped."));
                }
            }
            _ => {}
        }
        if self.any_execute {
            if self.is_marked(pc) && self.any(c, symbols, &format!("Reached {}", symbols.name(pc)), |b| b.kind == Kind::Execute && pc.wrapping_sub(b.address) < b.length) {
                return self.reason.take();
            }
        }
        None
    }
    fn is_marked(&self, at: u32) -> bool {
        self.marked.contains(&at) || self.ranges.iter().any(|r| at.wrapping_sub(r.0) < r.1)
    }

    /// A breakpoint's been met: whether it stops.
    fn hit(&mut self, n: usize, c: &Console, symbols: &Symbols, text: &str) -> Option<Reason> {
        let view = View { c, symbols };
        let b = &mut self.breakpoints[n];
        if !b.condition.is_empty() {
            match expr::eval(&b.condition, &view) {
                Ok(0) => return None,
                Ok(_) => {}
                Err(e) => return Some(Reason { kind: "breakpoint".into(), text: format!("{text}, but its condition doesn’t work: {e}"), breakpoint: Some(b.id) }),
            }
        }
        b.hits += 1;
        if b.hits <= b.ignore {
            return None;
        }
        if !b.log.is_empty() {
            let line = expr::format(&b.log, &view);
            self.write_log(c.board.now, line);
            return None;
        }
        Some(Reason { kind: "breakpoint".into(), text: text.into(), breakpoint: Some(b.id) })
    }

    /// Whether a plain breakpoint would stop here: for running backwards, so nothing's counted or logged.
    /// `was` is the instruction just run.
    pub fn would_stop(&self, c: &mut Console, symbols: &Symbols, was: u32) -> Option<(u32, String)> {
        let seen = std::mem::take(&mut c.board.seen);
        let c = &*c;
        let view = View { c, symbols };
        let ok = |b: &Breakpoint| b.enabled && b.log.is_empty() && (b.condition.is_empty() || expr::eval(&b.condition, &view).is_ok_and(|v| v != 0));
        for s in &seen {
            if self.breakpoints.iter().any(|b| b.id == s.id && ok(b)) {
                return Some((s.id, tell(symbols, was, s)));
            }
        }
        if self.any_execute && !c.board.asleep {
            let pc = c.pc();
            if self.is_marked(pc) {
                if let Some(b) = self.breakpoints.iter().find(|b| b.kind == Kind::Execute && pc.wrapping_sub(b.address) < b.length && ok(b)) {
                    return Some((b.id, format!("Went back to {}", symbols.name(pc))));
                }
            }
        }
        None
    }
}

fn stepped(t: &str) -> Reason {
    Reason { kind: "step".into(), text: t.into(), breakpoint: None }
}
fn tell(symbols: &Symbols, pc: u32, s: &Seen) -> String {
    let (from, to) = (symbols.name(pc), symbols.name(s.address));
    if s.write { format!("{from} wrote ${:02X} to {to} (it was ${:02X})", s.value, s.was) } else { format!("{from} read ${:02X} from {to}", s.value) }
}
