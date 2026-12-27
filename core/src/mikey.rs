//! Mikey, but for its processor: the timers everything goes by, the sound
//! channels that are timers too, the interrupts, and what puts the picture on
//! the screen. It's brought up to date when something's due or is looked at.

use crate::serial::Serial;
use crate::sound::Sound;
use crate::state::{State, Sync};
use crate::sync_fields;

pub const NEVER: u64 = u64::MAX;
pub const WIDTH: usize = 160;
pub const HEIGHT: usize = 102;
/// Clocks in a line, as every program sets it up.
pub const LINE: u64 = 159 * 16;
/// The screen's sent in the last part of each line, this many clocks to a dot.
const DOT: u64 = 12;
const SENT: u64 = DOT * WIDTH as u64;
/// Dots that are read from memory at once, and how long that has it for.
const GROUP: usize = 16;
const BURST: u64 = 32;
/// If there's been no picture for this long, there's an empty one.
const BLANK: u64 = 540_000;

/// How often each of the clocks a timer can go by ticks, and when it does.
const CLOCKS: [(u64, u64); 7] = [(16, 1), (32, 17), (64, 56), (128, 120), (256, 120), (512, 376), (1024, 897)];
/// The timer that each one's going round can clock.
const LINKS: [usize; 12] = [2, 3, 4, 5, NONE, 7, NONE, 8, 9, 10, 11, 1];
const NONE: usize = 99;
pub const TIMERS: usize = 12;

const DONE: u8 = 8;
const LAST: u8 = 4;

#[derive(Clone)]
pub struct Timer {
    pub backup: u8,
    pub control: u8,
    pub count: u8,
    pub status: u8,
    /// When `count` was right, and when it next goes round.
    at: u64,
    due: u64,
}
sync_fields!(Timer { backup, control, count, status, at, due });

impl Timer {
    pub fn counting(&self) -> bool {
        self.control & 8 != 0 && (self.control & 0x10 != 0 || self.status & DONE == 0)
    }
    pub fn linked(&self) -> bool {
        self.control & 7 == 7
    }
    /// Clocks between times it goes round, unless that's up to another.
    pub fn period(&self) -> Option<u64> {
        CLOCKS.get(self.control as usize & 7).map(|c| c.0 * (self.backup as u64 + 1))
    }
    fn ticking(&self) -> bool {
        self.counting() && !self.linked()
    }
    /// Counts what there's been since it was last looked at. It won't have gone round.
    fn catch_up(&mut self, now: u64) {
        if self.ticking() && now > self.at {
            let (period, phase) = CLOCKS[self.control as usize & 7];
            let ticks = (now + period - phase) / period - (self.at + period - phase) / period;
            if ticks > 0 {
                self.count = self.count.wrapping_sub(ticks as u8);
                self.status &= !LAST;
            }
        }
        self.at = self.at.max(now);
    }
    fn schedule(&mut self) {
        self.due = if self.ticking() {
            let (period, phase) = CLOCKS[self.control as usize & 7];
            let next = self.at + period - (self.at + period - phase) % period;
            next + self.count as u64 * period
        } else {
            NEVER
        };
    }
}

/// What a sound channel has besides its timer.
#[derive(Clone, Default)]
pub struct Channel {
    pub volume: i8,
    pub feedback: u8,
    pub out: i8,
    pub shift: u16,
}
sync_fields!(Channel { volume, feedback, out, shift });

impl Channel {
    /// Which bits of the shift register are put together to make the next.
    pub fn taps(&self, control: u8) -> u16 {
        let f = self.feedback as u16;
        f & 0x3F | (f & 0xC0) << 4 | (control & 0x80) as u16
    }
    pub fn clock(&mut self, control: u8) {
        let new = (self.shift & self.taps(control)).count_ones() & 1 ^ 1;
        self.shift = (self.shift << 1 | new as u16) & 0xFFF;
        let v = if new != 0 { self.volume as i32 } else { -(self.volume as i32) };
        let v = if control & 0x20 != 0 { self.out as i32 + v } else { v };
        self.out = v.clamp(-128, 127) as i8;
    }
}

