//! Suzy: draws sprites into memory while the processor sleeps, and does sums
//! while it doesn't. The two share their registers, so they share them here.

use crate::state::{State, Sync};
use crate::sync_fields;

// The registers, two bytes each, by where they are.
const TMPADR: usize = 0;
const TILTACUM: usize = 1;
pub const HOFF: usize = 2;
pub const VOFF: usize = 3;
pub const VIDBAS: usize = 4;
pub const COLLBAS: usize = 5;
const VIDADR: usize = 6;
const COLLADR: usize = 7;
pub const SCBNEXT: usize = 8;
const SPRDLINE: usize = 9;
const HPOSSTRT: usize = 10;
const VPOSSTRT: usize = 11;
const SPRHSIZ: usize = 12;
const SPRVSIZ: usize = 13;
const STRETCH: usize = 14;
const TILT: usize = 15;
const SPRDOFF: usize = 16;
const SPRVPOS: usize = 17;
pub const COLLOFF: usize = 18;
const VSIZACUM: usize = 19;
const HSIZOFF: usize = 20;
const VSIZOFF: usize = 21;
pub const SCBADR: usize = 22;
const PROCADR: usize = 23;

// What they are when it's sums: AB x CD = EFGH, which JKLM adds up; EFGH / NP = ABCD, with what's left in JKLM.
const CD: usize = SPRDLINE;
const AB: usize = HPOSSTRT;
const NP: usize = VPOSSTRT;
const GH: usize = SPRDOFF;
const EF: usize = SPRVPOS;
const LM: usize = SCBADR;
const JK: usize = PROCADR;

pub const TYPES: [&str; 8] = ["Background", "Background, no collisions", "Boundary with shadow", "Boundary", "Normal", "No collisions", "Exclusive or", "Shadow"];

/// The last column and row there are.
const RIGHT: i32 = 159;
const BOTTOM: i32 = 101;

/// A sprite that's been drawn: where its block was, and what was in it then.
#[derive(Clone)]
pub struct Drawn {
    pub block: u16,
    pub control: [u8; 3],
    pub data: u16,
    pub at: (i16, i16),
    pub size: (u16, u16),
    pub stretch: u16,
    pub tilt: u16,
    pub pens: [u8; 16],
}
const MOST: usize = 2000;

/// What it's to do next about the list of sprites it's been given.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum Stage {
    #[default]
    Idle,
    /// Read the next sprite's block.
    Block,
    /// See what's next in its picture.
    Record,
    /// Draw a row, which there are this many more of from the same data.
    Rows(u8),
    /// Say what it hit.
    Finish,
}

/// What a pen does to the picture, and to the collision numbers.
#[derive(Clone, Copy, PartialEq)]
enum Hit {
    None,
    Keep,
    Write,
    Detect,
}

#[derive(Clone, Default)]
pub struct Suzy {
    pub words: [u16; 24],
    /// SPRCTL0, SPRCTL1 and SPRCOLL, as the last sprite had them.
    pub control: [u8; 3],
    pub pens: [u8; 16],
    /// What was last written to SPRSYS, and the bits of it that are read.
    pub modes: u8,
    warning: bool,
    carry: bool,
    pub unsafe_access: bool,
    stop: bool,
    signs: [bool; 2],
    /// When the sum it's doing will be done.
    pub sums_until: u64,

    /// It can have the memory.
    pub allowed: bool,
    pub busy: bool,
    everon: bool,
    stage: Stage,
    /// Which way it's going: as it was asked to, before anything's turned over, then the first way it went and the way it is now.
    corner: u8,
    first: (i8, i8),
    way: (i8, i8),
    seen: bool,
    most: u8,
    /// How long what it's done should have taken that it hasn't yet.
    pub owed: u64,

    /// Sprites and rows drawn since it was switched on.
    pub sprites: u64,
    /// Those drawn since the last picture, and those before that. (These aren't kept in states.)
    drawn: Vec<Drawn>,
    last: Vec<Drawn>,
    picture: u64,
}
sync_fields!(Suzy { words, control, pens, modes, warning, carry, unsafe_access, stop, signs, sums_until, allowed, busy, everon, stage, corner, first, way, seen, most, owed, sprites });

