//! Everything the processor's plugged into: 64K of memory with the two
//! chips' registers and a little ROM over the end of it, and how long it all
//! takes. Time's counted in clocks of the 16 MHz crystal.

use crate::boot::ASK;
use crate::cart::{Boot, Cart, Turn, Wire};
use crate::cpu;
use crate::mikey::Mikey;
use crate::pads::Pad;
use crate::state::{State, Sync};
use crate::suzy::Suzy;
use std::sync::Arc;

pub const HZ: u64 = 16_000_000;
pub use crate::mikey::LINE;
/// One of the processor's cycles; and when the next byte's from the same few in memory.
const CYCLE: u64 = 5;
const QUICK: u64 = 4;
/// How long Suzy takes to answer, and a cartridge.
const SUZY: u64 = 8;
const CARTRIDGE: u64 = 15;
/// What handing the memory from one chip to the other costs.
const HAND_OVER: u64 = 10;

/// A stretch of memory the debugger's interested in.
pub struct Watch {
    pub id: u32,
    pub from: u32,
    pub length: u32,
    pub read: bool,
    pub write: bool,
}
/// Something that touched it.
pub struct Seen {
    pub id: u32,
    pub address: u32,
    pub was: u8,
    pub value: u8,
    pub write: bool,
}

/// What the processor finds somewhere.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place {
    Ram,
    Suzy,
    Mikey,
    Rom,
    /// The register that says which of those there are.
    Map,
}

pub struct Board {
    pub cart: Arc<Cart>,
    pub boot: Arc<Boot>,
    pub ram: Vec<u8>,
    /// What games are saved in, if there's a chip for it.
    pub save: Vec<u8>,
    pub mikey: Mikey,
    pub suzy: Suzy,
    pub pad: Pad,
    /// How the picture's turned to be the right way up.
    pub turn: Turn,

    pub now: u64,
    /// Which parts of memory show through.
    pub map: u8,
    /// The last thing it did was fetch an instruction, or nothing: so the next can be quick.
    following: bool,
    /// The processor's waiting for Suzy.
    pub asleep: bool,
    /// Suzy's finished, and nobody's said they know.
    pub done: bool,
    /// Our boot ROM wants something to run.
    pub asked: bool,
    irq: bool,

    // The cartridge: which block, and how far into it.
    pub page: u8,
    pub counter: u16,
    wire: Wire,

    // Not the machine's.
    pub watches: Vec<Watch>,
    pub seen: Vec<Seen>,
}

impl Board {
    pub fn new(cart: Arc<Cart>, boot: Arc<Boot>, second: bool, turn: Turn) -> Board {
        Board {
            save: vec![0xFF; cart.eeprom.map_or(0, |e| e.size)], cart, boot, ram: vec![0; 0x1_0000], mikey: Mikey::new(second, HZ), suzy: Suzy::new(), pad: Pad::default(), turn,
            now: 0, map: 0, following: false, asleep: false, done: false, asked: false, irq: false, page: 0, counter: 0, wire: Wire::default(), watches: vec![], seen: vec![],
        }
    }

    pub fn refresh_rate(&self) -> f64 {
        let t = &self.mikey.timers;
        HZ as f64 / (t[0].period().unwrap_or(LINE).max(1) * (t[2].backup as u64 + 1)) as f64
    }

    // MARK: Time

    #[inline(always)]
    fn pass(&mut self, clocks: u64) {
        self.now += clocks;
        if self.now >= self.mikey.event {
            self.catch_up();
        }
    }
    /// Something's due; and it may have wanted the memory, so everything else waits.
    fn catch_up(&mut self) {
        loop {
            self.mikey.run(self.now, &self.ram);
            let stall = std::mem::take(&mut self.mikey.stall);
            self.now += stall;
            if self.now < self.mikey.event {
                break;
            }
        }
        self.irq = self.mikey.asking() != 0;
    }
    /// Brings everything up to now.
    pub fn settle(&mut self) {
        self.mikey.run(self.now, &self.ram);
        self.mikey.sound.run(self.now);
        self.irq = self.mikey.asking() != 0;
    }

    /// Lets Suzy get on for a while, with the processor asleep: until there's a row more done, or something that wakes it.
    pub fn draw(&mut self) {
        if self.irq {
            self.wake();
            return;
        }
        if self.suzy.owed == 0 && self.suzy.busy {
            self.suzy.owed = self.suzy.work(&mut self.ram);
        }
        // (It's all been drawn at the start of the time it takes: the rest is waiting for that to go by.)
        while self.suzy.owed > 0 && !self.irq {
            let n = self.suzy.owed.min(self.mikey.event.saturating_sub(self.now)).max(1);
            self.suzy.owed -= n;
            self.pass(n);
        }
        if self.suzy.owed == 0 && !self.suzy.busy {
            self.done = true;
            self.wake();
        }
    }
    fn wake(&mut self) {
        self.asleep = false;
        self.pass(HAND_OVER);
    }