pub const CHANNELS: [&str; 4] = ["Channel 0", "Channel 1", "Channel 2", "Channel 3"];

pub struct Frame {
    pub width: usize,
    pub height: usize,
    /// RGBA, from the top left.
    pub pixels: Vec<u32>,
}

/// A write to something that shows, for the picture log.
#[derive(Clone, Copy)]
pub struct Change {
    pub line: u16,
    pub dot: u16,
    pub address: u16,
    pub value: u8,
}
const MOST: usize = 20_000;

pub struct Mikey {
    pub timers: [Timer; TIMERS],
    pub channels: [Channel; 4],
    pub attenuation: [u8; 4],
    pub panning: u8,
    pub silenced: u8,
    pub sound: Sound,
    pub serial: Serial,
    pub pending: u8,
    /// It's the second Lynx's.
    pub second: bool,

    pub greens: [u8; 16],
    pub blue_reds: [u8; 16],
    colours: [u32; 16],
    pub display: u8,
    pub address: u16,
    pub pbkup: u8,
    pub direction: u8,
    pub data: u8,
    pub system: u8,
    pub test: [u8; 2],

    pub now: u64,
    /// When something's next due.
    pub event: u64,
    /// Clocks it's had the memory for, that whatever else wanted it has yet to wait.
    pub stall: u64,

    // The picture
    /// How far down it is, counting from where the picture ends.
    pub line: u16,
    pub line_start: u64,
    /// Where this one's picture starts; and which it is, if it has one.
    first: u64,
    row: Option<u8>,
    /// What Timer 2 goes round to makes this many of them.
    pub shown_at: u16,
    drawn: u8,
    latched: u16,
    group: u8,
    fetch: u64,
    pens: [u8; WIDTH / 2],
    ahead: [u8; 8],
    pub rest: bool,
    rows: u128,
    last_frame: u64,

    // What's seen, rather than what does the seeing.
    working: Vec<u32>,
    pub frame: Frame,
    pub frame_number: u64,
    pub frame_ready: bool,
    pub log_changes: bool,
    changes: Vec<Change>,
    pub last_changes: Vec<Change>,
}

const BLACK: u32 = 0xFF00_0000;

/// A colour as the screen shows it.
pub fn rgb(green: u8, blue_red: u8) -> u32 {
    let level = |v: u8| (v as u32 & 15) * 17;
    BLACK | level(blue_red >> 4) << 16 | level(green) << 8 | level(blue_red)
}

impl Mikey {
    pub fn new(second: bool, hz: u64) -> Mikey {
        Mikey {
            timers: std::array::from_fn(|_| Timer { backup: 0, control: 0, count: 0, status: 0, at: 0, due: NEVER }), channels: Default::default(), attenuation: [0xFF; 4], panning: 0, silenced: 0,
            sound: Sound::new(hz), serial: Serial::default(), pending: 0, second, greens: [0; 16], blue_reds: [0; 16], colours: [BLACK; 16], display: 0, address: 0, pbkup: 0, direction: 0, data: 0, system: 0, test: [0; 2],
            now: 0, event: 0, stall: 0, line: 0, line_start: 0, first: 0, row: None, shown_at: 3, drawn: 0, latched: 0, group: 0, fetch: NEVER, pens: [0; WIDTH / 2], ahead: [0; 8], rest: false, rows: 0, last_frame: 0,
            working: vec![BLACK; WIDTH * HEIGHT], frame: Frame { width: WIDTH, height: HEIGHT, pixels: vec![BLACK; WIDTH * HEIGHT] }, frame_number: 0, frame_ready: false, log_changes: false, changes: vec![], last_changes: vec![],
        }
    }

    // MARK: Time

    /// Does everything that's due by now.
    pub fn run(&mut self, now: u64, ram: &[u8]) {
        while self.event <= now {
            let t = self.event;
            self.now = t;
            if self.fetch == t {
                self.read_group(ram);
            }
            for n in 0..TIMERS {
                if self.timers[n].due == t {
                    self.timers[n].at = t;
                    self.timers[n].count = 0;
                    self.timers[n].status |= LAST;
                    self.around(n, ram);
                    self.timers[n].schedule();
                }
            }
            if t >= self.last_frame + BLANK {
                self.end_frame();
            }
            self.look_ahead();
        }
        self.now = self.now.max(now);
    }
    fn look_ahead(&mut self) {
        self.event = self.timers.iter().map(|t| t.due).min().unwrap().min(self.fetch).min(self.last_frame + BLANK);
    }

