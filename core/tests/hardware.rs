//! The chips on their own, against worked examples and against times that people have measured on real ones.

use lynx_core::suzy::Suzy;
use lynx_core::{asm, expr::Nothing, Console, Setup, Stop};
use std::sync::Arc;

const SCREEN: usize = 0x9000;
const HITS: usize = 0xD000;

struct Bench {
    suzy: Suzy,
    ram: Vec<u8>,
}
impl Bench {
    fn new() -> Bench {
        let mut b = Bench { suzy: Suzy::new(), ram: vec![0; 0x1_0000] };
        for (a, v) in [(0xFC92, 4), (0xFC83, 0xF3), (0xFC04, 0), (0xFC06, 0), (0xFC08, 0), (0xFC09, 0x90), (0xFC0A, 0), (0xFC0B, 0xD0), (0xFC24, 0x17), (0xFC28, 0x7F), (0xFC2A, 0x7F), (0xFC90, 1)] {
            b.suzy.write(a, v, 0);
        }
        b
    }
    fn put(&mut self, at: usize, v: &[u8]) {
        self.ram[at..at + v.len()].copy_from_slice(v);
    }
    /// Draws the list at $4000, and says how long it took.
    fn draw(&mut self) -> u64 {
        for (a, v) in [(0xFC10, 0), (0xFC11, 0x40), (0xFC91, 1)] {
            self.suzy.write(a, v, 0);
        }
        let mut t = 0;
        while self.suzy.busy {
            t += self.suzy.work(&mut self.ram);
        }
        t
    }
    fn dot(&self, base: usize, x: usize, y: usize) -> u8 {
        self.ram[base + y * 80 + x / 2] >> (if x & 1 == 0 { 4 } else { 0 }) & 15
    }
    /// The dots of a row that aren't black.
    fn row(&self, y: usize) -> Vec<usize> {
        (0..160).filter(|x| self.dot(SCREEN, *x, y) != 0).collect()
    }
}
/// A sprite's block, with everything in it.
#[allow(clippy::too_many_arguments)]
fn block(control: [u8; 3], next: u16, data: u16, x: i16, y: i16, sizes: &[u16], pens: [u8; 8]) -> Vec<u8> {
    let mut v = control.to_vec();
    for w in [next, data, x as u16, y as u16].iter().chain(sizes) {
        v.extend(w.to_le_bytes());
    }
    v.extend(pens);
    v
}
const PENS: [u8; 8] = [0x01, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD, 0xEF];

