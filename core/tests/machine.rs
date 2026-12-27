//! The whole machine, run from the programs that come with it and from small ones made here.

use lynx_core::cart::{crc, Boot, Cart, Start, Turn};
use lynx_core::console::{buttons, Model};
use lynx_core::expr::Nothing;
use lynx_core::session::Session;
use lynx_core::{asm, Console, Setup, Stop};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;

fn program(n: &str) -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../resources/programs").join(n).to_string_lossy().into()
}
fn session(n: &str) -> Session {
    Session::new(&json!({"path": program(n)})).unwrap()
}
fn ask(s: &mut Session, name: &str, a: Value) -> Value {
    s.command(name, &a).unwrap_or_else(|e| panic!("{name}: {e}"))
}
fn frames(s: &mut Session, n: u64) {
    let end = s.console.board.mikey.frame_number + n;
    while s.console.board.mikey.frame_number < end {
        s.run(10_000_000);
    }
}
fn value(s: &mut Session, e: &str) -> u64 {
    ask(s, "evaluate", json!({"expression": e}))["value"].as_u64().unwrap()
}
/// Runs until the debugger stops it, and says why.
#[track_caller]
fn until(s: &mut Session) -> Value {
    for _ in 0..900 {
        if s.run(10_000_000) == Stop::Debugger {
            return ask(s, "stop_reason", Value::Null);
        }
    }
    panic!("it never stopped");
}

fn small(source: &str, setup: Setup) -> Console {
    let p = asm::assemble(&format!("{source}\nstay: bra stay"), 0x400, &Nothing).unwrap_or_else(|e| panic!("{e}"));
    Console::new(Arc::new(p.cart()), setup)
}
fn go(c: &mut Console, frames: u32) {
    for _ in 0..frames {
        while c.run(u64::MAX) != Stop::Frame {}
    }
    c.settle();
}
/// How often what's heard on each side goes up through its middle in a second, and how loud it is.
fn heard(c: &mut Console, n: u32) -> [(f64, f64); 2] {
    go(c, 10);
    c.board.mikey.sound.output.clear();
    go(c, n);
    let out = std::mem::take(&mut c.board.mikey.sound.output);
    [0, 1].map(|side| {
        let v: Vec<f64> = out.iter().skip(side).step_by(2).map(|s| *s as f64).collect();
        let mean = v.iter().sum::<f64>() / v.len() as f64;
        let loud = (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / v.len() as f64).sqrt();
        // (Only if it goes some way past it: a ripple isn't a wave.)
        let (mut up, mut n) = (false, 0);
        for x in &v {
            if !up && x - mean > loud / 3.0 {
                up = true;
                n += 1;
            } else if x - mean < -loud / 3.0 {
                up = false;
            }
        }
        (n as f64 * 48000.0 / v.len() as f64, loud)
    })
}

// MARK: What's done over and over

#[test]
fn the_same_every_time() {
    for n in ["Hello.asm", "Updraft.asm", "Cairn.asm"] {
        let run = || {
            let mut s = session(n);
            for f in 0..400u64 {
                s.input(if f % 50 == 20 { 0x10 } else { 1 << (f / 30 % 4) });
                frames(&mut s, 1);
            }
            (s.console.save_state(), s.console.board.mikey.frame.pixels.clone(), s.console.board.mikey.sound.output.clone())
        };
        assert!(run() == run(), "{n}");
    }
}

#[test]
fn states_go_back_to_where_they_were() {
    let mut s = session("Updraft.asm");
    s.input(0x10);
    frames(&mut s, 45);
    let state = s.console.save_state();
    frames(&mut s, 30);
    let (after, picture) = (s.console.save_state(), s.console.board.mikey.frame.pixels.clone());
    s.load_state(&state).unwrap();
    frames(&mut s, 30);
    assert!(s.console.save_state() == after && s.console.board.mikey.frame.pixels == picture);
    // In the middle of Suzy's drawing too.
    let mut c = small(" lda #1\n sta $FC90", Setup::default());
    go(&mut c, 2);
    let mut s = session("Updraft.asm");
    frames(&mut s, 100);
    while !s.console.board.asleep {
        s.console.step();
    }
    let state = s.console.save_state();
    let on = |s: &mut Session| {
        (0..5000).for_each(|_| s.console.step());
        s.console.save_state()
    };
    let there = on(&mut s);
    s.load_state(&state).unwrap();
    assert!(on(&mut s) == there);

    // Ones that are no good are turned down, and nothing's changed.
    let mut bad = after.clone();
    bad.truncate(5000);
    let now = s.console.save_state();
    assert!(s.load_state(&bad).is_err() && s.console.save_state() == now);
    assert!(s.load_state(b"nonsense").is_err());
    let other = session("Hello.asm").console.save_state();
    assert!(s.load_state(&other).unwrap_err().contains("different game"));
    let mut first = Session::new(&json!({"path": program("Updraft.asm"), "console": "lynx1"})).unwrap();
    assert!(first.load_state(&after).unwrap_err().contains("other model"));
}

