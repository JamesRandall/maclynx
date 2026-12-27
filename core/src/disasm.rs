//! The 65SC02's instructions, as text: the way its makers and ca65 have them.

use crate::cpu::Cpu;
use crate::isa::{mode, name, Mode};

pub struct Instruction {
    pub bytes: Vec<u8>,
    pub text: String,
    /// Where it goes to, if it's a jump, branch or call that says.
    pub target: Option<u32>,
    pub is_call: bool,
}
impl Instruction {
    pub fn length(&self) -> u32 {
        self.bytes.len() as u32
    }
}

/// Whether an instruction stops what's after it from being reached.
pub fn ends(op: u8) -> bool {
    matches!(op, 0x40 | 0x60 | 0x4C | 0x6C | 0x7C | 0x80)
}

/// `label` names places. `bits` is whether it's the second Lynx's, which has more.
pub fn disassemble(at: u32, bits: bool, read: &dyn Fn(u32) -> u8, label: &dyn Fn(u32) -> Option<String>) -> Instruction {
    let pc = at as u16;
    let op = read(pc as u32);
    let mode = mode(op, bits);
    let n = mode.size() as u16;
    let bytes: Vec<u8> = (0..=n).map(|i| read(pc.wrapping_add(i) as u32)).collect();
    let word = |i: usize| u16::from_le_bytes([bytes[i], bytes[i + 1]]);
    let name = name(op, bits);
    let mut target = None;
    let abs = |a: u16| label(a as u32).unwrap_or(format!("${a:04X}"));
    let zero = |v: u8| label(v as u32).unwrap_or(format!("${v:02X}"));
    let mut branch = |i: usize| {
        let to = pc.wrapping_add(n + 1).wrapping_add(bytes[i] as i8 as u16);
        target = Some(to as u32);
        abs(to)
    };
    // (One that could have been shorter has to say that it isn't.)
    let long = matches!(mode, Mode::Absolute | Mode::AbsoluteX | Mode::AbsoluteY) && bytes[2] == 0 && !matches!(op, 0x20 | 0x4C) && !(mode == Mode::AbsoluteY && !matches!(op, 0xBE));
    let args = match mode {
        _ if name.is_empty() => bytes.iter().map(|b| format!("${b:02X}")).collect::<Vec<_>>().join(","),
        Mode::Implied | Mode::Accumulator => String::new(),
        Mode::Immediate => format!("#${:02X}", bytes[1]),
        Mode::Zero => zero(bytes[1]),
        Mode::ZeroX => format!("{},x", zero(bytes[1])),
        Mode::ZeroY => format!("{},y", zero(bytes[1])),
        Mode::Indirect => format!("({})", zero(bytes[1])),
        Mode::IndirectX => format!("({},x)", zero(bytes[1])),
        Mode::IndirectY => format!("({}),y", zero(bytes[1])),
        Mode::Absolute => {
            if matches!(op, 0x20 | 0x4C) {
                target = Some(word(1) as u32);
            }
            abs(word(1))
        }
        Mode::AbsoluteX => format!("{},x", abs(word(1))),
        Mode::AbsoluteY => format!("{},y", abs(word(1))),
        Mode::Jump => format!("({})", abs(word(1))),
        Mode::JumpX => format!("({},x)", abs(word(1))),
        Mode::Relative => branch(1),
        Mode::BitRelative => format!("{},{}", zero(bytes[1]), branch(2)),
    };
    let text = if name.is_empty() { format!(".byte {args}") } else if args.is_empty() { name.into() } else if long { format!("{name}+2 {args}") } else { format!("{name:<5} {args}") };
    Instruction { bytes, text, target, is_call: op == 0x20 }
}

/// Where the instruction that's about to run gets what it works on; or none, for ones that don't.
pub fn address(c: &Cpu, read: &dyn Fn(u32) -> u8) -> Option<u32> {
    let b = |i: u16| read(c.pc.wrapping_add(i) as u32);
    let word = |i: u16| u16::from_le_bytes([b(i), b(i + 1)]);
    let pointer = |v: u8| u16::from_le_bytes([read(v as u32), read(v.wrapping_add(1) as u32)]);
    let op = b(0);
    if name(op, c.bits).is_empty() {
        return None;
    }
    Some(match mode(op, c.bits) {
        Mode::Zero | Mode::BitRelative => b(1) as u16,
        Mode::ZeroX => b(1).wrapping_add(c.x) as u16,
        Mode::ZeroY => b(1).wrapping_add(c.y) as u16,
        Mode::Indirect => pointer(b(1)),
        Mode::IndirectX => pointer(b(1).wrapping_add(c.x)),
        Mode::IndirectY => pointer(b(1)).wrapping_add(c.y as u16),
        Mode::Absolute if !matches!(op, 0x20 | 0x4C) => word(1),
        Mode::AbsoluteX => word(1).wrapping_add(c.x as u16),
        Mode::AbsoluteY => word(1).wrapping_add(c.y as u16),
        _ => return None,
    } as u32)
}
