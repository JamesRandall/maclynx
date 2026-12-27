//! The processor, an instruction at a time, against SingleStepTests' set for
//! Synertek's 65C02 (https://github.com/SingleStepTests/65x02, MIT), which is
//! the one without instructions for single bits, as the first Lynx's is:
//! what's left in the registers and memory, and what's on the bus in every cycle.
//!
//!     LYNX_CPU_TESTS=…/synertek65c02/v1 cargo test --profile quick --test cpu -- --nocapture

use lynx_core::cpu::{Bus, Cpu, D, U};
use lynx_core::isa::{mode, Mode};
use serde_json::Value;

/// All the memory there could be, and nothing else.
struct Flat {
    memory: Vec<u8>,
    cycles: Vec<(char, u16, u8)>,
}

impl Bus for Flat {
    fn read(&mut self, a: u16) -> u8 {
        let v = self.memory[a as usize];
        self.cycles.push(('r', a, v));
        v
    }
    fn write(&mut self, a: u16, v: u8) {
        self.memory[a as usize] = v;
        self.cycles.push(('w', a, v));
    }
    fn idle(&mut self) {
        self.cycles.push(('-', 0, 0));
    }
    fn interrupt(&self) -> bool {
        false
    }
}

fn n(v: &Value) -> u16 {
    v.as_u64().unwrap() as u16
}
fn state(v: &Value) -> (Cpu, Vec<(u16, u8)>) {
    let c = Cpu { a: n(&v["a"]) as u8, x: n(&v["x"]) as u8, y: n(&v["y"]) as u8, s: n(&v["s"]) as u8, p: n(&v["p"]) as u8, pc: n(&v["pc"]), ..Cpu::default() };
    (c, v["ram"].as_array().unwrap().iter().map(|e| (n(&e[0]), n(&e[1]) as u8)).collect())
}
fn registers(c: &Cpu) -> (u8, u8, u8, u8, u8, u16) {
    (c.a, c.x, c.y, c.s, c.p, c.pc)
}

/// Whether it's one that takes another cycle, on their chip, when adding the
/// index goes into another page. The Lynx's never does.
fn crosses(op: u8, before: &Cpu, m: &[u8]) -> bool {
    let (b, z) = (|i: u16| m[before.pc.wrapping_add(i) as usize], |i: u8| m[i as usize]);
    let (at, by) = match mode(op, false) {
        Mode::AbsoluteX => (u16::from_le_bytes([b(1), b(2)]), before.x),
        Mode::AbsoluteY => (u16::from_le_bytes([b(1), b(2)]), before.y),
        Mode::IndirectY => (u16::from_le_bytes([z(b(1)), z(b(1).wrapping_add(1))]), before.y),
        _ => return false,
    };
    !matches!(op, 0x91 | 0x99 | 0x9D | 0x9E | 0xDE | 0xFE) && at >> 8 != at.wrapping_add(by as u16) >> 8
}

/// The ones that aren't instructions on either chip, but that take up a
/// different number of bytes or cycles on theirs than they do on the Lynx's.
fn theirs(op: u8) -> bool {
    op & 7 == 7 || matches!(op, 0x5C | 0xCB | 0xDB)
}

struct Result {
    passed: usize,
    total: usize,
    crossed: usize,
    why: Option<String>,
}

