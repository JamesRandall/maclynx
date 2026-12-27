//! The 65SC02 inside Mikey: every cycle it takes is one call to the bus, in
//! the order the chip makes them. How long each lasts is the bus's business.

use crate::sync_fields;

pub const C: u8 = 1;
pub const Z: u8 = 2;
pub const I: u8 = 4;
pub const D: u8 = 8;
pub const B: u8 = 0x10;
/// Isn't there, and always reads as set.
pub const U: u8 = 0x20;
pub const V: u8 = 0x40;
pub const N: u8 = 0x80;

const STACK: u16 = 0x100;

/// What it's plugged into.
pub trait Bus {
    fn read(&mut self, a: u16) -> u8;
    fn write(&mut self, a: u16, v: u8);
    /// A cycle that doesn't need anything.
    fn idle(&mut self);
    /// The next byte of an instruction, which can be quicker than any other.
    fn fetch(&mut self, a: u16) -> u8 {
        self.read(a)
    }
    /// It's gone somewhere else, so the next byte can't be one of those.
    fn jump(&mut self) {}
    /// Whether anything's asking for an interrupt.
    fn interrupt(&self) -> bool;
}

#[derive(Clone, Default)]
pub struct Cpu {
    pub a: u8,
    pub x: u8,
    pub y: u8,
    pub s: u8,
    pub p: u8,
    pub pc: u16,
    /// The second Lynx's has instructions for single bits, which the first's hasn't.
    pub bits: bool,
    /// An interrupt will be taken before the next instruction.
    pub take: bool,

    // For the debugger.
    pub instructions: u64,
    pub interrupts: u64,
    /// The last way into a handler was an interrupt, rather than a BRK.
    pub last: bool,
}
sync_fields!(Cpu { a, x, y, s, p, pc, bits, take, instructions, interrupts, last });

impl Cpu {
    /// As it is when it's switched on, on its way to where the ROM says.
    pub fn reset(&mut self, bus: &mut impl Bus) {
        self.p = I | U;
        self.s = 0xFF;
        self.take = false;
        self.pc = self.word(bus, 0xFFFC);
        bus.jump();
    }

    fn word(&mut self, bus: &mut impl Bus, a: u16) -> u16 {
        let l = bus.read(a);
        l as u16 | (bus.read(a.wrapping_add(1)) as u16) << 8
    }
    #[inline(always)]
    fn next(&mut self, bus: &mut impl Bus) -> u8 {
        let v = bus.fetch(self.pc);
        self.pc = self.pc.wrapping_add(1);
        v
    }
    #[inline(always)]
    fn next_word(&mut self, bus: &mut impl Bus) -> u16 {
        let l = self.next(bus);
        l as u16 | (self.next(bus) as u16) << 8
    }
    fn push(&mut self, bus: &mut impl Bus, v: u8) {
        bus.write(STACK | self.s as u16, v);
        self.s = self.s.wrapping_sub(1);
    }
    fn pop(&mut self, bus: &mut impl Bus) -> u8 {
        self.s = self.s.wrapping_add(1);
        bus.read(STACK | self.s as u16)
    }

    #[inline(always)]
    fn flag(&mut self, f: u8, on: bool) {
        self.p = if on { self.p | f } else { self.p & !f };
    }
    #[inline(always)]
    fn nz(&mut self, v: u8) -> u8 {
        self.p = self.p & !(N | Z) | v & N | ((v == 0) as u8) << 1;
        v
    }

    fn pointer(&mut self, bus: &mut impl Bus, at: u8) -> u16 {
        let l = bus.read(at as u16);
        l as u16 | (bus.read(at.wrapping_add(1) as u16) as u16) << 8
    }
    #[inline(always)]
    fn zero(&mut self, bus: &mut impl Bus, by: u8) -> u16 {
        let a = self.next(bus).wrapping_add(by);
        bus.idle();
        a as u16
    }

    /// Where most instructions work, by the low five bits of what they are.
    #[inline(always)]
    fn place(&mut self, bus: &mut impl Bus, op: u8) -> u16 {
        match op & 0x1F {
            0x01 => {
                let z = self.zero(bus, self.x) as u8;
                self.pointer(bus, z)
            }
            0x11 => {
                let z = self.next(bus);
                self.pointer(bus, z).wrapping_add(self.y as u16)
            }
            0x12 => {
                let z = self.next(bus);
                self.pointer(bus, z)
            }
            0x04..=0x07 => self.next(bus) as u16,
            0x14..=0x16 => self.zero(bus, self.x),
            0x0C..=0x0E => self.next_word(bus),
            0x19 => self.next_word(bus).wrapping_add(self.y as u16),
            _ => self.next_word(bus).wrapping_add(self.x as u16),
        }
    }
    #[inline(always)]
    fn value(&mut self, bus: &mut impl Bus, op: u8) -> u8 {
        if op & 0x1F == 9 {
            return self.next(bus);
        }
        let a = self.place(bus, op);
        bus.read(a)
    }

