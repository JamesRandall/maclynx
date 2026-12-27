//! What happens before a program does, when the boot ROM's ours: it's in
//! `resources/boot`, and assembled the first time it's wanted. The part of
//! it that finds what there is to run is here.

use crate::asm;
use crate::board::Board;
use crate::cart::{Boot, Start, LOADER};
use crate::cpu::Cpu;
use crate::expr::Nothing;
use std::sync::OnceLock;

/// Where our ROM asks for the program: there's nothing there on a Lynx.
pub const ASK: u16 = 0xFDFE;
/// Where what's said on the screen, when there's nothing that can be run, goes.
const NOTICE: u16 = 0x400;

pub fn rom() -> &'static [u8] {
    static R: OnceLock<Vec<u8>> = OnceLock::new();
    R.get_or_init(|| {
        let p = asm::assemble(include_str!("../../resources/boot/Boot.asm"), 0xFE00, &Nothing).unwrap_or_else(|e| panic!("Boot.asm: {e}"));
        let (at, b) = p.image();
        assert_eq!((at, b.len()), (0xFE00, Boot::SIZE));
        b
    })
}
fn notice() -> &'static [u8] {
    static R: OnceLock<Vec<u8>> = OnceLock::new();
    R.get_or_init(|| asm::assemble(concat!(include_str!("../../resources/boot/Notice.asm"), include_str!("../../resources/programs/lib/font.inc")), NOTICE, &Nothing).unwrap_or_else(|e| panic!("Notice.asm: {e}")).image().1)
}

/// Puts what there is to run in memory, and starts it.
pub fn start(cpu: &mut Cpu, b: &mut Board) {
    b.ram.fill(0);
    b.map(0);
    (cpu.a, cpu.x, cpu.y) = (0, 0, 0);
    let cart = b.cart.clone();
    let mut put = |at: u16, bytes: &[u8]| {
        for (i, v) in bytes.iter().enumerate() {
            b.ram[at.wrapping_add(i as u16) as usize] = *v;
        }
    };
    let rest = cart.rom.get(LOADER..).unwrap_or(&[]);
    cpu.pc = match cart.start {
        Start::Program { at, from } => {
            put(at, &cart.rom);
            from
        }
        Start::Pages { per_block } => {
            // The first byte's how many pages; it goes just below the program, which starts part of the way through one.
            let pages = rest.first().copied().unwrap_or(0);
            let n = (if pages == 0 { 256 } else { pages as usize }) * 256 - LOADER;
            put(0x1FF, &rest[..n.min(rest.len())]);
            b.ram[0x1FF] = 0;
            let blocks = (pages.wrapping_sub(1)) / per_block;
            b.ram[0] = blocks;
            b.select(blocks, (pages.wrapping_sub(1) % per_block + 1) as u16 * 256);
            // (It ran from the stack, and left itself there.)
            cpu.s = 0xD2;
            0x200
        }
        Start::Second { to, bytes, pins, direction } => {
            put(to, &rest[..(bytes as usize).min(rest.len())]);
            if direction & 0x10 != 0 {
                b.ram[0x1A] = pins;
            }
            cpu.x = bytes;
            b.select(0, (LOADER + bytes as usize) as u16);
            for (a, v) in [(0xFD8C, 4), (0xFD8A, direction), (0xFD8B, pins)] {
                b.put(a, v);
            }
            to
        }
        Start::Encrypted | Start::Empty => {
            put(NOTICE, notice());
            cpu.a = (cart.start == Start::Empty) as u8;
            NOTICE
        }
    };
}