/// States that have been damaged in any way at all do no harm: they're turned down, or they run.
#[test]
fn damaged_states() {
    let mut s = session("Updraft.asm");
    frames(&mut s, 30);
    let good = s.console.save_state();
    let mut seed = 12345u64;
    let mut chance = |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    for i in 0..300 {
        let mut b = good.clone();
        for _ in 0..1 + chance(8) {
            // (Half of them in what isn't just memory.)
            let from = if i % 2 == 0 { 17 } else { b.len() - 600 };
            let at = from + chance(b.len() - from);
            b[at] = chance(256) as u8;
        }
        if s.load_state(&b).is_ok() {
            (0..3).for_each(|_| { s.run(300_000); });
            for n in ["status", "hardware", "registers", "sprites", "call_stack"] {
                let _ = s.command(n, &Value::Null);
            }
        }
    }
    s.load_state(&good).unwrap();
    assert!(s.console.save_state() == good);
}

#[test]
fn going_back() {
    let mut s = session("Updraft.asm");
    for f in 0..240u16 {
        s.input(if f == 20 { 0x10 } else { 1 << (f / 30 % 4) });
        frames(&mut s, 1);
    }
    let (now, state, picture) = (s.console.board.now, s.console.save_state(), s.console.board.mikey.frame.pixels.clone());
    let line = ask(&mut s, "timeline", Value::Null);
    assert!(line["snapshots"].as_array().unwrap().len() >= 7);
    ask(&mut s, "rewind", json!({"seconds": 2}));
    assert!(s.console.seconds() < now as f64 / lynx_core::board::HZ as f64 - 1.9);
    // And forward again: exactly, what was held and all.
    ask(&mut s, "go_to", json!({"at": now}));
    assert!(s.console.board.now == now && s.console.save_state() == state, "it's all as it was");
    // (The picture's shown as it is just then, when it's stopped: so some of the next one's there.)
    assert_eq!(s.console.board.mikey.frame.pixels.len(), picture.len());

    // An instruction at a time: even where the processor sleeps.
    let ran = |s: &Session| s.console.cpu.instructions + s.console.cpu.interrupts;
    ask(&mut s, "step", json!({"kind": "to", "address": "Draw.wait"}));
    until(&mut s);
    let before = ran(&s);
    ask(&mut s, "step", json!({"kind": "into", "count": 25}));
    until(&mut s);
    assert_eq!(ran(&s), before + 25);
    let regs = |s: &Session| (s.console.cpu.pc, s.console.cpu.a, s.console.cpu.x, s.console.cpu.y);
    for _ in 0..30 {
        let there = (regs(&s), ran(&s));
        ask(&mut s, "step", json!({"kind": "into"}));
        until(&mut s);
        assert_eq!(ran(&s), there.1 + 1);
        ask(&mut s, "back", Value::Null);
        assert_eq!((regs(&s), ran(&s)), there);
        ask(&mut s, "step", json!({"kind": "into"}));
        until(&mut s);
    }

    // Back to when something was last written.
    let there = s.console.board.now;
    ask(&mut s, "add_breakpoint", json!({"kind": "write", "address": "Held"}));
    let r = ask(&mut s, "reverse_continue", Value::Null);
    assert!(r["reason"]["text"].as_str().unwrap().contains("to Held"), "{r}");
    assert!(s.console.board.now < there);
}