    // MARK: Memory

    /// What's in the last page but the last few of its bytes, and what those are, depend on this.
    pub fn map(&mut self, v: u8) {
        self.map = v;
    }
    #[inline(always)]
    pub fn place(&self, a: u16) -> Place {
        if a < 0xFC00 {
            return Place::Ram;
        }
        let shows = |bit: u8, p: Place| if self.map >> bit & 1 == 0 { p } else { Place::Ram };
        match a {
            0xFFF8 => Place::Ram,
            0xFFF9 => Place::Map,
            0xFFFA.. => shows(3, Place::Rom),
            _ => match a >> 8 {
                0xFC => shows(0, Place::Suzy),
                0xFD => shows(1, Place::Mikey),
                _ => shows(2, Place::Rom),
            },
        }
    }

    #[inline(always)]
    fn get(&mut self, a: u16) -> u8 {
        if a < 0xFC00 {
            self.pass(CYCLE);
            return self.ram[a as usize];
        }
        self.get_high(a)
    }
    fn get_high(&mut self, a: u16) -> u8 {
        match self.place(a) {
            Place::Ram => {
                self.pass(CYCLE);
                self.ram[a as usize]
            }
            Place::Rom => {
                self.pass(CYCLE);
                self.boot.rom[a as usize & 0x1FF]
            }
            Place::Map => {
                self.pass(CYCLE);
                self.peek8(a as u32)
            }
            Place::Suzy => match a & 0xFF {
                r @ (0xB2 | 0xB3) => {
                    self.pass(CARTRIDGE);
                    let v = self.from_cart(r as usize & 1);
                    self.clock_cart();
                    v
                }
                _ => {
                    self.pass(SUZY);
                    self.suzy.touch(a, self.now);
                    self.peek_suzy(a)
                }
            },
            Place::Mikey => {
                self.pass(CYCLE);
                self.turn_of(a);
                self.mikey.run(self.now, &self.ram);
                let v = self.peek_mikey(a);
                self.mikey.read(a);
                self.irq = self.mikey.asking() != 0;
                v
            }
        }
    }
    /// The timers and the sound channels are only there to be seen one at a time.
    fn turn_of(&mut self, a: u16) {
        if a & 0xFF < 0x40 {
            self.pass(Mikey::wait(a, self.now));
        }
    }

    #[inline(always)]
    fn set(&mut self, a: u16, v: u8) {
        self.pass(CYCLE);
        if a < 0xFC00 { self.ram[a as usize] = v } else { self.put(a, v) }
    }
    /// A write to the end of memory, when it takes effect.
    pub fn put(&mut self, a: u16, v: u8) {
        match self.place(a) {
            // (What's written under the ROM goes in the memory there.)
            Place::Ram | Place::Rom => self.ram[a as usize] = v,
            Place::Map => self.map(v),
            Place::Suzy => match a & 0xFF {
                0xB2 | 0xB3 => self.clock_cart(),
                r => {
                    self.suzy.touch(a, self.now);
                    if r == 0x91 && v & 1 != 0 {
                        self.suzy.starting(self.mikey.frame_number);
                    }
                    self.suzy.write(a, v, self.now);
                }
            },
            Place::Mikey => {
                self.turn_of(a);
                self.mikey.run(self.now, &self.ram);
                self.put_mikey(a, v);
                self.irq = self.mikey.asking() != 0;
            }
        }
    }
    fn put_mikey(&mut self, a: u16, v: u8) {
        match a & 0xFF {
            0x87 => {
                // Each time this goes up it's another bit of which block; and while it's up, the start of it.
                if v & 1 != 0 && self.mikey.system & 1 == 0 {
                    self.page = self.page << 1 | self.mikey.data >> 1 & 1;
                }
                self.mikey.write(a, v, &self.ram);
                if v & 1 != 0 {
                    self.counter = 0;
                }
                self.pins();
            }
            0x8A | 0x8B => {
                self.mikey.write(a, v, &self.ram);
                self.pins();
            }
            0x90 => self.done = false,
            // It only sleeps if there's something to wait for, and nothing that would wake it.
            0x91 => {
                if self.suzy.wants_memory() && !self.done && self.mikey.asking() == 0 {
                    self.asleep = true;
                    self.pass(HAND_OVER);
                }
            }
            0xFE if a == ASK && self.boot.ours => self.asked = true,
            _ => self.mikey.write(a, v, &self.ram),
        }
    }

    // MARK: The cartridge