#[test]
fn sums() {
    let run = |modes: u8, before: &[(u16, u8)], w: &[(u16, u8)]| {
        let mut s = Suzy::new();
        for (a, v) in before.iter().chain(&[(0xFC92, modes)]).chain(w) {
            s.write(*a, *v, 100);
        }
        let long = |a: u16| (0..4).fold(0u32, |v, i| v | (s.peek(a + i, 100) as u32) << (8 * i));
        // ABCD is two pairs, the other way round from the rest.
        ((long(0xFC54) as u16 as u32) << 16 | long(0xFC52) as u16 as u32, long(0xFC60), long(0xFC6C), s.peek(0xFC92, 10_000), s.sums_until - 100)
    };
    let r = run(0, &[], &[(0xFC52, 0xFF), (0xFC54, 2), (0xFC55, 0)]);
    assert_eq!((r.1, r.3 & 0xE0, r.4), (510, 0, 44));
    // -3 x 5; then with only the low byte of the 3 written, which leaves its sign behind.
    let r = run(0x80, &[], &[(0xFC52, 0xFD), (0xFC53, 0xFF), (0xFC54, 5), (0xFC55, 0)]);
    assert_eq!((r.1, r.3 & 0xE0, r.4), (-15i32 as u32, 0x20, 54));
    let r = run(0x80, &[], &[(0xFC52, 0xFD), (0xFC53, 0xFF), (0xFC52, 5), (0xFC54, 3), (0xFC55, 0)]);
    assert_eq!(r.1, -15i32 as u32);
    // The lowest number there is comes out as if it were more than nothing.
    let r = run(0x80, &[], &[(0xFC52, 0), (0xFC53, 0x80), (0xFC54, 2), (0xFC55, 0)]);
    assert_eq!(r.1, 0x1_0000);
    let sum = [(0xFC6C, 0xF0), (0xFC6D, 0xFF), (0xFC6E, 0xFF), (0xFC6F, 0xFF)];
    let r = run(0x40, &sum, &[(0xFC52, 0x10), (0xFC54, 0x10), (0xFC55, 0)]);
    assert_eq!((r.1, r.2, r.3), (0x100, 0xF0, 0x64));
    let r = run(0x40, &sum, &[(0xFC52, 0x10), (0xFC54, 0x10), (0xFC55, 0), (0xFC6C, 0)]);
    assert_eq!((r.2, r.3), (0, 0x24));
    let over = |by: u16, n: u32| {
        let ([p, q], [h, g, f, e]) = (by.to_le_bytes(), n.to_le_bytes());
        run(0, &[], &[(0xFC56, p), (0xFC57, q), (0xFC60, h), (0xFC61, g), (0xFC62, f), (0xFC63, e)])
    };
    let r = over(10, 0x1_0000);
    assert_eq!((r.0, r.2, r.3 & 0xE0, r.4), (6553, 6, 0x20, 344));
    let r = over(0, 1234);
    assert_eq!((r.0, r.3 & 0xE0, r.4), (u32::MAX, 0x60, 400));
    assert_eq!((over(1, u32::MAX).0, over(1, u32::MAX).3 & 0xE0, over(0x8000, 1).4, over(8, 0xC00).0), (u32::MAX, 0, 176, 0x180));
}

#[test]
fn a_ball_and_a_wall() {
    let mut b = Bench::new();
    b.ram[SCREEN..SCREEN + 8160].fill(0xA5);
    b.put(0x4000, &block([0xC0, 0x90, 0], 0x4020, 0x4200, 0, 0, &[0xA000, 0x6600], PENS));
    b.put(0x4020, &block([0xC0, 0x90, 9], 0x4040, 0x4210, 26, 0, &[0x100, 0x6600], PENS));
    b.put(0x4040, &block([0x04, 0x90, 3], 0, 0x4220, 20, 10, &[0x100, 0x100], [3, 0, 0, 0, 0, 0, 0, 0]));
    b.put(0x4200, &[2, 0, 0]);
    b.put(0x4210, &[2, 0xC0, 0]);
    b.put(0x4220, &[2, 0x38, 2, 0x7C, 2, 0xFE, 2, 0xFE, 2, 0xFE, 2, 0x7C, 2, 0x38, 0]);
    b.draw();
    assert_eq!((b.ram[SCREEN + 0x41D], b.ram[HITS + 0x41D], b.ram[0x4057]), (0x30, 0x30, 9));
    assert_eq!((b.row(0), b.row(10), b.row(13), b.row(101)), (vec![26], vec![22, 23, 24, 26], (20..27).collect(), vec![26]));
    // One to the left, it doesn't touch.
    b.ram[0x4047] = 19;
    b.draw();
    assert_eq!((b.ram[0x4057], b.dot(SCREEN, 26, 13), b.dot(HITS, 26, 13)), (0, 12, 9));
}

#[test]
fn what_pens_do() {
    let row = |kind: u8| {
        let mut b = Bench::new();
        b.put(SCREEN, &[0xA5, 0xA5]);
        b.put(HITS, &[0x5A, 0x5A]);
        b.put(0x4000, &block([0xC0 | kind, 0x90, 3], 0, 0x4200, 0, 0, &[0x100, 0x100], PENS));
        b.put(0x4200, &[4, 0x0E, 0xF1, 0, 0]);
        b.draw();
        ([b.ram[SCREEN], b.ram[SCREEN + 1], b.ram[HITS], b.ram[HITS + 1]], b.ram[0x4017])
    };
    // Four dots, of pens 0, E, F and 1.
    assert_eq!(row(2), ([0xAE, 0xA1, 0x5A, 0x33], 0x0A));
    assert_eq!(row(0).0, [0x0E, 0xF1, 0x3A, 0x33]);
    assert_eq!(row(1), ([0x0E, 0xF1, 0x5A, 0x5A], 0));
    assert_eq!(row(3), ([0xAE, 0xA1, 0x53, 0x33], 0x0A));
    assert_eq!(row(4), ([0xAE, 0xF1, 0x53, 0x33], 0x0A));
    assert_eq!(row(5), ([0xAE, 0xF1, 0x5A, 0x5A], 0));
    assert_eq!(row(6), ([0xAB, 0x54, 0x5A, 0x33], 0x0A));
    assert_eq!(row(7), ([0xAE, 0xF1, 0x5A, 0x33], 0x0A));
}