/// What's changed from outside is part of the past too.
#[test]
fn going_back_over_a_change() {
    let mut s = session("Hello.asm");
    frames(&mut s, 60);
    ask(&mut s, "assemble", json!({"address": "$9000", "source": " lda #0\nloop: inc a\n bra loop", "write": true}));
    ask(&mut s, "set_register", json!({"name": "p", "value": 4}));
    ask(&mut s, "set_register", json!({"name": "pc", "value": "$9000"}));
    ask(&mut s, "step", json!({"kind": "into", "count": 20}));
    until(&mut s);
    assert_eq!((s.console.cpu.pc, s.console.cpu.a), (0x9003, 10));
    ask(&mut s, "back", json!({"count": 2}));
    assert_eq!((s.console.cpu.pc, s.console.cpu.a), (0x9003, 9));
    ask(&mut s, "back", json!({"count": 18}));
    assert_eq!(s.console.cpu.pc, 0x9000);
}

// MARK: The debugger

#[test]
fn breakpoints() {
    let mut s = session("Updraft.asm");
    // Its symbols and lines are known, from having been assembled.
    let b = ask(&mut s, "add_breakpoint", json!({"address": "Fly"}));
    assert!(b["file"].as_str().unwrap().ends_with("Updraft.asm") && b["place"] == "Fly", "{b}");
    let r = until(&mut s);
    assert_eq!((r["breakpoint"].clone(), r["text"].clone()), (b["id"].clone(), json!("Reached Fly")));
    let calls = ask(&mut s, "call_stack", Value::Null);
    let names: Vec<&str> = calls.as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap()).collect();
    assert_eq!(names[0], "Fly");
    assert!(names[1].starts_with("Title.loop"), "{names:?}");
    let clear = json!({"all": true});
    ask(&mut s, "delete_breakpoint", clear.clone());

    // Memory.
    ask(&mut s, "add_breakpoint", json!({"kind": "write", "address": "Ticks", "condition": "b[Ticks] > 3"}));
    assert!(until(&mut s)["text"].as_str().unwrap().contains(" wrote $"));
    ask(&mut s, "delete_breakpoint", clear.clone());
    ask(&mut s, "add_breakpoint", json!({"kind": "read", "address": "PlaneX"}));
    assert!(until(&mut s)["text"].as_str().unwrap().contains("read $"));
    ask(&mut s, "delete_breakpoint", clear.clone());
    ask(&mut s, "add_breakpoint", json!({"kind": "write", "address": "SPRGO"}));
    assert!(until(&mut s)["text"].as_str().unwrap().contains("SPRGO"));
    ask(&mut s, "delete_breakpoint", clear.clone());

    // A log point doesn't stop it; ignoring lets it pass; a line of the picture; an interrupt.
    ask(&mut s, "add_breakpoint", json!({"address": "Fly", "log": "at {b[PlaneX]} {a:x}"}));
    ask(&mut s, "add_breakpoint", json!({"address": "Fly", "ignore": 3}));
    until(&mut s);
    assert_eq!(ask(&mut s, "log", Value::Null)["lines"].as_array().unwrap().len(), 4);
    ask(&mut s, "delete_breakpoint", clear.clone());
    ask(&mut s, "add_breakpoint", json!({"kind": "scanline", "address": 100}));
    until(&mut s);
    assert_eq!(s.console.board.mikey.line, 100);
    ask(&mut s, "delete_breakpoint", clear.clone());
    for (source, says) in [("vblank", "Timer 2"), ("timer0", "Timer 0")] {
        ask(&mut s, "add_breakpoint", json!({"kind": "interrupt", "source": source}));
        let r = until(&mut s);
        assert_eq!(s.symbols.describe(s.console.pc()).unwrap(), "Interrupt", "{r}");
        assert!(r["text"].as_str().unwrap().starts_with(says), "{r}");
        ask(&mut s, "delete_breakpoint", clear.clone());
    }
    for bad in [json!({"address": "nowhere"}), json!({"address": "Main", "condition": "a +"}), json!({"kind": "odd"}), json!({"address": "$FD00"}), json!({"address": 70000})] {
        assert!(s.command("add_breakpoint", &bad).is_err(), "{bad}");
    }
    // Something gone wrong: a BRK, and running where there's only hardware.
    ask(&mut s, "add_breakpoint", json!({"kind": "crash"}));
    for (code, says) in [(" sei\n brk", "BRK at"), (" jmp $FD00", "It’s at TIM0BKUP")] {
        ask(&mut s, "assemble", json!({"address": "$9000", "source": code, "write": true}));
        ask(&mut s, "set_register", json!({"name": "pc", "value": "$9000"}));
        let r = until(&mut s);
        assert!(r["text"].as_str().unwrap().starts_with(says), "{r}");
    }
}

