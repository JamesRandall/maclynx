//! The whole machine.

use crate::board::{Board, HZ};
use crate::cart::{Boot, Cart, Turn};
use crate::cpu::Cpu;
use crate::pads::BUTTONS;
use crate::state::{State, Sync};
use std::sync::Arc;

/// Why the machine stopped running.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stop {
    /// It ran as long as it was asked to.
    Done,
    /// A frame finished.
    Frame,
    /// The debugger stopped it.
    Debugger,
}

/// Which console it is.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Model {
    /// The second, which is the one that suits everything.
    #[default]
    Auto,
    /// The first: one speaker, and nothing in the headphones to tell left from right.
    First,
    Second,
}
pub const MODELS: [(&str, Model); 3] = [("auto", Model::Auto), ("lynx1", Model::First), ("lynx2", Model::Second)];

/// How the console's set up.
#[derive(Clone, Default)]
pub struct Setup {
    pub model: Model,
    /// How to turn its picture, or as the cartridge says.
    pub turn: Option<Turn>,
    /// Someone's own boot ROM, instead of ours.
    pub boot: Option<Arc<Boot>>,
}

pub struct Console {
    pub cpu: Cpu,
    pub board: Board,
    pub setup: Setup,
}

const MAGIC: &[u8; 8] = b"MACLYNX\x01";
/// The magic, what it was running, and its boot ROM.
const HEAD: usize = 16;

impl Console {
    pub fn new(cart: Arc<Cart>, setup: Setup) -> Console {
        let mut c = Console { cpu: Cpu::default(), board: Self::board(&cart, &setup), setup };
        c.start();
        c
    }
    fn board(cart: &Arc<Cart>, s: &Setup) -> Board {
        // (A program that's put straight in memory has no use for one that looks for a cartridge.)
        let boot = s.boot.clone().filter(|_| !cart.is_program()).unwrap_or_else(|| Arc::new(Boot::ours()));
        Board::new(cart.clone(), boot, s.model != Model::First, s.turn.unwrap_or(cart.turn))
    }
    fn start(&mut self) {
        self.cpu = Cpu { bits: self.board.mikey.second, ..Cpu::default() };
        self.cpu.reset(&mut self.board);
    }

    /// Off and on again. Saved games stay, and so do the buttons.
    pub fn power_cycle(&mut self) {
        let mut b = Self::board(&self.board.cart, &self.setup);
        b.save = std::mem::take(&mut self.board.save);
        b.pad = self.board.pad.clone();
        b.mikey.sound.muted = self.board.mikey.sound.muted;
        b.mikey.log_changes = self.board.mikey.log_changes;
        self.board = b;
        self.start();
    }

    /// Starts from the beginning, with memory as it was: for whatever starts it to clear, if it does.
    pub fn reset(&mut self) {
        let ram = std::mem::take(&mut self.board.ram);
        self.power_cycle();
        self.board.ram = ram;
    }

    pub fn seconds(&self) -> f64 {
        self.board.now as f64 / HZ as f64
    }

    // MARK: Running

    /// One instruction, or an interrupt; or some of what Suzy does while the processor's asleep.
    #[inline(always)]
    pub fn step(&mut self) {
        if self.board.asleep {
            self.board.draw();
            if !self.board.asleep {
                self.cpu.notice(&self.board);
            }
            return;
        }
        self.cpu.step(&mut self.board);
        if self.board.asked {
            self.board.asked = false;
            crate::boot::start(&mut self.cpu, &mut self.board);
        }
    }

    /// Runs until `target`, in clocks since it was switched on, or until a frame finishes.
    pub fn run(&mut self, target: u64) -> Stop {
        while self.board.now < target {
            self.step();
            if self.board.mikey.frame_ready {
                self.board.mikey.frame_ready = false;
                return Stop::Frame;
            }
        }
        Stop::Done
    }

    /// Brings everything up to now, so the sound's all there to be taken.
    pub fn settle(&mut self) {
        self.board.settle();
    }
    /// Makes the picture be as it is this moment, for when it's stopped partway down one.
    pub fn compose(&mut self) {
        self.board.settle();
        self.board.mikey.compose();
    }
    pub fn take_audio(&mut self, into: &mut Vec<i16>) {
        into.append(&mut self.board.mikey.sound.output);
    }
    pub fn pc(&self) -> u32 {
        self.cpu.pc as u32
    }

    /// The picture, the right way up: how wide, how high, and its dots.
    pub fn picture(&self) -> (usize, usize, std::borrow::Cow<'_, [u32]>) {
        let f = &self.board.mikey.frame;
        let (w, h) = (f.width, f.height);
        let at = |x: usize, y: usize| f.pixels[y * w + x];
        match self.board.turn {
            Turn::None => (w, h, f.pixels.as_slice().into()),
            Turn::Over => (w, h, f.pixels.iter().rev().copied().collect::<Vec<_>>().into()),
            Turn::Right => (h, w, (0..w * h).map(|i| at(i / h, h - 1 - i % h)).collect::<Vec<_>>().into()),
            Turn::Left => (h, w, (0..w * h).map(|i| at(w - 1 - i / h, i % h)).collect::<Vec<_>>().into()),
        }
    }

    // MARK: Save states

    fn sync(&mut self, s: &mut State) {
        self.cpu.sync(s);
        self.board.sync(s);
    }

    /// Everything but what's on the cartridge.
    pub fn save_state(&mut self) -> Vec<u8> {
        let mut s = State::saver();
        s.bytes(&mut MAGIC.clone());
        let mut ids = [self.board.cart.id, self.board.boot.crc];
        ids.sync(&mut s);
        self.shape().sync(&mut s);
        self.sync(&mut s);
        s.finish()
    }
    /// Which console it is, which a state only fits if it was the same.
    fn shape(&self) -> u8 {
        self.board.mikey.second as u8
    }

    /// Goes back to a saved state. If it can't, the machine's as it was.
    pub fn load_state(&mut self, data: &[u8]) -> Result<(), String> {
        let mut magic = [0u8; 8];
        let mut ids = [0u32; 2];
        let mut shape = 0u8;
        let mut s = State::loader(data);
        s.bytes(&mut magic);
        ids.sync(&mut s);
        shape.sync(&mut s);
        if &magic != MAGIC {
            return Err(if magic[..7] == MAGIC[..7] { "This state is from a different version of MacLynx.".into() } else { "This isn’t a MacLynx state.".into() });
        }
        if ids[0] != self.board.cart.id {
            return Err("This state was saved with a different game.".into());
        }
        if ids[1] != self.board.boot.crc {
            return Err("This state was saved with a different boot ROM.".into());
        }
        if shape != self.shape() {
            return Err("This state was saved with the other model of Lynx.".into());
        }
        let before = self.save_state();
        self.sync(&mut s);
        if !s.complete() {
            let mut b = State::loader(&before[HEAD + 1..]);
            self.sync(&mut b);
            return Err("This state is damaged.".into());
        }
        self.board.mikey.mix();
        Ok(())
    }
}

/// Buttons' names as bits.
pub fn buttons(names: &[&str]) -> Result<u16, String> {
    names.iter().try_fold(0, |v, n| BUTTONS.iter().position(|b| b.eq_ignore_ascii_case(n)).map(|i| v | 1 << i).ok_or(format!("“{n}” isn’t a button. They’re: {}.", BUTTONS.join(", "))))
}
