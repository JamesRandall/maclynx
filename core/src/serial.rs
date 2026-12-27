//! The serial port that ComLynx's cable goes in. There's nobody at the other
//! end of it; but it's one wire, so everything that's sent comes back.

use crate::sync_fields;

const READY: u8 = 0x80;
const RECEIVED: u8 = 0x40;
const EMPTY: u8 = 0x20;
const OVERRUN: u8 = 8;
const FRAME: u8 = 4;
const BREAK: u8 = 2;

#[derive(Clone)]
pub struct Serial {
    pub control: u8,
    pub status: u8,
    pub received: u8,
    /// What's to go next, once there's something.
    waiting: Option<u8>,
    /// It's seen there's something, and will start on it next time.
    ready: bool,
    sending: u8,
    /// Bits of what it's sending still to go.
    left: u8,
    /// Timer 4 goes round eight times for each bit.
    eighths: u8,
    /// How long the line's been held down for.
    down: u8,
}
sync_fields!(Serial { control, status, received, waiting, ready, sending, left, eighths, down });

impl Default for Serial {
    fn default() -> Self {
        Serial { control: 0, status: READY | EMPTY, received: 0, waiting: None, ready: false, sending: 0, left: 0, eighths: 0, down: 0 }
    }
}

impl Serial {
    /// Timer 4 has gone round.
    pub fn clock(&mut self) {
        self.eighths = (self.eighths + 1) & 7;
        if self.eighths != 0 {
            return;
        }
        if self.control & 2 != 0 {
            self.down = (self.down + 1).min(24);
            if self.down == 24 {
                self.status |= BREAK | FRAME;
            }
        } else {
            self.down = 0;
            self.status &= !BREAK;
        }
        if self.left > 0 {
            self.left -= 1;
            if self.left == 1 && self.control & 2 == 0 {
                self.receive();
            }
            if self.left == 0 {
                match self.waiting {
                    Some(_) => self.load(),
                    None => self.status |= EMPTY,
                }
            }
        } else if self.waiting.is_some() {
            if self.ready {
                self.load();
            }
            self.ready = !self.ready;
        }
    }
    fn load(&mut self) {
        if let Some(v) = self.waiting.take() {
            self.sending = v;
            self.left = 11;
            self.status |= READY;
        }
    }
    fn receive(&mut self) {
        if self.status & RECEIVED != 0 {
            self.status |= OVERRUN;
        }
        self.received = self.sending;
        // The ninth bit makes the number of ones even or odd, or is just as it was set.
        let odd = self.sending.count_ones() as u8 & 1;
        let ninth = if self.control & 0x10 != 0 { odd ^ !self.control & 1 } else { self.control & 1 };
        self.status = self.status & !1 | RECEIVED | ninth;
    }

    /// Whether it wants an interrupt: for as long as there's a reason to.
    pub fn asking(&self) -> bool {
        self.control & self.status & (READY | RECEIVED) != 0
    }
    pub fn write_control(&mut self, v: u8) {
        self.control = v & !8;
        if v & 8 != 0 {
            self.status &= !(OVERRUN | FRAME | 0x10);
        }
    }
    pub fn write(&mut self, v: u8) {
        self.waiting = Some(v);
        self.status &= !(READY | EMPTY);
    }
    pub fn read(&mut self) -> u8 {
        self.status &= !RECEIVED;
        self.received
    }
}