#[test]
fn stepping() {
    let mut s = session("Hello.asm");
    ask(&mut s, "add_breakpoint", json!({"address": "Loop"}));
    until(&mut s);
    ask(&mut s, "delete_breakpoint", json!({"all": true}));
    let source = std::fs::read_to_string(program("Hello.asm")).unwrap();
    let call = source.lines().position(|l| l.contains("jsr Letters")).unwrap() as u64 + 1;
    let mut step = |k: &str| {
        ask(&mut s, "step", json!({"kind": k}));
        until(&mut s);
        let v = ask(&mut s, "status", Value::Null);
        let pc = v["pc"].as_u64().unwrap();
        (v["place"].as_str().unwrap_or("").to_string(), ask(&mut s, "source_line", json!({"address": pc}))["line"].as_u64().unwrap_or(0), s.console.cpu.s)
    };
    // Over a call, and into and out of one.
    let mut at = step("over");
    let sp = at.2;
    while at.1 != call {
        at = step("line_over");
        assert_eq!(at.2, sp);
    }
    let (p, ..) = step("into");
    assert_eq!(p, "Letters");
    let (p, l, s2) = step("out");
    assert!(p.starts_with("Loop+") && l == call + 1 && s2 == sp, "{p} {l}");
    ask(&mut s, "step", json!({"kind": "scanline", "line": 30}));
    until(&mut s);
    assert_eq!(s.console.board.mikey.line, 30);
    let f = s.console.board.mikey.frame_number;
    ask(&mut s, "step", json!({"kind": "frame"}));
    until(&mut s);
    assert_eq!(s.console.board.mikey.frame_number, f + 1);
    ask(&mut s, "step", json!({"kind": "to", "address": "Bounce"}));
    until(&mut s);
    assert_eq!(s.symbols.describe(s.console.pc()).unwrap(), "Bounce");
}

#[test]
fn looking_and_changing() {
    let mut s = session("Updraft.asm");
    frames(&mut s, 60);
    let v = ask(&mut s, "disassemble", json!({"address": "Play", "count": 4, "before": 2}));
    let v = v.as_array().unwrap();
    assert!(v.len() == 4 && v[2]["symbol"] == "Play", "{v:?}");
    for n in ["registers", "hardware", "sprites", "status", "cartridge", "trace", "profile", "picture_log", "memories", "breakpoints", "timeline"] {
        ask(&mut s, n, Value::Null);
    }
    let h = ask(&mut s, "hardware", Value::Null);
    assert_eq!((h["timers"].as_array().unwrap().len(), h["sound"]["voices"].as_array().unwrap().len(), h["picture"]["lines"].as_u64()), (8, 4, Some(105)));
    assert!((h["timers"][0]["hz"].as_f64().unwrap() - 6289.3).abs() < 0.1 && (h["timers"][2]["hz"].as_f64().unwrap() - 59.898).abs() < 0.001);
    let list = ask(&mut s, "sprites", Value::Null);
    assert!(list.as_array().unwrap().len() > 5 && list.as_array().unwrap().iter().any(|x| x["bits"] == 4 && x["packed"] == true), "{list}");
    ask(&mut s, "options", json!({"logPicture": true, "mutedVoices": 0xF}));
    frames(&mut s, 60);
    s.console.board.mikey.sound.output.clear();
    frames(&mut s, 5);
    assert!(s.console.board.mikey.sound.output.iter().all(|v| v.abs() < 8), "it's silent");
    // The sky's a new colour on each line, just before it.
    let l = ask(&mut s, "picture_log", Value::Null);
    let l: Vec<i64> = l["changes"].as_array().unwrap().iter().filter(|c| c["name"] == "GREEN0").map(|c| c["y"].as_i64().unwrap()).collect();
    assert!(l.len() == 102 && l[0] == 0 && l.windows(2).all(|w| w[1] == w[0] + 1), "{l:?}");
    // All of its memories.
    for (space, at) in [("palette", 0x1Eu32), ("ram", 0x9000), ("cpu", 0x9100), ("rom", 0x800), ("eeprom", 0x10), ("bootrom", 0x20)] {
        ask(&mut s, "poke", json!({"space": space, "address": at, "hex": "4601"}));
        assert_eq!(ask(&mut s, "peek", json!({"space": space, "address": at, "length": 2}))["hex"].as_str().unwrap().replace(' ', ""), "4601", "{space}");
    }
    assert!(s.command("poke", &json!({"space": "palette", "address": 31, "hex": "1234"})).is_err());
    let f = ask(&mut s, "search", json!({"hex": "4601"}));
    assert!(!f["addresses"].as_array().unwrap().is_empty());
    // A patch, and running it.
    ask(&mut s, "assemble", json!({"address": "$9000", "source": " lda #$12\nloop: bra loop", "write": true}));
    assert_eq!(value(&mut s, "w[$9000]"), 0x12A9);
    ask(&mut s, "set_register", json!({"name": "x", "value": 0x42}));
    assert_eq!(s.console.cpu.x, 0x42);
    // Profiling and tracing.
    ask(&mut s, "profile", json!({"on": true}));
    ask(&mut s, "trace", json!({"on": true}));
    frames(&mut s, 5);
    assert!(ask(&mut s, "profile", json!({"on": false}))["functions"].as_array().unwrap().iter().any(|f| f["name"].as_str().unwrap().starts_with("SkyLine")));
    assert_eq!(ask(&mut s, "trace", json!({"on": false, "count": 10}))["lines"].as_array().unwrap().len(), 10);
    for what in ["screen", "buffer", "drawing", "collisions", "palette", "sprites", "sprite"] {
        let p = lynx_core::inspect::picture(&s.console, what, &Value::Null).unwrap();
        assert!(p.0 > 0 && p.2.len() == p.0 * p.1, "{what}");
    }
    assert!(s.command("nonsense", &Value::Null).is_err());
    // Something that can be run elsewhere.
    let d = std::env::temp_dir().join(format!("maclynx-build-{}.o", std::process::id()));
    lynx_core::session::lone_command("build", &json!({"path": program("Updraft.asm"), "to": d})).unwrap();
    let v = lynx_core::session::lone_command("look", &json!({"path": d})).unwrap();
    std::fs::remove_file(&d).unwrap();
    assert_eq!((v["start"].as_str(), v["address"].as_u64()), (Some("program"), Some(0x400)));
}