impl Sync for Stage {
    fn sync(&mut self, s: &mut State) {
        let mut v = match self { Stage::Idle => (0, 0), Stage::Block => (1, 0), Stage::Record => (2, 0), Stage::Rows(n) => (3, *n), Stage::Finish => (4, 0u8) };
        v.sync(s);
        *self = match v.0 { 0 => Stage::Idle, 1 => Stage::Block, 2 => Stage::Record, 3 if v.1 > 0 => Stage::Rows(v.1), 4 => Stage::Finish, _ => {
            s.fail();
            Stage::Idle
        } };
    }
}

/// The directions of the four corners from the point a sprite's drawn about, in the order it goes round them: right and down are more.
const CORNERS: [(i8, i8); 4] = [(1, 1), (1, -1), (-1, -1), (-1, 1)];
/// The corner it starts with, by the bottom two bits of SPRCTL1.
const STARTS: [u8; 4] = [0, 3, 1, 2];

fn word(ram: &[u8], a: u16) -> u16 {
    u16::from_le_bytes([ram[a as usize], ram[a.wrapping_add(1) as usize]])
}

impl Suzy {
    pub fn new() -> Suzy {
        let mut s = Suzy { pens: std::array::from_fn(|i| i as u8), ..Default::default() };
        (s.words[HSIZOFF], s.words[VSIZOFF]) = (0x7F, 0x7F);
        s
    }

    // MARK: Registers

    /// Which pair of bytes an address is in, if it's one of them: they're all there twice.
    fn pair(a: u16) -> Option<usize> {
        let a = a & 0xFF;
        ((a < 0x80) && a & 0x3F < 0x30).then_some((a as usize & 0x3F) >> 1)
    }
    pub fn peek(&self, a: u16, now: u64) -> u8 {
        if let Some(i) = Self::pair(a) {
            return self.words[i].to_le_bytes()[a as usize & 1];
        }
        match a & 0xFF {
            0x88 => 1,
            0x92 => {
                (self.sums_until > now) as u8 * 0x80 | self.warning as u8 * 0x40 | self.carry as u8 * 0x20 | self.modes & 0x18 | self.unsafe_access as u8 * 4 | self.stop as u8 * 2 | self.busy as u8
            }
            _ => 0xFF,
        }
    }
    /// Someone's at the registers it's working with.
    pub fn touch(&mut self, a: u16, now: u64) {
        if a & 0xFF < 0x84 && (self.busy || self.sums_until > now) {
            self.unsafe_access = true;
        }
    }
    pub fn write(&mut self, a: u16, v: u8, now: u64) {
        if let Some(i) = Self::pair(a) {
            self.words[i] = if a & 1 == 0 { v as u16 } else { self.words[i] & 0xFF | (v as u16) << 8 };
            match a & 0xFF {
                0x53 => self.signs[1] = self.sign(CD),
                0x55 => {
                    self.signs[0] = self.sign(AB);
                    self.multiply(now);
                }
                0x63 => self.divide(now),
                0x6C => self.warning = false,
                _ => {}
            }
            return;
        }
        match a & 0xFF {
            r @ 0x80..=0x82 => self.control[r as usize & 3] = v,
            0x90 => self.allowed = v & 1 != 0,
            0x91 => {
                self.stop = false;
                self.everon = v & 4 != 0;
                self.busy = v & 1 != 0;
                self.stage = if self.busy { Stage::Block } else { Stage::Idle };
                self.owed = 0;
            }
            0x92 => {
                self.modes = v;
                self.stop = v & 2 != 0;
                if v & 4 != 0 {
                    self.unsafe_access = false;
                }
            }
            _ => {}
        }
    }
    /// The two directions are the other way round, for holding it the other way up.
    pub fn left_handed(&self) -> bool {
        self.modes & 8 != 0
    }

    // MARK: Sums