    fn add(&mut self, v: u8) {
        let (m, w, c) = (self.a as u16, v as u16, (self.p & C) as u16);
        let r = if self.p & D != 0 {
            let mut l = (m & 15) + (w & 15) + c;
            if l > 9 {
                l = (l + 6 & 15) + 16;
            }
            let r = (m & 0xF0) + (w & 0xF0) + l;
            self.flag(V, !(m ^ w) & (m ^ r) & 0x80 != 0);
            if r >= 0xA0 { r + 0x60 } else { r }
        } else {
            let r = m + w + c;
            self.flag(V, !(m ^ w) & (m ^ r) & 0x80 != 0);
            r
        };
        self.flag(C, r > 0xFF);
        self.a = self.nz(r as u8);
    }
    fn take_away(&mut self, v: u8) {
        let (m, w, borrow) = (self.a as i16, v as i16, 1 - (self.p & C) as i16);
        let plain = m - w - borrow;
        let mut r = plain;
        if self.p & D != 0 {
            if plain < 0 {
                r -= 0x60;
            }
            if (m & 15) - (w & 15) - borrow < 0 {
                r -= 6;
            }
        }
        self.flag(V, (m ^ w) & (m ^ plain) & 0x80 != 0);
        self.flag(C, plain >= 0);
        self.a = self.nz(r as u8);
    }
    #[inline(always)]
    fn compare(&mut self, r: u8, v: u8) {
        self.flag(C, r >= v);
        self.nz(r.wrapping_sub(v));
    }
    /// ASL, ROL, LSR and ROR, by the top three bits of what they are.
    fn shift(&mut self, op: u8, v: u8) -> u8 {
        let c = self.p & C;
        let (r, out) = match op >> 5 {
            0 => (v << 1, v >> 7),
            1 => (v << 1 | c, v >> 7),
            2 => (v >> 1, v & 1),
            _ => (v >> 1 | c << 7, v & 1),
        };
        self.p = self.p & !C | out;
        self.nz(r)
    }
    /// Changes a byte of memory.
    #[inline(always)]
    fn change(&mut self, bus: &mut impl Bus, a: u16, f: impl FnOnce(&mut Self, u8) -> u8) {
        let v = bus.read(a);
        bus.idle();
        let v = f(self, v);
        bus.write(a, v);
    }
    /// The rest of a branch that's going somewhere.
    #[inline(always)]
    fn go(&mut self, bus: &mut impl Bus, by: u8) {
        let to = self.pc.wrapping_add(by as i8 as u16);
        bus.idle();
        if to >> 8 != self.pc >> 8 {
            bus.idle();
        }
        bus.jump();
        self.pc = to;
    }
    #[inline(always)]
    fn branch(&mut self, bus: &mut impl Bus, on: bool) {
        let by = self.next(bus);
        if on {
            self.go(bus, by);
        }
    }

    fn vector(&mut self, bus: &mut impl Bus, p: u8) {
        for v in [(self.pc >> 8) as u8, self.pc as u8, p] {
            self.push(bus, v);
        }
        self.p = self.p & !D | I;
        self.pc = self.word(bus, 0xFFFE);
        self.interrupts += 1;
    }

    /// Sees whether there's an interrupt to take next. (Also needed when it's been asleep.)
    #[inline(always)]
    pub fn notice(&mut self, bus: &impl Bus) {
        self.take = bus.interrupt() && self.p & I == 0;
    }

    /// One instruction; or an interrupt, if there's one waiting.
    #[inline(always)]
    pub fn step(&mut self, bus: &mut impl Bus) {
        if self.take {
            self.take = false;
            bus.idle();
            bus.idle();
            self.last = true;
            return self.vector(bus, self.p & !B | U);
        }
        self.instructions += 1;
        let p = self.run(bus);
        self.take = bus.interrupt() && p & I == 0;
    }