    /// A timer's gone past nothing: starts it again, and does what that's for.
    fn around(&mut self, n: usize, ram: &[u8]) {
        let mut n = n;
        // (All twelve could be waiting for each other, in a ring.)
        for _ in 0..TIMERS {
            if n == 0 {
                self.start_line(ram);
            }
            let t = &mut self.timers[n];
            t.status |= DONE;
            if t.control & 0x10 != 0 {
                t.count = t.backup;
            }
            if t.control & 0x40 != 0 {
                t.status &= !DONE;
            }
            let control = t.control;
            match n {
                4 => {
                    self.serial.clock();
                    self.ask_for_serial();
                }
                0..=7 if control & 0x80 != 0 => self.pending |= 1 << n,
                8.. => {
                    self.channels[n - 8].clock(control);
                    self.mix();
                }
                _ => {}
            }
            let next = LINKS[n];
            if next == NONE || !self.timers[next].linked() || !self.timers[next].counting() || !self.clock(next) {
                return;
            }
            n = next;
        }
    }
    /// One count for a timer: gives whether that took it round.
    fn clock(&mut self, n: usize) -> bool {
        let t = &mut self.timers[n];
        if t.count > 0 {
            t.count -= 1;
            return false;
        }
        true
    }

    fn ask_for_serial(&mut self) {
        if self.serial.asking() {
            self.pending |= 0x10;
        }
    }
    /// The interrupts that are wanted by something that's allowed to.
    #[inline(always)]
    pub fn asking(&self) -> u8 {
        if self.pending == 0 {
            return 0;
        }
        self.pending & self.enabled()
    }
    pub fn enabled(&self) -> u8 {
        (0..8).filter(|n| *n == 4 || self.timers[*n].control & 0x80 != 0).fold(0, |m, n| m | 1 << n)
    }

    // MARK: Sound

    /// How much of a channel goes to each side, in fifteenths.
    pub fn volumes(&self, i: usize) -> [i32; 2] {
        if !self.second {
            return [15, 15];
        }
        [4, 0].map(|side| {
            let bit = 1 << (i + side);
            if self.silenced & bit != 0 { 0 } else if self.panning & bit == 0 { 15 } else { self.attenuation[i] as i32 >> side & 15 }
        })
    }
    /// Works out what's to be heard from here on.
    pub fn mix(&mut self) {
        let mut level = [0; 2];
        for i in 0..4 {
            if self.sound.muted >> i & 1 == 0 {
                let v = self.volumes(i);
                level[0] += self.channels[i].out as i32 * v[0];
                level[1] += self.channels[i].out as i32 * v[1];
            }
        }
        self.sound.set(self.now, level);
    }

    // MARK: The picture