    /// Takes the sign off a number, if there are signs. (It has the sign of nothing wrong, and of the lowest there is.)
    fn sign(&mut self, i: usize) -> bool {
        if self.modes & 0x80 == 0 {
            return false;
        }
        let v = &mut self.words[i];
        let minus = v.wrapping_sub(1) & 0x8000 != 0;
        if minus {
            *v = v.wrapping_neg();
        }
        minus
    }
    fn multiply(&mut self, now: u64) {
        let (signed, add) = (self.modes & 0x80 != 0, self.modes & 0x40 != 0);
        let mut r = self.words[AB] as u32 * self.words[CD] as u32;
        let turned = signed && self.signs[0] != self.signs[1];
        if turned {
            r = r.wrapping_neg();
        }
        self.carry = turned && r != 0;
        (self.words[EF], self.words[GH]) = ((r >> 16) as u16, r as u16);
        if add {
            let (sum, over) = ((self.words[JK] as u32) << 16 | self.words[LM] as u32).overflowing_add(r);
            (self.words[JK], self.words[LM]) = ((sum >> 16) as u16, sum as u16);
            (self.warning, self.carry) = (over, over);
        }
        self.sums_until = now + if signed || add { 54 } else { 44 };
        self.unsafe_access = true;
    }
    fn divide(&mut self, now: u64) {
        let (n, by) = ((self.words[EF] as u32) << 16 | self.words[GH] as u32, self.words[NP]);
        let (q, left) = if by == 0 { (u32::MAX, 0) } else { (n / by as u32, n % by as u32) };
        (self.words[AB], self.words[CD]) = ((q >> 16) as u16, q as u16);
        (self.words[JK], self.words[LM]) = (0, left as u16);
        self.warning = by == 0;
        self.carry = by == 0 || left != 0;
        self.sums_until = now + 176 + 14 * by.leading_zeros() as u64;
        self.unsafe_access = true;
    }

    // MARK: Sprites

    /// Those in the last picture that had any.
    pub fn list(&self) -> &[Drawn] {
        if self.busy || self.last.is_empty() || self.drawn.len() > self.last.len() { if self.drawn.is_empty() { &self.last } else { &self.drawn } } else { &self.last }
    }
    /// It's been started, with so many pictures shown before.
    pub fn starting(&mut self, picture: u64) {
        if self.picture != picture {
            self.picture = picture;
            self.last = std::mem::take(&mut self.drawn);
        }
    }

    /// Whether it would be drawing if it had the memory to itself.
    pub fn wants_memory(&self) -> bool {
        self.busy && self.allowed
    }
    fn collides(&self) -> bool {
        self.modes & 0x20 == 0 && self.control[2] & 0x20 == 0 && !matches!(self.control[0] & 7, 1 | 5)
    }
    fn next_word(&mut self, ram: &[u8]) -> u16 {
        let v = word(ram, self.words[TMPADR]);
        self.words[TMPADR] = self.words[TMPADR].wrapping_add(2);
        v
    }

    /// A sprite's picture, as it's stored: how far left and up of its middle that starts, how wide it is, and its dots, clear where there's nothing.
    pub fn unpack(ram: &[u8], d: &Drawn) -> (i32, i32, usize, Vec<Option<u8>>) {
        let depth = (d.control[0] >> 6) as usize + 1;
        let mut dots: Vec<(i32, i32, u8)> = vec![];
        let (mut at, mut corner, mut y) = (d.data, STARTS[d.control[1] as usize & 3] as usize, 0);
        let first = CORNERS[corner];
        // (What isn't really a sprite could go on for a long time.)
        for _ in 0..1024 {
            let n = ram[at as usize] as usize;
            if n < 2 {
                if n == 0 {
                    break;
                }
                corner = (corner + 1) & 3;
                y = if CORNERS[corner].1 == first.1 { 0 } else { 1 };
                at = at.wrapping_add(1);
                continue;
            }
            let way = CORNERS[corner];
            let mut x = if way.0 == first.0 { 0 } else { 1 };
            let end = 8 * n;
            let mut bit = 8;
            // (There's always one bit over.)
            let mut take = |n: usize| {
                if bit + n >= end {
                    return None;
                }
                let v = (bit..bit + n).fold(0, |v, b| v << 1 | ram[at.wrapping_add((b >> 3) as u16) as usize] >> (7 - (b & 7)) & 1);
                bit += n;
                Some(v)
            };
            let literal = d.control[1] & 0x80 != 0;
            'row: loop {
                let (run, many) = if literal { (None, 1) } else {
                    match take(5) {
                        None | Some(0) => break,
                        Some(h) if h & 16 == 0 => (Some(take(depth)), (h & 15) as usize + 1),
                        Some(h) => (None, (h & 15) as usize + 1),
                    }
                };
                for _ in 0..many {
                    let Some(v) = run.unwrap_or_else(|| take(depth)) else { break 'row };
                    dots.push((x * way.0 as i32, y * way.1 as i32, d.pens[v as usize]));
                    x += 1;
                }
            }
            y += 1;
            at = at.wrapping_add(n as u16);
        }
        let ends = |f: fn(&(i32, i32, u8)) -> i32| (dots.iter().map(f).min().unwrap_or(0), dots.iter().map(f).max().unwrap_or(0));
        let ((left, right), (top, bottom)) = (ends(|d| d.0), ends(|d| d.1));
        let w = (right - left + 1) as usize;
        let mut out = vec![None; w * (bottom - top + 1) as usize];
        // Which pens can be seen through depends on the sort of sprite.
        let kind = d.control[0] & 7;
        for (x, y, pen) in dots {
            out[(y - top) as usize * w + (x - left) as usize] = (kind < 2 || pen != 0 && !(matches!(kind, 2 | 3) && pen == 15)).then_some(pen);
        }
        (left, top, w, out)
    }

