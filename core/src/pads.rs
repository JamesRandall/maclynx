//! The buttons.

use crate::sync_fields;

/// In the order of the bits in `Pad::buttons`.
pub const BUTTONS: [&str; 9] = ["up", "right", "down", "left", "a", "b", "option1", "option2", "pause"];
pub const UP: u16 = 1;
pub const RIGHT: u16 = 2;
pub const DOWN: u16 = 4;
pub const LEFT: u16 = 8;
pub const PAUSE: u16 = 0x100;

#[derive(Clone, Default)]
pub struct Pad {
    /// What's held, with the console the way up that its picture's shown.
    pub buttons: u16,
}
sync_fields!(Pad { buttons });

impl Pad {
    /// As the console has them: `turns` is how many quarters of the way round its picture's been turned to be the right way up,
    /// which is how far round the pad is too. Left-handed ones have the directions the other way.
    pub fn joystick(&self, turns: u32, left_handed: bool) -> u8 {
        // Clockwise from up, so what was up before the picture was turned clockwise is on the left.
        let way = (self.buttons & 15) as u32;
        let turns = (4 - turns + if left_handed { 2 } else { 0 }) % 4;
        let way = (way << turns | way >> (4 - turns)) & 15;
        let bit = |b: u32, to: u8| if way >> b & 1 != 0 { to } else { 0 };
        let mut v = bit(0, 0x80) | bit(1, 0x10) | bit(2, 0x40) | bit(3, 0x20);
        // A, B, and the two options.
        for (i, to) in [1, 2, 8, 4].into_iter().enumerate() {
            v |= if self.buttons >> (4 + i) & 1 != 0 { to } else { 0 };
        }
        v
    }
    pub fn pause(&self) -> bool {
        self.buttons & PAUSE != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_way_up() {
        let p = |b| Pad { buttons: b };
        assert_eq!([UP, RIGHT, DOWN, LEFT].map(|b| p(b).joystick(0, false)), [0x80, 0x10, 0x40, 0x20]);
        assert_eq!((p(0x10).joystick(0, false), p(0x20).joystick(1, true), p(0x40).joystick(0, false), p(0x80).joystick(0, false)), (1, 2, 8, 4));
        // With the picture turned clockwise, its top was the left; and with it turned the other way, the right.
        assert_eq!((p(UP).joystick(1, false), p(UP).joystick(3, false), p(LEFT).joystick(1, false)), (0x20, 0x10, 0x40));
        // Upside down and left-handed come to the same as neither.
        assert_eq!([UP, RIGHT, DOWN, LEFT].map(|b| p(b).joystick(2, true)), [0x80, 0x10, 0x40, 0x20]);
    }
}