    /// Gives the flags as they were when it was last able to notice an interrupt.
    #[inline(always)]
    fn run(&mut self, bus: &mut impl Bus) -> u8 {
        let op = self.next(bus);
        match op {
            // Loading and storing
            0xA9 | 0xA5 | 0xB5 | 0xA1 | 0xB1 | 0xB2 | 0xAD | 0xBD | 0xB9 => {
                let v = self.value(bus, op);
                self.a = self.nz(v);
            }
            0xA0 | 0xA2 | 0xC0 | 0xE0 => {
                let v = self.next(bus);
                match op {
                    0xA0 => self.y = self.nz(v),
                    0xA2 => self.x = self.nz(v),
                    0xC0 => self.compare(self.y, v),
                    _ => self.compare(self.x, v),
                }
            }
            0xA4 | 0xB4 | 0xAC | 0xBC => {
                let v = self.value(bus, op);
                self.y = self.nz(v);
            }
            0xA6 | 0xAE => {
                let v = self.value(bus, op);
                self.x = self.nz(v);
            }
            0xB6 | 0xBE => {
                let a = if op == 0xB6 { self.zero(bus, self.y) } else { self.next_word(bus).wrapping_add(self.y as u16) };
                let v = bus.read(a);
                self.x = self.nz(v);
            }
            0x85 | 0x95 | 0x81 | 0x91 | 0x92 | 0x8D | 0x9D | 0x99 => {
                let a = self.place(bus, op);
                if matches!(op, 0x91 | 0x9D | 0x99) {
                    bus.idle();
                }
                bus.write(a, self.a);
            }
            0x84 | 0x94 | 0x8C => {
                let a = self.place(bus, op);
                bus.write(a, self.y);
            }
            0x86 | 0x8E => {
                let a = self.place(bus, op);
                bus.write(a, self.x);
            }
            0x96 => {
                let a = self.zero(bus, self.y);
                bus.write(a, self.x);
            }
            0x64 | 0x74 | 0x9C | 0x9E => {
                let a = if op == 0x9C { self.next_word(bus) } else { self.place(bus, op) };
                if op == 0x9E {
                    bus.idle();
                }
                bus.write(a, 0);
            }

            // Sums
            _ if op & 3 == 1 && op < 0x80 || op & 0x9F == 0x12 => {
                let v = self.value(bus, op);
                match op >> 5 {
                    0 => self.a = self.nz(self.a | v),
                    1 => self.a = self.nz(self.a & v),
                    2 => self.a = self.nz(self.a ^ v),
                    _ => {
                        if self.p & D != 0 {
                            bus.idle();
                        }
                        self.add(v);
                    }
                }
            }
            0xE9 | 0xE5 | 0xF5 | 0xE1 | 0xF1 | 0xF2 | 0xED | 0xFD | 0xF9 => {
                let v = self.value(bus, op);
                if self.p & D != 0 {
                    bus.idle();
                }
                self.take_away(v);
            }
            0xC9 | 0xC5 | 0xD5 | 0xC1 | 0xD1 | 0xD2 | 0xCD | 0xDD | 0xD9 => {
                let v = self.value(bus, op);
                self.compare(self.a, v);
            }
            0xC4 | 0xCC => {
                let v = self.value(bus, op);
                self.compare(self.y, v);
            }
            0xE4 | 0xEC => {
                let v = self.value(bus, op);
                self.compare(self.x, v);
            }
            0x89 | 0x24 | 0x34 | 0x2C | 0x3C => {
                let v = self.value(bus, op);
                // (There's no bit 7 or 6 of memory to know about when it's part of the instruction.)
                if op != 0x89 {
                    self.p = self.p & !(N | V) | v & (N | V);
                }
                self.flag(Z, v & self.a == 0);
            }
            0x04 | 0x0C | 0x14 | 0x1C => {
                let a = if op & 8 == 0 { self.next(bus) as u16 } else { self.next_word(bus) };
                self.change(bus, a, |c, v| {
                    c.flag(Z, v & c.a == 0);
                    if op & 0x10 == 0 { v | c.a } else { v & !c.a }
                });
            }
            0x06 | 0x16 | 0x0E | 0x1E | 0x26 | 0x36 | 0x2E | 0x3E | 0x46 | 0x56 | 0x4E | 0x5E | 0x66 | 0x76 | 0x6E | 0x7E => {
                let a = self.place(bus, op);
                self.change(bus, a, |c, v| c.shift(op, v));
            }
            0xC6 | 0xD6 | 0xCE | 0xDE | 0xE6 | 0xF6 | 0xEE | 0xFE => {
                let a = self.place(bus, op);
                if op & 0x1F == 0x1E {
                    bus.idle();
                }
                self.change(bus, a, |c, v| c.nz(if op & 0x20 == 0 { v.wrapping_sub(1) } else { v.wrapping_add(1) }));
            }

            // Going elsewhere
            0x10 => self.branch(bus, self.p & N == 0),
            0x30 => self.branch(bus, self.p & N != 0),
            0x50 => self.branch(bus, self.p & V == 0),
            0x70 => self.branch(bus, self.p & V != 0),
            0x90 => self.branch(bus, self.p & C == 0),
            0xB0 => self.branch(bus, self.p & C != 0),
            0xD0 => self.branch(bus, self.p & Z == 0),
            0xF0 => self.branch(bus, self.p & Z != 0),
            0x80 => self.branch(bus, true),
            0x4C => {
                self.pc = self.next_word(bus);
                bus.jump();
            }
            0x6C | 0x7C => {
                let a = self.next_word(bus).wrapping_add(if op == 0x7C { self.x as u16 } else { 0 });
                // (Going into another page takes it a moment more to get right; it waits just as long if it doesn't.)
                let across = a & 0xFF == 0xFF;
                if op == 0x7C {
                    bus.idle();
                }
                let l = bus.read(a);
                if op == 0x6C && across {
                    bus.idle();
                }
                self.pc = l as u16 | (bus.read(a.wrapping_add(1)) as u16) << 8;
                if op == 0x6C && !across {
                    bus.idle();
                }
            }
            0x20 => {
                let l = self.next(bus);
                bus.idle();
                self.push(bus, (self.pc >> 8) as u8);
                self.push(bus, self.pc as u8);
                let h = self.next(bus);
                bus.jump();
                self.pc = l as u16 | (h as u16) << 8;
            }
            0x60 => {
                bus.idle();
                bus.jump();
                bus.idle();
                let l = self.pop(bus);
                let h = self.pop(bus);
                bus.idle();
                self.pc = (l as u16 | (h as u16) << 8).wrapping_add(1);
            }
            0x40 => {
                bus.idle();
                bus.jump();
                bus.idle();
                self.p = self.pop(bus) & !B | U;
                let l = self.pop(bus);
                self.pc = l as u16 | (self.pop(bus) as u16) << 8;
            }
            0x00 => {
                bus.idle();
                self.pc = self.pc.wrapping_add(1);
                self.last = false;
                self.vector(bus, self.p | B | U);
            }

            // The stack
            0x48 | 0x5A | 0xDA | 0x08 => {
                bus.idle();
                self.push(bus, match op { 0x48 => self.a, 0x5A => self.y, 0xDA => self.x, _ => self.p | B | U });
            }
            0x68 | 0x7A | 0xFA | 0x28 => {
                bus.idle();
                bus.jump();
                bus.idle();
                let was = self.p;
                let v = self.pop(bus);
                match op {
                    0x68 => self.a = self.nz(v),
                    0x7A => self.y = self.nz(v),
                    0xFA => self.x = self.nz(v),
                    _ => {
                        self.p = v & !B | U;
                        return was;
                    }
                }
            }

            // RMB and SMB, and BBR and BBS
            _ if self.bits && op & 15 == 7 => {
                let a = self.next(bus) as u16;
                let bit = 1 << (op >> 4 & 7);
                self.change(bus, a, |_, v| if op & 0x80 != 0 { v | bit } else { v & !bit });
            }
            _ if self.bits && op & 15 == 15 => {
                let z = self.next(bus);
                let v = bus.read(z as u16);
                bus.idle();
                let by = self.next(bus);
                if v >> (op >> 4 & 7) & 1 == op >> 7 {
                    self.go(bus, by);
                }
            }

            // Everything that isn't an instruction does nothing, for a while. (Nothing notices an interrupt after the shortest.)
            _ if op & 3 == 3 => return I,
            0x02 | 0x22 | 0x42 | 0x62 | 0x82 | 0xC2 | 0xE2 | 0x44 | 0x54 | 0xD4 | 0xF4 | 0x5C | 0xDC | 0xFC => {
                let more = 1 + (op & 8 != 0) as u16;
                self.pc = self.pc.wrapping_add(more);
                for _ in 0..more {
                    bus.idle();
                }
                for _ in 1 + more..match op { 0x44 => 3, 0x5C => 8, _ if op & 15 == 2 => 2, _ => 4 } {
                    bus.jump();
                    bus.idle();
                }
            }

            // Everything that's one byte long
            _ => {
                bus.idle();
                let was = self.p;
                match op {
                    0x0A | 0x2A | 0x4A | 0x6A => self.a = self.shift(op, self.a),
                    0x1A => self.a = self.nz(self.a.wrapping_add(1)),
                    0x3A => self.a = self.nz(self.a.wrapping_sub(1)),
                    0xE8 => self.x = self.nz(self.x.wrapping_add(1)),
                    0xCA => self.x = self.nz(self.x.wrapping_sub(1)),
                    0xC8 => self.y = self.nz(self.y.wrapping_add(1)),
                    0x88 => self.y = self.nz(self.y.wrapping_sub(1)),
                    0xAA => self.x = self.nz(self.a),
                    0xA8 => self.y = self.nz(self.a),
                    0xBA => self.x = self.nz(self.s),
                    0x8A => self.a = self.nz(self.x),
                    0x98 => self.a = self.nz(self.y),
                    0x9A => self.s = self.x,
                    0x18 => self.p &= !C,
                    0x38 => self.p |= C,
                    0xB8 => self.p &= !V,
                    0xD8 => self.p &= !D,
                    0xF8 => self.p |= D,
                    0x58 => self.p &= !I,
                    0x78 => self.p |= I,
                    _ => {}
                }
                return was;
            }
        }
        self.p
    }
}