    /// Does the next thing there is to, and says how long that takes. It isn't busy once there's nothing more.
    pub fn work(&mut self, ram: &mut [u8]) -> u64 {
        match self.stage {
            Stage::Idle => {
                self.busy = false;
                0
            }
            Stage::Block => self.block(ram),
            Stage::Record => self.record(ram),
            Stage::Rows(n) => {
                let t = self.row(ram);
                self.stage = if n > 1 { Stage::Rows(n - 1) } else {
                    self.words[SPRDLINE] = self.words[SPRDLINE].wrapping_add(self.words[SPRDOFF]);
                    Stage::Record
                };
                t
            }
            Stage::Finish => self.finish(ram),
        }
    }
    fn end(&mut self) {
        self.busy = false;
        self.stage = Stage::Idle;
    }

    fn block(&mut self, ram: &[u8]) -> u64 {
        let at = self.words[SCBNEXT];
        if at >> 8 == 0 {
            self.end();
            return 4;
        }
        self.words[SCBADR] = at;
        self.control = std::array::from_fn(|i| ram[at.wrapping_add(i as u16) as usize]);
        self.words[TMPADR] = at.wrapping_add(3);
        self.words[SCBNEXT] = self.next_word(ram);
        let how = self.control[1];
        if how & 4 != 0 {
            if self.stop {
                self.end();
            }
            return 24;
        }
        self.words[SPRDLINE] = self.next_word(ram);
        self.words[HPOSSTRT] = self.next_word(ram).wrapping_sub(self.words[HOFF]);
        self.words[VPOSSTRT] = self.next_word(ram).wrapping_sub(self.words[VOFF]);
        (self.words[STRETCH], self.words[TILT], self.words[TILTACUM]) = (0, 0, 0);
        let depth = how >> 4 & 3;
        let mut time = 40;
        if depth > 0 {
            self.words[SPRHSIZ] = self.next_word(ram);
            self.words[SPRVSIZ] = self.next_word(ram);
            time += 8;
        }
        if depth > 1 {
            self.words[STRETCH] = self.next_word(ram);
            time += 4;
        }
        if depth > 2 {
            self.words[TILT] = self.next_word(ram);
            time += 4;
        }
        if how & 8 == 0 {
            // (If they start just there, the last two bytes are missed.)
            let at = self.words[TMPADR];
            for i in 0..if at as u8 == 0xFA { 6 } else { 8 } {
                let b = ram[at.wrapping_add(i) as usize];
                (self.pens[i as usize * 2], self.pens[i as usize * 2 + 1]) = (b >> 4, b & 15);
            }
            self.words[TMPADR] = at.wrapping_add(8);
            time += 8;
        }
        self.corner = STARTS[how as usize & 3];
        self.first = self.turned();
        (self.seen, self.most) = (false, 0);
        self.sprites += 1;
        if self.drawn.len() < MOST {
            let w = |i: usize| self.words[i];
            self.drawn.push(Drawn { block: w(SCBADR), control: self.control, data: w(SPRDLINE), at: (w(HPOSSTRT) as i16, w(VPOSSTRT) as i16), size: (w(SPRHSIZ), w(SPRVSIZ)), stretch: w(STRETCH), tilt: w(TILT), pens: self.pens });
        }
        self.start_corner();
        self.stage = Stage::Record;
        time
    }
    /// The way it's really going.
    fn turned(&self) -> (i8, i8) {
        let (x, y) = CORNERS[self.corner as usize & 3];
        (if self.control[0] & 0x20 != 0 { -x } else { x }, if self.control[0] & 0x10 != 0 { -y } else { y })
    }
    fn start_corner(&mut self) {
        self.way = self.turned();
        let y = self.words[VPOSSTRT];
        self.words[SPRVPOS] = if self.way.1 == self.first.1 { y } else { y.wrapping_add(self.way.1 as u16) };
        self.words[VSIZACUM] = if CORNERS[self.corner as usize & 3].1 > 0 { self.words[VSIZOFF] } else { 0 };
    }