// MARK: The programs, played

/// Someone who's good at it: goes for the next ring, and out of the way of a storm.
fn fly(s: &mut Session, n: u32) {
    for _ in 0..n {
        let r = |a: u32| s.console.board.ram[a as usize];
        let sym = |n: &str| s.symbols.address(n).unwrap();
        let word = |l: u8, h: u8| i16::from_le_bytes([l, h]) as i32;
        let (kind, away, tx, th, ty, tyh) = (sym("Kind"), sym("Away"), sym("ThingX"), sym("ThingXH"), sym("ThingY"), sym("ThingYH"));
        let (x, y) = (word(r(sym("PlaneX")), r(sym("PlaneX") + 1)), word(r(sym("PlaneY")), r(sym("PlaneY") + 1)));
        let next = (0..8u32).filter(|i| r(kind + i) != 0).min_by_key(|i| r(away + i));
        let mut held = 0;
        if let Some(i) = next {
            let (gx, gy) = (word(r(tx + i), r(th + i)), word(r(ty + i), r(tyh + i)));
            let storm = r(kind + i) == 2;
            let to = if storm { if x > gx { gx + 60 } else { gx - 60 } } else { gx };
            let speed = r(sym("SpeedX")) as i8 as i32;
            held |= if to - x - speed / 2 > 3 { 2 } else if to - x - speed / 2 < -3 { 8 } else { 0 };
            let speed = r(sym("SpeedY")) as i8 as i32;
            held |= if gy - y - speed / 2 > 3 { 4 } else if gy - y - speed / 2 < -3 { 1 } else { 0 };
        }
        s.input(held);
        frames(s, 1);
    }
}