#[test]
fn stretching_tilting_and_turning_over() {
    let mut b = Bench::new();
    b.put(0x4000, &block([0x04, 0xB0, 0], 0, 0x4200, 20, 30, &[0x100, 0x400, 0x40, 0x80], PENS));
    // Eight dots and one bit over.
    b.put(0x4200, &[3, 0xFF, 0, 0]);
    b.draw();
    let ends = |b: &Bench, y| b.row(y).first().copied().zip(b.row(y).last().copied());
    assert_eq!([30, 31, 32, 33].map(|y| ends(&b, y)), [Some((20, 27)), Some((20, 29)), Some((21, 32)), Some((21, 34))]);
    assert_eq!(ends(&b, 34), None);

    // Seven dots going left from beyond the edge: the last of the three that show is the only one on the screen.
    let mut b = Bench::new();
    b.put(0x4000, &block([0x24, 0x90, 0], 0, 0x4200, 163, 5, &[0xFF, 0x100], PENS));
    b.put(0x4200, &[2, 0xA8, 0]);
    b.draw();
    assert_eq!(b.row(5), [159]);

    // The four quarters of something, each a dot from the middle of it: each is drawn from there outwards.
    let mut b = Bench::new();
    b.put(0x4000, &block([0x04, 0x90, 0], 0, 0x4200, 50, 50, &[0x100, 0x100], PENS));
    b.put(0x4200, &[2, 0xE0, 1, 2, 0xC0, 1, 2, 0x80, 1, 2, 0xC0, 0]);
    b.draw();
    assert_eq!((b.row(50), b.row(49)), (vec![48, 49, 50, 51, 52], vec![49, 50, 51]));
}

/// A row of 64 dots in four runs, drawn 102 times.
fn repeated(kind: u8, data: &[u8], collisions: u8) -> f64 {
    let mut b = Bench::new();
    b.put(0x4000, &block([0xC0 | kind, 0x10, collisions], 0, 0x4200, 0, 0, &[0x100, 0x6600], PENS));
    b.put(0x4200, data);
    b.draw() as f64 / 16.0
}
/// Packs groups of bits.
fn pack(v: &[(u32, u32)]) -> Vec<u8> {
    let bits: String = v.iter().map(|(v, n)| format!("{v:0n$b}", n = *n as usize)).collect::<String>() + "00000";
    let mut out: Vec<u8> = bits.as_bytes().chunks(8).map(|c| (0..8).fold(0, |v, i| v << 1 | (c.get(i) == Some(&b'1')) as u8)).collect();
    out.insert(0, out.len() as u8 + 1);
    out.push(0);
    out
}

#[test]
fn how_long_sprites_take() {
    let runs = pack(&[(15, 5), (0, 4), (15, 5), (14, 4), (15, 5), (15, 4), (15, 5), (1, 4)]);
    // Microseconds, on a first Lynx with its display off.
    let measured = [1603.0, 1391.0, 1797.0, 1906.0, 1906.0, 1391.0, 2121.0, 1796.0];
    for (kind, real) in measured.into_iter().enumerate() {
        let t = repeated(kind as u8, &runs, 1);
        println!("type {kind}: {t:.0} µs, measured {real}");
        assert!((t / real - 1.0).abs() < 0.03, "type {kind}: {t} for {real}");
    }
    let opaque: Vec<_> = (0..4).flat_map(|_| [(15, 5), (5, 4)]).collect();
    let copies: Vec<_> = (0..4).flat_map(|_| [vec![(31, 5)], vec![(5, 4); 16]].concat()).collect();
    for (data, real) in [(pack(&opaque), 1390.0), (pack(&copies), 1510.0)] {
        let t = repeated(1, &data, 0x20);
        println!("{t:.0} µs, measured {real}");
        assert!((t / real - 1.0).abs() < 0.03, "{t} for {real}");
    }
}