    /// Timer 0's gone round. Timer 2, which counts the lines, hasn't heard yet.
    fn start_line(&mut self, ram: &[u8]) {
        self.draw(WIDTH);
        let lines = &self.timers[2];
        let (on, left, most) = (lines.counting(), lines.count, lines.backup);
        let length = self.timers[0].period().unwrap_or(LINE);
        self.line_start = self.now;
        self.first = self.now + length.saturating_sub(SENT);
        self.fetch = NEVER;
        let was = self.row.take();
        if !on {
            return;
        }
        self.line = (self.line + 1).min(999);
        if left == 0 {
            self.end_frame();
            self.line = 0;
        }
        if left == most {
            self.rest = false;
        }
        if left as u16 + 1 == most as u16 {
            self.latched = self.address;
            self.shown_at = self.line + (most as u16).saturating_sub(103).max(1);
        }
        let top = most.saturating_sub(2).min(HEIGHT as u8);
        if left > 0 && left <= top {
            let row = top - left;
            if row == 1 {
                self.rest = true;
            }
            self.row = Some(row);
            self.drawn = 0;
            if was.map(|r| r + 1) == Some(row) {
                self.pens[..8].copy_from_slice(&self.ahead);
            } else {
                let g = self.group_at(ram, row, 0);
                self.pens[..8].copy_from_slice(&g);
            }
            self.group = 1;
            self.fetch = self.first + 8;
        } else {
            // With nothing to show, the memory still has to be refreshed.
            self.stall += length / 256 * 4;
        }
    }
    fn group_at(&mut self, ram: &[u8], row: u8, group: u8) -> [u8; 8] {
        if self.display & 1 == 0 {
            return [0; 8];
        }
        self.stall += BURST;
        let along = row as u16 * (WIDTH / 2) as u16 + group as u16 * 8;
        let start = self.latched & 0xFFFC;
        std::array::from_fn(|i| {
            let i = along + i as u16;
            // (Upside down, it goes backwards through memory, and has the dots in each byte the other way about.)
            if self.display & 2 != 0 { ram[(start | 3).wrapping_sub(i) as usize].rotate_left(4) } else { ram[start.wrapping_add(i) as usize] }
        })
    }
    /// The memory's read a while before it's needed: the last time in each line, it's for the next.
    fn read_group(&mut self, ram: &[u8]) {
        let Some(row) = self.row else {
            self.fetch = NEVER;
            return;
        };
        if self.group as usize == WIDTH / GROUP {
            self.fetch = NEVER;
            if (row as usize) < HEIGHT - 1 {
                self.ahead = self.group_at(ram, row + 1, 0);
            }
            return;
        }
        let g = self.group_at(ram, row, self.group);
        self.pens[self.group as usize * 8..][..8].copy_from_slice(&g);
        self.group += 1;
        self.fetch += GROUP as u64 * DOT;
    }

    /// Sends the dots up to one that haven't been, in the colours there are now.
    fn draw(&mut self, to: usize) {
        let Some(row) = self.row else { return };
        let from = self.drawn as usize;
        let to = to.min(WIDTH);
        if to <= from {
            return;
        }
        let out = &mut self.working[row as usize * WIDTH..][..WIDTH];
        for x in from..to {
            let b = self.pens[x / 2];
            out[x] = self.colours[(if x & 1 == 0 { b >> 4 } else { b & 15 }) as usize];
        }
        self.drawn = to as u8;
        self.rows |= 1 << row;
    }
    /// Something that shows is about to change.
    fn changing(&mut self, address: u16, value: u8) {
        self.draw((self.now.saturating_sub(self.first)).div_ceil(DOT).min(WIDTH as u64) as usize);
        if self.log_changes && self.changes.len() < MOST {
            self.changes.push(Change { line: self.line, dot: self.dot(self.now), address, value });
        }
    }
    pub fn dot(&self, now: u64) -> u16 {
        ((now - self.line_start.min(now)) / DOT).min(999) as u16
    }
    /// The row of the picture it's on, if it's on one.
    pub fn row(&self) -> Option<u8> {
        self.row
    }

    /// Lines in each picture, with the ones that aren't seen.
    pub fn lines(&self) -> u16 {
        self.timers[2].backup as u16 + 1
    }
    /// Where on the picture some part of a line is, for something that was written then: it may be off it.
    pub fn on_picture(&self, line: u16, dot: u16) -> (i32, i32) {
        let before = self.timers[0].period().unwrap_or(LINE).saturating_sub(SENT) / DOT;
        (dot as i32 - before as i32, line as i32 - self.shown_at as i32)
    }
    /// Clocks between the times a timer goes round, if it does.
    pub fn period(&self, n: usize) -> Option<u64> {
        let mut n = n;
        let mut by = 1;
        for _ in 0..TIMERS {
            let t = &self.timers[n];
            if !t.linked() {
                return t.period().map(|p| p * by);
            }
            if !t.counting() {
                return None;
            }
            by *= t.backup as u64 + 1;
            n = LINKS.iter().position(|l| *l == n)?;
        }
        None
    }

