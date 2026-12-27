//! The 65SC02's instructions: what each is called and how it finds what it works on.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Implied,
    Accumulator,
    Immediate,
    Zero,
    ZeroX,
    ZeroY,
    /// (zp)
    Indirect,
    /// (zp,X)
    IndirectX,
    /// (zp),Y
    IndirectY,
    Absolute,
    AbsoluteX,
    AbsoluteY,
    /// (abs), and (abs,X): only for JMP.
    Jump,
    JumpX,
    Relative,
    /// A bit of a zero page byte, and where to go: BBR and BBS.
    BitRelative,
}
use Mode::*;

impl Mode {
    /// Bytes after the opcode.
    pub fn size(self) -> u32 {
        match self {
            Implied | Accumulator => 0,
            Immediate | Zero | ZeroX | ZeroY | Indirect | IndirectX | IndirectY | Relative => 1,
            Absolute | AbsoluteX | AbsoluteY | Jump | JumpX | BitRelative => 2,
        }
    }
}

const NAMES: &str = "\
brk ora - - tsb ora asl rmb0 php ora asl - tsb ora asl bbr0 bpl ora ora - trb ora asl rmb1 clc ora inc - trb ora asl bbr1 \
jsr and - - bit and rol rmb2 plp and rol - bit and rol bbr2 bmi and and - bit and rol rmb3 sec and dec - bit and rol bbr3 \
rti eor - - - eor lsr rmb4 pha eor lsr - jmp eor lsr bbr4 bvc eor eor - - eor lsr rmb5 cli eor phy - - eor lsr bbr5 \
rts adc - - stz adc ror rmb6 pla adc ror - jmp adc ror bbr6 bvs adc adc - stz adc ror rmb7 sei adc ply - jmp adc ror bbr7 \
bra sta - - sty sta stx smb0 dey bit txa - sty sta stx bbs0 bcc sta sta - sty sta stx smb1 tya sta txs - stz sta stz bbs1 \
ldy lda ldx - ldy lda ldx smb2 tay lda tax - ldy lda ldx bbs2 bcs lda lda - ldy lda ldx smb3 clv lda tsx - ldy lda ldx bbs3 \
cpy cmp - - cpy cmp dec smb4 iny cmp dex - cpy cmp dec bbs4 bne cmp cmp - - cmp dec smb5 cld cmp phx - - cmp dec bbs5 \
cpx sbc - - cpx sbc inc smb6 inx sbc nop - cpx sbc inc bbs6 beq sbc sbc - - sbc inc smb7 sed sbc plx - - sbc inc bbs7";

/// Its name; or nothing, for one that isn't an instruction. (They all do
/// nothing.) `bits` is whether it's the second Lynx's processor.
pub fn name(op: u8, bits: bool) -> &'static str {
    static T: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    match T.get_or_init(|| NAMES.split(' ').collect())[op as usize] {
        "-" => "",
        _ if op & 7 == 7 && !bits => "",
        n => n,
    }
}

pub const fn mode(op: u8, bits: bool) -> Mode {
    match op {
        0x80 => return Relative,
        0xA0 | 0xA2 | 0xC0 | 0xE0 => return Immediate,
        // (These do nothing, but have more bytes that they do it with.)
        0x02 | 0x22 | 0x42 | 0x62 | 0x82 | 0xC2 | 0xE2 | 0x44 | 0x54 | 0xD4 | 0xF4 => return Immediate,
        0x5C | 0xDC | 0xFC => return Absolute,
        0x00 => return Implied,
        0x20 => return Absolute,
        0x14 | 0x64 => return Zero,
        0x1C | 0x9C => return Absolute,
        0x6C => return Jump,
        0x7C => return JumpX,
        0x96 | 0xB6 => return ZeroY,
        0xBE => return AbsoluteY,
        0x0A | 0x1A | 0x2A | 0x3A | 0x4A | 0x6A => return Accumulator,
        _ => {}
    }
    let odd = op >> 4 & 1 != 0;
    match op & 15 {
        0 if odd => Relative,
        1 => if odd { IndirectY } else { IndirectX },
        2 if odd => Indirect,
        4..=6 => if odd { ZeroX } else { Zero },
        7 if bits => Zero,
        9 => if odd { AbsoluteY } else { Immediate },
        12..=14 => if odd { AbsoluteX } else { Absolute },
        15 if bits => BitRelative,
        _ => Implied,
    }
}