#[test]
fn updraft_can_be_played_and_keeps_its_best() {
    let mut s = session("Updraft.asm");
    frames(&mut s, 60);
    assert_eq!(value(&mut s, "b[Best] + b[Best+1] + b[Best+2]"), 0, "nothing's been kept yet");
    s.input(0x10);
    frames(&mut s, 5);
    fly(&mut s, 1800);
    let score = |s: &mut Session, n: &str| value(s, &format!("b[{n}] + b[{n}+1] * 256 + b[{n}+2] * 65536"));
    let good = score(&mut s, "Score");
    assert!(good >= 0x500 && value(&mut s, "b[Lives]") == 3, "{good:X}");
    // Then nobody's flying it, right in the way of the storms.
    s.input(0);
    for _ in 0..12000 {
        if value(&mut s, "b[Lives]") == 0 {
            break;
        }
        frames(&mut s, 1);
    }
    frames(&mut s, 30);
    let last = score(&mut s, "Score");
    assert!(last >= good && score(&mut s, "Best") == last, "{last:X}");
    let saved = s.console.board.save.clone();
    assert_eq!((saved.len(), saved[3]), (128, 0x5A));
    // Turning it off doesn't lose it, and another console can have it.
    ask(&mut s, "power_cycle", Value::Null);
    frames(&mut s, 60);
    assert_eq!(score(&mut s, "Best"), last);
    let mut t = session("Updraft.asm");
    assert!(t.load_ram(&saved));
    frames(&mut t, 60);
    assert_eq!(score(&mut t, "Best"), last);
    ask(&mut t, "clear_ram", Value::Null);
    frames(&mut t, 60);
    assert_eq!(score(&mut t, "Best"), 0);
}

#[test]
fn cairn_can_be_played() {
    let mut s = session("Cairn.asm");
    assert_eq!(s.console.board.turn, Turn::Left);
    frames(&mut s, 30);
    s.input(0x10);
    frames(&mut s, 8);
    s.input(0);
    for _ in 0..3000 {
        frames(&mut s, 1);
        // (It's one picture before a button's noticed.)
        let close = value(&mut s, "b[Swings + ((b[Sways] + b[Quick]) & 255)] + 2 - b[PileX + b[Top]]") as i32;
        let ready = value(&mut s, "b[Falling]") == 0;
        s.input(if ready && (1..=3).contains(&close) { 0x10 } else { 0 });
        assert_eq!(value(&mut s, "b[Over]"), 0, "at {:X}, {close} out", value(&mut s, "b[Height]"));
    }
    assert!(value(&mut s, "b[Height]") >= 0x12, "{:X}", value(&mut s, "b[Height]"));
    let v = ask(&mut s, "status", Value::Null);
    assert_eq!((v["width"].as_u64(), v["height"].as_u64(), v["turn"].as_str()), (Some(102), Some(160), Some("left")));
}

// MARK: Which way up

#[test]
fn turned_pictures() {
    // A dot in the top left corner, as the console has it, and one to its right.
    let source = " lda #$20\n sta $FD95\n stz $FD94\n lda #$0F\n sta $FDA1\n sta $FDB2\n lda #$12\n sta $2000";
    let (green, red) = (0xFF00_FF00, 0xFF00_00FF);
    for (turn, size, at) in [(Turn::None, (160, 102), [(0, 0), (1, 0)]), (Turn::Over, (160, 102), [(159, 101), (158, 101)]), (Turn::Right, (102, 160), [(101, 0), (101, 1)]), (Turn::Left, (102, 160), [(0, 159), (0, 158)])] {
        let mut c = small(source, Setup { turn: Some(turn), ..Default::default() });
        go(&mut c, 3);
        let (w, h, px) = c.picture();
        assert_eq!((w, h), size, "{turn:?}");
        assert_eq!(at.map(|(x, y)| px[y * w + x]), [green, red], "{turn:?}");
    }
    // Which way up it's held decides what the pad's saying.
    let held = |turn, b: &[&str]| {
        let mut c = small("again: lda $FCB0\n sta $80\n lda $FCB1\n sta $81\n bra again", Setup { turn: Some(turn), ..Default::default() });
        c.board.pad.buttons = buttons(b).unwrap();
        go(&mut c, 2);
        (c.board.ram[0x80], c.board.ram[0x81])
    };
    assert_eq!(held(Turn::None, &["up", "a", "pause"]), (0x81, 7));
    assert_eq!((held(Turn::Left, &["up"]).0, held(Turn::Right, &["up"]).0, held(Turn::Over, &["up", "option1"]).0), (0x10, 0x20, 0x48));
    assert!(buttons(&["fire"]).is_err());
}

// MARK: Sound