/// Runs a program until it's stopped at `done`, and gives back what's in the first bytes of memory after $80.
fn run(source: &str, setup: Setup) -> Console {
    let p = asm::assemble(source, 0x400, &Nothing).unwrap_or_else(|e| panic!("{e}"));
    let done = p.labels.iter().find(|l| l.0 == "done").unwrap().1;
    let mut c = Console::new(Arc::new(p.cart()), setup);
    let mut frames = 0;
    while c.pc() != done {
        if c.run(c.board.now + 1) == Stop::Frame {
            frames += 1;
            assert!(frames < 600, "it never finished");
        }
    }
    c
}

#[test]
fn how_long_instructions_take() {
    // How many 64 µs go by while each is done so many times: 42Bastian Schick measured these, with the screen at 75, 60 and 50 Hz.
    let tests = [
        ("nop", 16, [Some(152), Some(147), Some(144)]),
        (".byte $1b", 32, [Some(152), Some(148), Some(145)]),
        ("adc #1", 16, [Some(152), None, None]),
        ("pha", 8, [Some(131), None, Some(124)]),
        ("pla", 8, [Some(177), None, None]),
        ("adc $20", 8, [Some(130), None, None]),
        ("adc $2000", 8, [Some(169), Some(163), Some(160)]),
        ("lda $20,x", 8, [Some(169), Some(163), Some(160)]),
        ("inc $2000", 4, [Some(130), None, None]),
        ("inc $20", 4, [Some(111), None, None]),
        ("jmp *+3", 8, [Some(122), None, None]),
        (".byte $80,0", 8, [Some(122), None, None]),
        (".byte $dc,0,0", 8, [Some(169), None, None]),
        (".byte $5c,0,0", 4, [Some(177), None, None]),
    ];
    let mut worst: f64 = 0.0;
    for (op, times, real) in tests {
        for (rate, real) in real.iter().enumerate() {
            let Some(real) = real else { continue };
            // (The line's how long it lasts at each rate, and what the display wants told.)
            let (line, p) = [(0x7E, 0x20), (0x9E, 0x29), (0xBD, 0x31)][rate];
            let c = run(&format!("
                    lda #{line}
                    sta $fd00
                    lda #{p}
                    sta $fd93
                    ldx #$ff
                    stx $fd1c
                    lda #$1e
                    sta $fd1d
                    stx $fd1e
                    ldx #{times}
                    jmp go
                    .align 1024
            go:     .rept 1024
                    {op}
                    .endr
                    dex
                    beq over
                    jmp go
            over:   lda $fd1e
                    eor #$ff
                    sta $82
            done:   bra done"), Setup::default());
            let got = c.board.ram[0x82] as f64;
            println!("{op} at {} Hz: {got}, measured {real}", [75, 60, 50][rate]);
            worst = worst.max((got / *real as f64 - 1.0).abs());
        }
    }
    println!("{:.1}% out at most", worst * 100.0);
    assert!(worst < 0.03);
}

#[test]
fn shift_registers() {
    use lynx_core::mikey::Channel;
    let bits = |feedback: u8, n: usize| {
        let mut c = Channel { feedback, ..Default::default() };
        (0..n).map(|_| { c.clock(0); if c.shift & 1 != 0 { '1' } else { '0' } }).collect::<String>()
    };
    assert!(bits(4, 12).starts_with("111000"), "{}", bits(4, 12));
    assert!(bits(0xA9, 12).starts_with("101001011101"), "{}", bits(0xA9, 12));
}