    fn from_cart(&self, bank: usize) -> u8 {
        let other = self.mikey.audin() == Some(true) && self.cart.blocks[bank + 2].0 != 0;
        self.cart.read(bank + if other { 2 } else { 0 }, self.page, self.counter)
    }
    /// Whether it's read or written, it goes on to the next.
    fn clock_cart(&mut self) {
        if self.mikey.system & 1 == 0 {
            self.counter = (self.counter + 1) & 0x7FF;
        }
        self.pins();
    }
    /// What there is to save games in is told what to do by two bits of how far into the block it is, and a pin.
    fn pins(&mut self) {
        if let Some(chip) = self.cart.eeprom {
            let data = self.mikey.audin().unwrap_or(true);
            self.wire.pins(chip, &mut self.save, self.counter & 0x80 != 0, self.counter & 2 != 0, data);
        }
    }
    /// Has it at some place in a block.
    pub fn select(&mut self, page: u8, counter: u16) {
        (self.page, self.counter) = (page, counter & 0x7FF);
    }

    fn peek_suzy(&self, a: u16) -> u8 {
        match a & 0xFF {
            0xB0 => {
                let turns = match self.turn { Turn::None => 0, Turn::Right => 1, Turn::Over => 2, Turn::Left => 3 };
                self.pad.joystick(turns, self.suzy.left_handed())
            }
            0xB1 => 6 | self.pad.pause() as u8,
            r @ (0xB2 | 0xB3) => self.from_cart(r as usize & 1),
            _ => self.suzy.peek(a, self.now),
        }
    }
    fn peek_mikey(&self, a: u16) -> u8 {
        let v = self.mikey.peek(a);
        // (What's saved comes back on the pin it was sent on.)
        if a & 0xFF == 0x8B && self.cart.eeprom.is_some() && self.mikey.audin().is_none() { v & !0x10 | (self.wire.level as u8) << 4 } else { v }
    }

    // MARK: For debuggers

    pub fn is_memory(&self, a: u32) -> bool {
        matches!(self.place(a as u16), Place::Ram | Place::Rom | Place::Map)
    }
    pub fn is_rom(&self, a: u32) -> bool {
        self.place(a as u16) == Place::Rom
    }
    /// What's at an address, without anything noticing.
    pub fn peek8(&self, a: u32) -> u8 {
        let a = a as u16;
        match self.place(a) {
            Place::Ram => self.ram[a as usize],
            Place::Rom => self.boot.rom[a as usize & 0x1FF],
            // (The second Lynx's gives some of it back differently.)
            Place::Map => if self.mikey.second { self.map & 15 | 0x70 | !self.map & 0x80 } else { self.map },
            Place::Suzy => self.peek_suzy(a),
            Place::Mikey => self.peek_mikey(a),
        }
    }
    /// Puts a byte in memory, or in the ROM for as long as it's in.
    pub fn poke8(&mut self, a: u32, v: u8) -> bool {
        let a = a as u16;
        match self.place(a) {
            Place::Rom => Arc::make_mut(&mut self.boot).rom[a as usize & 0x1FF] = v,
            _ if a < 0xFC00 => self.ram[a as usize] = v,
            _ => self.put(a, v),
        }
        true
    }

    /// Tells the debugger about an access to something it's watching. Writes come here before they happen.
    #[cold]
    fn watch(&mut self, a: u16, v: u8, write: bool) {
        let a = a as u32;
        for n in 0..self.watches.len() {
            let w = &self.watches[n];
            if (if write { w.write } else { w.read }) && a.wrapping_sub(w.from) < w.length {
                self.seen.push(Seen { id: w.id, address: a, was: self.peek8(a), value: v, write });
            }
        }
    }
}

impl cpu::Bus for Board {
    #[inline(always)]
    fn read(&mut self, a: u16) -> u8 {
        self.following = false;
        let v = self.get(a);
        if !self.watches.is_empty() {
            self.watch(a, v, false);
        }
        v
    }
    #[inline(always)]
    fn write(&mut self, a: u16, v: u8) {
        self.following = false;
        if !self.watches.is_empty() {
            self.watch(a, v, true);
        }
        self.set(a, v);
    }
    #[inline(always)]
    fn idle(&mut self) {
        // (It's really reading what's next, so that's quick too.)
        self.pass(if self.following && self.map & 0x80 == 0 { QUICK } else { CYCLE });
    }
    #[inline(always)]
    fn fetch(&mut self, a: u16) -> u8 {
        if a >= 0xFC00 {
            self.following = false;
            return self.get(a);
        }
        self.pass(if self.following && a & 15 != 0 && self.map & 0x80 == 0 { QUICK } else { CYCLE });
        self.following = true;
        self.ram[a as usize]
    }
    #[inline(always)]
    fn jump(&mut self) {
        self.following = false;
    }
    #[inline(always)]
    fn interrupt(&self) -> bool {
        self.irq
    }
}

impl Sync for Board {
    fn sync(&mut self, s: &mut State) {
        s.bytes(&mut self.ram);
        s.bytes(&mut self.save);
        self.now.sync(s);
        self.map.sync(s);
        self.following.sync(s);
        self.asleep.sync(s);
        self.done.sync(s);
        self.asked.sync(s);
        self.irq.sync(s);
        self.page.sync(s);
        self.counter.sync(s);
        self.wire.sync(s);
        self.pad.sync(s);
        self.suzy.sync(s);
        self.mikey.sync(s);
    }
}