    fn end_frame(&mut self) {
        for r in 0..HEIGHT {
            if self.rows >> r & 1 == 0 {
                self.working[r * WIDTH..][..WIDTH].fill(BLACK);
            }
        }
        self.rows = 0;
        self.last_frame = self.now;
        self.frame.pixels.copy_from_slice(&self.working);
        self.frame_number += 1;
        self.frame_ready = true;
        self.last_changes = std::mem::take(&mut self.changes);
    }
    /// The picture as it is this moment, when it's stopped partway down one.
    pub fn compose(&mut self) {
        self.draw((self.now.saturating_sub(self.first)).div_ceil(DOT).min(WIDTH as u64) as usize);
        self.frame.pixels.copy_from_slice(&self.working);
    }

    // MARK: Registers

    /// How long the timers and the sound channels keep whoever wants one waiting: each has its turn.
    pub fn wait(a: u16, now: u64) -> u64 {
        ((a as u64 >> 2 & 7) + if a & 0x20 != 0 { 8 } else { 0 }).wrapping_sub(now) & 15
    }
    /// A sound channel is a timer whose four registers are all over the place.
    fn sound_part(a: u16) -> (usize, usize) {
        ((a as usize >> 3 & 3), a as usize & 7)
    }

    pub fn read(&mut self, a: u16) -> u8 {
        let v = self.peek(a);
        match a & 0xFF {
            0x8D => {
                self.serial.read();
            }
            _ => {}
        }
        v
    }
    /// What there is to read, without anything noticing.
    pub fn peek(&self, a: u16) -> u8 {
        let timer = |n: usize| {
            let mut t = self.timers[n].clone();
            t.catch_up(self.now);
            t
        };
        match a & 0xFF {
            r @ 0..=0x1F => {
                let t = timer(r as usize >> 2);
                match r & 3 { 0 => t.backup, 1 => t.control, 2 => t.count, _ => t.status }
            }
            0x20..=0x3F => {
                let (i, part) = Self::sound_part(a);
                let (c, t) = (&self.channels[i], timer(i + 8));
                match part {
                    0 => c.volume as u8,
                    1 => c.feedback,
                    2 => c.out as u8,
                    3 => c.shift as u8,
                    4 => t.backup,
                    5 => t.control,
                    6 => t.count,
                    _ => (c.shift >> 4) as u8 & 0xF0 | t.status & 15,
                }
            }
            r @ 0x40..=0x50 => match r {
                _ if !self.second => 0xFD,
                0x40..=0x43 => self.attenuation[r as usize & 3],
                0x44 => self.panning,
                0x50 => self.silenced,
                _ => 0xFF,
            },
            0x80 | 0x81 => self.pending,
            0x84 | 0x85 => 0,
            0x86 => 0x80,
            0x87 => 0x80,
            0x88 => 1 + self.second as u8,
            0x8B => self.pins(),
            0x8C => self.serial.status,
            0x8D => self.serial.received,
            0x98 => 0xFD,
            r @ 0xA0..=0xAF => self.greens[r as usize & 15] | 0xF0,
            r @ 0xB0..=0xBF => self.blue_reds[r as usize & 15],
            _ => 0xFF,
        }
    }
    /// What's on the pins. (The one the cartridge can use is up to whoever's asking.)
    fn pins(&self) -> u8 {
        let out = self.direction;
        // Mains power, the cartridge's data, no cable, the screen's rest, and the cartridge's other pin.
        let into = 0x01 | 0x04 | 0x10;
        let mut v = self.data & out | into & !out;
        if out & 8 != 0 && !self.rest {
            v &= !8;
        }
        v & 0x1F
    }
    /// What it's putting on the pin the cartridge has, if it is.
    pub fn audin(&self) -> Option<bool> {
        (self.direction & 0x10 != 0).then_some(self.data & 0x10 != 0)
    }

