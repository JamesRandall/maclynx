//! From what Mikey's four channels put out to what's heard: the filter
//! that's between them and the speaker, and then our samples.

use crate::state::{State, Sync};
use std::sync::OnceLock;

/// Samples a second, as heard.
pub const RATE: u64 = 48_000;
/// Clocks in a block that's averaged into one sample of the mix.
const BLOCK: u64 = 128;
/// How much of the way to where it's going the low-pass filter gets in a block, in 256ths: one resistor and one capacitor, at about 4 kHz.
const LOW: i64 = 47;

const TAPS: usize = 48;
const PHASES: usize = 128;
type Filter = [[i32; TAPS]; PHASES];

/// A short filter for each place between two samples, to go from the mix's rate to ours without what's too high for it folding back.
fn filter() -> &'static Filter {
    static F: OnceLock<Box<Filter>> = OnceLock::new();
    F.get_or_init(|| {
        let mut f = Box::new([[0; TAPS]; PHASES]);
        for (p, row) in f.iter_mut().enumerate() {
            let one = |i: usize| {
                let x = i as f64 - (TAPS / 2 - 1) as f64 - p as f64 / PHASES as f64;
                let cut = 0.34;
                let s = if x.abs() < 1e-9 { cut } else { (std::f64::consts::PI * x * cut).sin() / (std::f64::consts::PI * x) };
                let w = std::f64::consts::PI * x / (TAPS as f64 / 2.0);
                s * (0.42 + 0.5 * w.cos() + 0.08 * (2.0 * w).cos())
            };
            let total: f64 = (0..TAPS).map(one).sum();
            for (i, v) in row.iter_mut().enumerate() {
                *v = (one(i) / total * 32768.0).round() as i32;
            }
        }
        f
    })
}

#[derive(Clone)]
pub struct Sound {
    hz: u64,
    now: u64,
    /// What's being put out on each side: as far as 7620 either way.
    pub level: [i32; 2],
    /// What's been heard of this block so far.
    sum: [i64; 2],
    low: [i64; 2],
    recent: [(i32, i32); TAPS],
    at: u8,
    between: u64,
    /// What's left after taking out how far from the middle it all sits.
    held: [i64; 2],

    // Not the machine's.
    pub muted: u16,
    /// Stereo, at `RATE`.
    pub output: Vec<i16>,
}

impl Sound {
    pub fn new(hz: u64) -> Sound {
        Sound { hz, now: 0, level: [0; 2], sum: [0; 2], low: [0; 2], recent: [(0, 0); TAPS], at: 0, between: 0, held: [0; 2], muted: 0, output: vec![] }
    }

    /// Plays everything up to a moment.
    pub fn run(&mut self, now: u64) {
        while self.now < now {
            let end = (self.now / BLOCK + 1) * BLOCK;
            let to = end.min(now);
            for i in 0..2 {
                self.sum[i] += self.level[i] as i64 * (to - self.now) as i64;
            }
            self.now = to;
            if to == end {
                self.block();
            }
        }
    }

    fn block(&mut self) {
        for i in 0..2 {
            self.low[i] += ((self.sum[i] * 1024 / BLOCK as i64) - self.low[i]) * LOW >> 8;
        }
        self.recent[self.at as usize] = ((self.low[0] >> 8) as i32, (self.low[1] >> 8) as i32);
        self.sum = [0; 2];
        self.at = (self.at + 1) % TAPS as u8;
        self.between += RATE * BLOCK;
        if self.between >= self.hz {
            self.between -= self.hz;
            self.put();
        }
    }

    fn put(&mut self) {
        // (How long ago it was, as part of a sample: so how far on from the one before last.)
        let late = (self.between * PHASES as u64 / (RATE * BLOCK)) as usize;
        let row = &filter()[PHASES - 1 - late.min(PHASES - 1)];
        let (mut l, mut r) = (0i64, 0i64);
        for (i, k) in row.iter().enumerate() {
            let (a, b) = self.recent[(self.at as usize + i) % TAPS];
            l += a as i64 * *k as i64;
            r += b as i64 * *k as i64;
        }
        let level = |v: i64, held: &mut i64| {
            // The output has a capacitor in the way, which lets only changes through.
            *held += (v - *held) >> 11;
            ((v - *held) >> 15).clamp(-32768, 32767) as i16
        };
        let out = [level(l, &mut self.held[0]), level(r, &mut self.held[1])];
        if self.output.len() < RATE as usize * 8 {
            self.output.extend(out);
        }
    }

    pub fn set(&mut self, now: u64, level: [i32; 2]) {
        if level != self.level {
            self.run(now);
            self.level = level;
        }
    }
}

impl Sync for Sound {
    fn sync(&mut self, s: &mut State) {
        self.now.sync(s);
        self.level.sync(s);
        self.sum.sync(s);
        self.low.sync(s);
        self.recent.sync(s);
        self.at.sync(s);
        self.between.sync(s);
        self.held.sync(s);
        if s.loading() && self.at as usize >= TAPS {
            s.fail();
            self.at = 0;
        }
    }
}