fn file(op: u8, tests: &[Value], bus: &mut Flat) -> Result {
    let mut r = Result { passed: 0, total: tests.len(), crossed: 0, why: None };
    for t in tests {
        let (mut c, before) = state(&t["initial"]);
        let (want, after) = state(&t["final"]);
        for (a, v) in &before {
            bus.memory[*a as usize] = *v;
        }
        let mut cycles: Vec<(char, u16, u8)> = t["cycles"].as_array().unwrap().iter().map(|c| (c[2].as_str().unwrap().chars().next().unwrap(), n(&c[0]), n(&c[1]) as u8)).collect();
        bus.cycles.clear();
        if crosses(op, &c, &bus.memory) {
            // (It's the one before the address is right; which decimal sums have another after.)
            let last = cycles.len() - 1;
            let sum = matches!(op >> 5, 3 | 7) && op & 3 == 1;
            cycles.remove(if op & 15 == 14 && op != 0xBE { last - 3 } else { last - 1 - (sum && c.p & D != 0) as usize });
            r.crossed += 1;
        }
        c.step(bus);
        let mut wrong = vec![];
        if registers(&c) != registers(&want) {
            wrong.push(format!("registers {:X?}, not {:X?}", registers(&c), registers(&want)));
        }
        if let Some((a, v)) = after.iter().find(|(a, v)| bus.memory[*a as usize] != *v) {
            wrong.push(format!("${a:04X} is {:02X}, not {v:02X}", bus.memory[*a as usize]));
        }
        // (Where we've a cycle with nothing in it, theirs reads something and throws it away.)
        if cycles.len() != bus.cycles.len() || cycles.iter().zip(&bus.cycles).any(|(w, g)| if g.0 == '-' { w.0 != 'r' } else { w != g }) {
            wrong.push(format!("cycles {:X?}, not {cycles:X?}", bus.cycles));
        }
        if wrong.is_empty() {
            r.passed += 1;
        } else if r.why.is_none() {
            r.why = Some(format!("{}: {}", t["name"], wrong.join("; ")));
        }
        for (a, _) in before.iter().chain(&after) {
            bus.memory[*a as usize] = 0;
        }
        for (kind, a, _) in &bus.cycles {
            if *kind == 'w' {
                bus.memory[*a as usize] = 0;
            }
        }
    }
    r
}

#[test]
fn single_step() {
    let Ok(dir) = std::env::var("LYNX_CPU_TESTS") else {
        println!("LYNX_CPU_TESTS isn’t set: skipped");
        return;
    };
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results = std::sync::Mutex::new(vec![]);
    std::thread::scope(|s| {
        for _ in 0..3 {
            s.spawn(|| {
                let mut bus = Flat { memory: vec![0; 0x1_0000], cycles: vec![] };
                loop {
                    let op = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if op > 255 {
                        break;
                    }
                    if theirs(op as u8) {
                        continue;
                    }
                    let b = std::fs::read(format!("{dir}/{op:02x}.json")).unwrap();
                    let tests: Vec<Value> = serde_json::from_slice(&b).unwrap();
                    results.lock().unwrap().push((op, file(op as u8, &tests, &mut bus)));
                }
            });
        }
    });
    let mut r = results.into_inner().unwrap();
    r.sort_by_key(|r| r.0);
    for (op, r) in &r {
        if r.passed != r.total {
            println!("{op:02X}: {} of {}. {}", r.passed, r.total, r.why.clone().unwrap_or_default());
        }
    }
    let (passed, total, crossed) = r.iter().fold((0, 0, 0), |s, r| (s.0 + r.1.passed, s.1 + r.1.total, s.2 + r.1.crossed));
    println!("65C02: {passed} of {total} passed, in {} files ({crossed} of them a cycle shorter than theirs, as the Lynx’s is); 35 files left out for codes that do something else there", r.len());
    assert_eq!(r.len(), 221);
    assert_eq!(passed, total);
}

/// The second Lynx's processor has these, and theirs hasn't.
#[test]
fn single_bits() {
    let run = |code: &[u8], z: u8| {
        let mut bus = Flat { memory: vec![0; 0x1_0000], cycles: vec![] };
        bus.memory[0x200..0x200 + code.len()].copy_from_slice(code);
        bus.memory[0x10] = z;
        let mut c = Cpu { pc: 0x200, bits: true, p: U, ..Cpu::default() };
        c.step(&mut bus);
        (c.pc, bus.memory[0x10], bus.cycles.len(), c.p)
    };
    assert_eq!(run(&[0x37, 0x10], 0xFF), (0x202, 0xF7, 5, U), "rmb3");
    assert_eq!(run(&[0xF7, 0x10], 0x00), (0x202, 0x80, 5, U), "smb7");
    assert_eq!(run(&[0x0F, 0x10, 0x10], 0xFE), (0x213, 0xFE, 6, U), "bbr0 that goes");
    assert_eq!(run(&[0x0F, 0x10, 0x10], 0x01), (0x203, 0x01, 5, U), "bbr0 that doesn’t");
    assert_eq!(run(&[0xFF, 0x10, 0x80], 0x80), (0x183, 0x80, 7, U), "bbs7 into another page");
}