#[test]
fn tones() {
    // 440 Hz: twelve steps to a wave, a count each microsecond.
    let tone = |setup: Setup, more: &str| small(&format!(" lda #100\n sta $FD20\n lda #$20\n sta $FD21\n lda #188\n sta $FD24\n lda #$18\n sta $FD25\n{more}"), setup);
    let [l, r] = heard(&mut tone(Setup::default(), ""), 60);
    assert!((l.0 - 440.9).abs() < 1.5 && l == r, "{l:?} {r:?}");
    // A quarter as loud on the left, and nothing on the right; which the first Lynx knows nothing of.
    let some = " lda #$40\n sta $FD40\n lda #$FF\n sta $FD44";
    let [a, b] = heard(&mut tone(Setup::default(), some), 60);
    assert!((a.1 / l.1 - 4.0 / 15.0).abs() < 0.01 && b.1 < 1.0, "{a:?} {b:?}");
    let [a, b] = heard(&mut tone(Setup { model: Model::First, ..Default::default() }, some), 60);
    assert!(a == b && (a.1 / l.1 - 1.0).abs() < 0.01);
    let [_, b] = heard(&mut tone(Setup::default(), " lda #$01\n sta $FD50"), 60);
    assert!(b.1 < 1.0, "it's turned off on the right: {b:?}");
}

// MARK: Starting

#[test]
fn starting() {
    // What the boot ROM leaves, whichever it was.
    let mut c = small(" sta $80\n stx $81\n sty $82\n lda $FFF9\n sta $83\n lda $FD01\n sta $84\n lda $FD08\n sta $85\n lda $0400\n sta $86", Setup::default());
    go(&mut c, 3);
    assert_eq!(c.board.ram[0x80..0x87], [0, 0, 0, 0x70 | 0x80, 0x18, 104, 0x85]);
    // One that's encrypted isn't started: it says so. And it says so of nothing at all.
    let encrypted = Cart::new(&[&b"LYNX\0\x04\0\0\x01\0Something"[..], &[0; 45], &[0x5A; 0x4_0000]].concat()).unwrap();
    assert_eq!((encrypted.start, encrypted.title.as_str()), (Start::Encrypted, "Something"));
    let mut seen = vec![];
    for cart in [encrypted.clone(), Cart::empty()] {
        let mut c = Console::new(Arc::new(cart), Setup::default());
        go(&mut c, 10);
        assert!(c.board.is_memory(c.pc()));
        seen.push(crc(&c.board.mikey.frame.pixels.iter().flat_map(|p| p.to_le_bytes()).collect::<Vec<_>>()));
    }
    assert!(seen[0] != seen[1]);
    // With someone's own ROM it's up to that. This one reads the start of the third block, by our own routine's way in.
    let mut rom = Boot::ours().rom;
    let code = asm::assemble(" lda #2\n jsr $FE00\n lda $FCB2\n sta $80\n lda $FCB2\n sta $81\nstay: bra stay", 0xFE40, &Nothing).unwrap().image().1;
    rom[0x40..0x40 + code.len()].copy_from_slice(&code);
    (rom[0x1FC], rom[0x1FD]) = (0x40, 0xFE);
    let boot = Arc::new(Boot::new(&rom).unwrap());
    let mut with = encrypted;
    (with.rom[2 * 1024], with.rom[2 * 1024 + 1]) = (0x12, 0x34);
    let mut c = Console::new(Arc::new(with), Setup { boot: Some(boot.clone()), ..Default::default() });
    go(&mut c, 3);
    assert!(!c.board.boot.ours && c.board.ram[0x80..0x82] == [0x12, 0x34]);
    // A program doesn't need it.
    assert!(small("", Setup { boot: Some(boot), ..Default::default() }).board.boot.ours);
}

/// Whatever's opened, however odd, it's either turned down or run.
#[test]
fn nonsense_does_no_harm() {
    let mut seed = 99u64;
    let mut chance = |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    for i in 0..60 {
        let mut b: Vec<u8> = (0..[8192, 16384, 24576, 1 << 17, 5000, 0x60000][i % 6]).map(|_| chance(256) as u8).collect();
        if i % 2 == 0 {
            b[..4].copy_from_slice(b"LYNX");
        } else {
            b[..10].copy_from_slice(&[0x80, 8, chance(256) as u8, 0, 0x20, 0, b'B', b'S', b'9', b'3']);
        }
        if let Ok(cart) = Cart::new(&b) {
            let model = [Model::First, Model::Second][i / 2 % 2];
            let mut c = Console::new(Arc::new(cart), Setup { model, ..Setup::default() });
            for _ in 0..5 {
                c.run(c.board.now + 1_000_000);
            }
            c.compose();
        }
    }
}