    fn record(&mut self, ram: &[u8]) -> u64 {
        let offset = ram[self.words[SPRDLINE] as usize];
        self.words[SPRDOFF] = offset as u16;
        match offset {
            0 => {
                self.stage = Stage::Finish;
                8
            }
            1 => {
                self.words[SPRDLINE] = self.words[SPRDLINE].wrapping_add(1);
                self.corner = (self.corner + 1) & 3;
                self.start_corner();
                16
            }
            _ => {
                let sum = self.words[VSIZACUM].wrapping_add(self.words[SPRVSIZ]);
                self.words[VSIZACUM] = sum & 0xFF;
                match (sum >> 8) as u8 {
                    0 => self.words[SPRDLINE] = self.words[SPRDLINE].wrapping_add(offset as u16),
                    n => {
                        self.stage = Stage::Rows(n);
                        return 0;
                    }
                }
                20
            }
        }
    }

    fn finish(&mut self, ram: &mut [u8]) -> u64 {
        let at = self.words[SCBADR].wrapping_add(self.words[COLLOFF]) as usize;
        let hidden = if self.everon && !self.seen { 0x80 } else { 0 };
        let mut time = 4;
        if self.collides() && self.control[0] & 7 != 0 {
            ram[at] = self.most | hidden;
            time += 6;
        } else if self.everon {
            ram[at] = ram[at] & 0x7F | hidden;
            time += 10;
        }
        if self.stop { self.end() } else { self.stage = Stage::Block }
        time
    }

    /// One row on the screen.
    fn row(&mut self, ram: &mut [u8]) -> u64 {
        let y = self.words[SPRVPOS] as i16 as i32;
        let (dx, dy) = (self.way.0 as i32, self.way.1 as i32);
        let mut x = self.words[HPOSSTRT] as i16 as i32;
        if self.way.0 != self.first.0 {
            x += dx;
        }
        let time = if !(0..=BOTTOM).contains(&y) {
            // (If it's on its way off there's nothing to work out but where the next one is.)
            if (dy > 0) == (y > BOTTOM) { 8 } else { 46 }
        } else if dx > 0 && x > RIGHT || dx < 0 && x < 0 {
            46
        } else {
            self.dots(ram, x, y as usize)
        };
        self.words[SPRVPOS] = self.words[SPRVPOS].wrapping_add(dy as u16);
        let stretch = self.words[STRETCH];
        let mut more = 0;
        if stretch != 0 {
            self.words[SPRHSIZ] = self.words[SPRHSIZ].wrapping_add(stretch);
            if self.modes & 0x10 != 0 {
                self.words[SPRVSIZ] = self.words[SPRVSIZ].wrapping_add(stretch);
            }
            more += 8;
        }
        if self.words[TILT] != 0 {
            let sum = self.words[TILTACUM].wrapping_add(self.words[TILT]);
            self.words[HPOSSTRT] = self.words[HPOSSTRT].wrapping_add((sum as i16 >> 8) as u16);
            self.words[TILTACUM] = sum & 0xFF;
            more += 18;
        }
        time + more
    }