    pub fn write(&mut self, a: u16, v: u8, ram: &[u8]) {
        match a & 0xFF {
            r @ 0..=0x1F => self.write_timer(r as usize >> 2, r as usize & 3, v, ram),
            0x20..=0x3F => {
                let (i, part) = Self::sound_part(a);
                let c = &mut self.channels[i];
                match part {
                    0 => c.volume = v as i8,
                    1 => c.feedback = v,
                    2 => {
                        c.out = v as i8;
                        self.mix();
                    }
                    3 => c.shift = c.shift & 0xF00 | v as u16,
                    7 => {
                        c.shift = c.shift & 0xFF | (v as u16 & 0xF0) << 4;
                        self.write_timer(i + 8, 3, v & 15, ram);
                    }
                    _ => self.write_timer(i + 8, part - 4, v, ram),
                }
            }
            r @ 0x40..=0x50 if self.second => {
                match r {
                    0x40..=0x43 => self.attenuation[r as usize & 3] = v,
                    0x44 => self.panning = v,
                    0x50 => self.silenced = v,
                    _ => {}
                }
                self.mix();
            }
            0x80 => {
                self.pending &= !v;
                self.ask_for_serial();
            }
            0x81 => self.pending |= v,
            0x87 => self.system = v,
            0x8A => self.direction = v,
            0x8B => self.data = v,
            0x8C => {
                self.serial.write_control(v);
                self.ask_for_serial();
            }
            0x8D => {
                self.serial.write(v);
            }
            0x92 => {
                self.changing(a, v);
                self.display = v;
            }
            0x93 => self.pbkup = v,
            0x94 => {
                self.changing(a, v);
                self.address = self.address & 0xFF00 | v as u16;
            }
            0x95 => {
                self.changing(a, v);
                self.address = self.address & 0xFF | (v as u16) << 8;
            }
            r @ (0x9C | 0x9D) => self.test[r as usize & 1] = v,
            r @ 0xA0..=0xBF => {
                self.changing(a, v);
                let i = r as usize & 15;
                if r < 0xB0 { self.greens[i] = v & 15 } else { self.blue_reds[i] = v }
                self.colours[i] = rgb(self.greens[i], self.blue_reds[i]);
            }
            _ => {}
        }
    }

    fn write_timer(&mut self, n: usize, part: usize, v: u8, ram: &[u8]) {
        let t = &mut self.timers[n];
        t.catch_up(self.now);
        match part {
            0 => t.backup = v,
            1 => {
                t.control = v;
                if v & 0x40 != 0 {
                    t.status &= !DONE;
                }
            }
            2 => t.count = v,
            _ => {
                // It can be clocked by hand, whether or not it's counting.
                let clock = v & 2 != 0 && t.status & 2 == 0;
                if clock && self.clock(n) {
                    self.around(n, ram);
                }
                self.timers[n].status = v & DONE;
            }
        }
        self.timers[n].schedule();
        self.look_ahead();
    }
}

impl Sync for Mikey {
    fn sync(&mut self, s: &mut State) {
        self.timers.sync(s);
        self.channels.sync(s);
        self.attenuation.sync(s);
        self.panning.sync(s);
        self.silenced.sync(s);
        self.sound.sync(s);
        self.serial.sync(s);
        self.pending.sync(s);
        self.greens.sync(s);
        self.blue_reds.sync(s);
        self.display.sync(s);
        self.address.sync(s);
        self.pbkup.sync(s);
        self.direction.sync(s);
        self.data.sync(s);
        self.system.sync(s);
        self.test.sync(s);
        self.now.sync(s);
        self.event.sync(s);
        self.stall.sync(s);
        self.line.sync(s);
        self.line_start.sync(s);
        self.first.sync(s);
        self.row.sync(s);
        self.shown_at.sync(s);
        self.drawn.sync(s);
        self.latched.sync(s);
        self.group.sync(s);
        self.fetch.sync(s);
        self.pens.sync(s);
        self.ahead.sync(s);
        self.rest.sync(s);
        self.rows.sync(s);
        self.last_frame.sync(s);
        self.frame_number.sync(s);
        // (The picture so far: half of it's from before.)
        self.working.iter_mut().for_each(|p| p.sync(s));
        if s.loading() {
            if self.row.is_some_and(|r| r as usize >= HEIGHT) || self.drawn as usize > WIDTH || self.group as usize > WIDTH / GROUP {
                s.fail();
                (self.row, self.drawn, self.group) = (None, 0, 0);
            }
            for i in 0..16 {
                self.colours[i] = rgb(self.greens[i], self.blue_reds[i]);
            }
            self.frame.pixels.copy_from_slice(&self.working);
        }
    }
}