    fn dots(&mut self, ram: &mut [u8], start: i32, y: usize) -> u64 {
        let (offset, from) = (self.words[SPRDOFF], self.words[SPRDLINE]);
        let kind = self.control[0] & 7;
        let bpp = (self.control[0] >> 6) as u32 + 1;
        let dx = self.way.0 as i32;
        let size = self.words[SPRHSIZ];
        let mut fraction = if CORNERS[self.corner as usize & 3].0 > 0 { self.words[HSIZOFF] } else { 0 };
        let line = |base: u16| base.wrapping_add((y * 80) as u16);
        let (video, collision) = (line(self.words[VIDBAS]), line(self.words[COLLBAS]));
        (self.words[VIDADR], self.words[COLLADR]) = (video, collision);
        self.words[PROCADR] = from.wrapping_add(1);
        let actions = self.actions(kind);
        let number = self.control[2] & 15;

        // What it has to look at in the collision numbers, eight dots at a time.
        let mut touched = [0u32; 3];
        let (mut read, mut out, mut painted, mut runs, mut copies) = (0u64, 0u64, 0u64, 0u64, 0u64);
        let mut x = start;
        let mut most = self.most;
        let mut seen = self.seen;
        let source = ram;
        let mut bits = 8 * (offset as u32 - 1);
        let literal = self.control[1] & 0x80 != 0;
        let mut at = from.wrapping_add(1);
        let (mut held, mut count) = (0u32, 0u32);
        // The next so many bits, from the top: it always needs one over. (What's drawn can land on what's being read.)
        macro_rules! take {
            ($n:expr) => {{
                let n: u32 = $n;
                if bits <= n {
                    None
                } else {
                    bits -= n;
                    if count < n {
                        held = held << 8 | source[at as usize] as u32;
                        at = at.wrapping_add(1);
                        count += 8;
                    }
                    count -= n;
                    Some((held >> count) as u8 & ((1u32 << n) - 1) as u8)
                }
            }};
        }
        'row: loop {
            // A run of the same, or so many that aren't.
            let (run, many) = if literal {
                (None, u32::MAX)
            } else {
                match take!(5) {
                    None | Some(0) => break,
                    Some(h) if h & 0x10 == 0 => {
                        runs += 1;
                        match take!(bpp) {
                            None => break,
                            v => (v, (h & 15) as u32 + 1),
                        }
                    }
                    Some(h) => {
                        copies += 1;
                        (None, (h & 15) as u32 + 1)
                    }
                }
            };
            for _ in 0..many {
                let index = match run {
                    Some(v) => v,
                    None => match take!(bpp) {
                        Some(v) => v,
                        None => break 'row,
                    },
                };
                read += 1;
                let sum = fraction.wrapping_add(size);
                fraction = sum & 0xFF;
                let n = sum >> 8;
                if n == 0 {
                    continue;
                }
                let pen = self.pens[index as usize & 15];
                let (paint, hit) = actions[pen as usize];
                for _ in 0..n {
                    if !(0..=RIGHT).contains(&x) {
                        if (dx > 0) == (x > RIGHT) {
                            break 'row;
                        }
                        x += dx;
                        continue;
                    }
                    seen = true;
                    out += 1;
                    let (along, shift) = (x as u16 >> 1, if x & 1 == 0 { 4 } else { 0 });
                    if paint {
                        painted += 1;
                        let b = &mut source[video.wrapping_add(along) as usize];
                        *b = if kind == 6 { *b ^ pen << shift } else { *b & 0xF0 >> shift | pen << shift };
                    }
                    if hit != Hit::None {
                        let group = 1u32 << (x >> 3);
                        if hit == Hit::Keep {
                            touched[0] |= group;
                        } else {
                            let b = &mut source[collision.wrapping_add(along) as usize];
                            if hit == Hit::Detect {
                                most = most.max(*b >> shift & 15);
                                touched[2] |= group;
                            } else {
                                touched[1] |= group;
                            }
                            *b = *b & 0xF0 >> shift | number << shift;
                        }
                    }
                    x += dx;
                }
            }
        }
        (self.most, self.seen) = (most, seen);
        self.words[PROCADR] = at;
        // How long it takes, from measurements people have published: taking the data apart and putting dots
        // together go on at once, and each packet and each look at the collision numbers is some more.
        let groups = |m: u32| m.count_ones() as u64;
        let detect = groups(touched[2]);
        let write = groups(touched[1] & !touched[2]);
        let keep = groups(touched[0] & !touched[1] & !touched[2]);
        72 + 2 * read.max(out) + (runs * 9 + copies * 18 + detect * 27 + write * 8 + keep * 10) / 2 + if kind == 6 { painted } else { 0 }
    }
    /// Whether each pen's painted, and what it does to the collision numbers.
    fn actions(&self, kind: u8) -> [(bool, Hit); 16] {
        let collides = self.collides();
        std::array::from_fn(|pen| {
            let (paint, hit) = match (kind, pen) {
                (0, 14) => (true, Hit::Keep),
                (0, _) => (true, Hit::Write),
                (1, _) => (true, Hit::None),
                (_, 0) => (false, Hit::None),
                (2 | 3, 15) => (false, Hit::Detect),
                (2 | 6 | 7, 14) => (true, Hit::Keep),
                (5, _) => (true, Hit::None),
                _ => (true, Hit::Detect),
            };
            (paint, if collides { hit } else { Hit::None })
        })
    }
}
