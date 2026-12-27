//! What there is to run: cartridges, and programs that go straight into
//! memory, in whatever files of them come wrapped in.

use crate::sync_fields;
use std::io::Read;
use std::path::Path;

/// Which way up the console's held, by how its picture has to be turned to be the right way up.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Turn {
    #[default]
    None,
    /// Clockwise.
    Right,
    Left,
    Over,
}
pub const TURNS: [(&str, Turn); 4] = [("none", Turn::None), ("right", Turn::Right), ("left", Turn::Left), ("over", Turn::Over)];
impl Turn {
    pub fn name(self) -> &'static str {
        TURNS.iter().find(|t| t.1 == self).unwrap().0
    }
    pub fn upright(self) -> bool {
        matches!(self, Turn::Left | Turn::Right)
    }
}

/// How a cartridge gets going when the boot ROM's ours, which doesn't undo encryption.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Start {
    /// It isn't a cartridge: it's put in memory at the first, as far as it goes, and started at the second.
    Program { at: u16, from: u16 },
    /// One of the loaders that homebrew's built with, which is encrypted, but whose source is published: so what it does
    /// can just be done. This one reads so many 256s from the cartridge, with so many of them in each of its blocks.
    Pages { per_block: u8 },
    /// And this one reads a second loader to an address, and leaves the cartridge's pins like that.
    Second { to: u16, bytes: u8, pins: u8, direction: u8 },
    /// It starts with something encrypted that only Atari's boot ROM can undo.
    Encrypted,
    /// There's nothing in.
    Empty,
}

/// Loaders whose source is published, by the CRC of the 52 bytes they are when they're encrypted: from new_bll's
/// micro_loader.s (Apache 2.0), and the versions of cc65's bootldr.s there have been (zlib).
const LOADERS: [(u32, &str, Start); 6] = [
    (0x4323_369D, "new_bll’s micro loader", Start::Pages { per_block: 4 }),
    (0xAEE4_06C8, "new_bll’s micro loader, for 512K", Start::Pages { per_block: 8 }),
    (0xF89C_DCB4, "cc65’s loader", Start::Second { to: 0xFB68, bytes: 0x97, pins: 0x0B, direction: 0x1A }),
    (0x1FE8_32F6, "cc65’s loader, of 2012 to 2022", Start::Second { to: 0xFB68, bytes: 0x97, pins: 8, direction: 3 }),
    (0xF784_7D74, "cc65’s loader, of 2012", Start::Second { to: 0xF000, bytes: 0x97, pins: 8, direction: 3 }),
    (0x8C18_5218, "cc65’s loader, of 2011", Start::Second { to: 0xF000, bytes: 0xAB, pins: 8, direction: 3 }),
];
/// How long each of those is, in the cartridge.
pub const LOADER: usize = 52;

#[derive(Clone)]
pub struct Cart {
    /// Everything on the cartridge, without the header the file has; or the program.
    pub rom: Vec<u8>,
    pub title: String,
    pub maker: String,
    /// It had a header.
    pub header: bool,
    /// How big a block is in each of the two banks, and the two more there are if a pin's used to choose; and where each bank starts.
    pub blocks: [(usize, usize); 4],
    pub turn: Turn,
    pub eeprom: Option<Eeprom>,
    pub start: Start,
    /// What starts it, if that's something that's known.
    pub loader: &'static str,
    pub crc: u32,
    /// A number that's different for everything there is to run.
    pub id: u32,
}

const BIGGEST: usize = 4 << 20;
const HEADER: usize = 64;

pub fn crc(b: &[u8]) -> u32 {
    let mut c = flate2::Crc::new();
    c.update(b);
    c.sum()
}
fn name(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}
/// How big a cartridge's blocks are, if there are 256 of them.
fn block(size: usize) -> usize {
    (size.div_ceil(256)).next_power_of_two().clamp(512, 2048)
}

impl Cart {
    pub fn open(path: &Path) -> Result<Cart, String> {
        let b = std::fs::read(path).map_err(|e| format!("“{}” can’t be read: {e}.", name(path)))?;
        let mut c = Cart::new(&b)?;
        if c.title.is_empty() {
            c.title = title(&name(path));
        }
        Ok(c)
    }

    /// Nothing at all.
    pub fn empty() -> Cart {
        Cart { rom: vec![], title: String::new(), maker: String::new(), header: false, blocks: [(0, 0); 4], turn: Turn::None, eeprom: None, start: Start::Empty, loader: "", crc: 0, id: 0 }
    }
    /// Something that goes straight into memory.
    pub fn program(bytes: Vec<u8>, at: u16, from: u16) -> Cart {
        let sum = crc(&bytes);
        Cart { rom: bytes, start: Start::Program { at, from }, crc: sum, id: sum ^ at as u32, ..Cart::empty() }
    }

    /// From a file's bytes: a cartridge or a program, or a ZIP or gzip with one in.
    pub fn new(b: &[u8]) -> Result<Cart, String> {
        let (b, _) = unwrap(b)?;
        if b.starts_with(b"LYNX") && b.len() > HEADER {
            return Cart::headed(&b);
        }
        // What BLL and cc65 make to be put in memory: a branch that never goes, then where, how much, and a name.
        if b.len() > 10 && b[0] == 0x80 && b[1] == 8 && &b[6..10] == b"BS93" {
            let word = |i: usize| (b[i] as usize) << 8 | b[i + 1] as usize;
            let (at, end) = (word(2), word(4));
            // (How long it says it is counts the ten bytes that say so; which some leave out.)
            let end = if end > 10 && end <= b.len() { end } else { b.len() };
            let end = end.min(10 + 0x1_0000 - at);
            let mut c = Cart::program(b[10..end].to_vec(), at as u16, at as u16);
            (c.crc, c.id) = (crc(&b), crc(&b));
            return Ok(c);
        }
        Cart::bare(&b)
    }

    fn headed(b: &[u8]) -> Result<Cart, String> {
        let word = |i: usize| b[i] as usize | (b[i + 1] as usize) << 8;
        let text = |from: usize, n: usize| b[from..from + n].iter().take_while(|c| **c != 0).map(|c| if (32..127).contains(c) { *c as char } else { ' ' }).collect::<String>().trim().to_string();
        let rom = b[HEADER..].to_vec();
        if rom.len() > BIGGEST {
            return Err("It’s too big to be a Lynx cartridge.".into());
        }
        let (mut first, second) = (word(4), word(6));
        if first == 0 || !first.is_power_of_two() || first > 2048 {
            first = block(rom.len());
        }
        let second = if second.is_power_of_two() && second <= 2048 { second } else { 0 };
        let more = b[59] & 1 != 0;
        let mut at = 0;
        let mut blocks = [(0, 0); 4];
        for (i, size) in [first, second, first, second].into_iter().enumerate() {
            if (i < 2 || more) && size > 0 {
                blocks[i] = (size, at);
                at += size * 256;
            }
        }
        let sum = crc(&rom);
        let (start, loader) = starts(&rom);
        // (The header says which way the console's turned; the picture goes the other.)
        let turn = match b[58] { 1 => Turn::Right, 2 => Turn::Left, _ => Turn::None };
        Ok(Cart { title: text(10, 32), maker: text(42, 16), header: true, blocks, turn, eeprom: Eeprom::from_header(b[60]), start, loader, crc: sum, id: sum, rom })
    }

    /// One without a header has to look like one.
    fn bare(b: &[u8]) -> Result<Cart, String> {
        let (start, loader) = starts(b);
        let records = 256 - b.first().copied().unwrap_or(0) as usize;
        let whole = b.len() >= 0x1_0000 && b.len().is_power_of_two() && b.len() <= 0x8_0000;
        if loader.is_empty() && !(whole && (1..=5).contains(&records)) {
            return Err("It doesn’t look like anything for a Lynx: there’s no header, and it doesn’t start as a cartridge does.".into());
        }
        // (What new_bll's loader reads says how big it thinks the blocks are.)
        let size = match start { Start::Pages { per_block } => per_block as usize * 256, _ => block(b.len()) };
        let sum = crc(b);
        Ok(Cart { rom: b.to_vec(), blocks: [(size, 0), (0, 0), (0, 0), (0, 0)], start, loader, crc: sum, id: sum, ..Cart::empty() })
    }

    pub fn is_program(&self) -> bool {
        matches!(self.start, Start::Program { .. })
    }
    /// A byte from one of its banks.
    #[inline(always)]
    pub fn read(&self, bank: usize, page: u8, counter: u16) -> u8 {
        let (size, start) = self.blocks[bank];
        if size == 0 { 0xFF } else { self.rom.get(start + page as usize * size + (counter as usize & (size - 1))).copied().unwrap_or(0xFF) }
    }
    pub fn kind(&self) -> &'static str {
        match self.start {
            Start::Empty => "Nothing",
            Start::Program { .. } => "Program",
            _ => "Cartridge",
        }
    }
}

fn starts(rom: &[u8]) -> (Start, &'static str) {
    rom.get(..LOADER).and_then(|b| LOADERS.iter().find(|l| l.0 == crc(b))).map_or((Start::Encrypted, ""), |l| (l.2, l.1))
}

/// A boot ROM: what the console does before there's a cartridge to speak of.
#[derive(Clone)]
pub struct Boot {
    pub rom: Vec<u8>,
    pub name: String,
    pub crc: u32,
    /// It's the one that comes with MacLynx.
    pub ours: bool,
}
impl Boot {
    pub const SIZE: usize = 512;
    pub fn ours() -> Boot {
        let rom = crate::boot::rom().to_vec();
        Boot { crc: crc(&rom), rom, name: "MacLynx’s own".into(), ours: true }
    }
    pub fn open(path: &Path) -> Result<Boot, String> {
        let b = std::fs::read(path).map_err(|e| format!("“{}” can’t be read: {e}.", name(path)))?;
        Boot::new(&b).map_err(|_| format!("“{}” isn’t a Lynx’s boot ROM: they’re 512 bytes long.", name(path)))
    }
    pub fn new(b: &[u8]) -> Result<Boot, String> {
        let (b, _) = unwrap(b)?;
        // It has to say to start somewhere in itself.
        if b.len() != Boot::SIZE || b[0x1FD] < 0xFE {
            return Err("It isn’t a Lynx’s boot ROM.".into());
        }
        let sum = crc(&b);
        Ok(Boot { name: if sum == 0x0D97_3C9D { "Atari’s".into() } else { "One that isn’t on the list".into() }, rom: b.into_owned(), crc: sum, ours: false })
    }
}

/// What a cartridge can keep saved games in: a chip that's talked to a bit at a time.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Eeprom {
    /// How many bytes it holds.
    pub size: usize,
    /// Its addresses are of bytes, not of pairs of them.
    pub bytes: bool,
}
const CHIPS: [(&str, usize); 5] = [("93C46", 128), ("93C56", 256), ("93C66", 512), ("93C76", 1024), ("93C86", 2048)];
impl Eeprom {
    fn from_header(v: u8) -> Option<Eeprom> {
        CHIPS.get((v as usize & 7).wrapping_sub(1)).map(|c| Eeprom { size: c.1, bytes: v & 0x80 != 0 })
    }
    pub fn named(n: &str) -> Option<Eeprom> {
        CHIPS.iter().find(|c| c.0.eq_ignore_ascii_case(n)).map(|c| Eeprom { size: c.1, bytes: false })
    }
    pub fn name(self) -> &'static str {
        CHIPS.iter().find(|c| c.1 == self.size).map_or("", |c| c.0)
    }
    /// Bits in an address: the odd-sized ones have as many as the next up.
    fn address(self) -> u8 {
        (match self.size { 128 => 6, 256 | 512 => 8, _ => 10 }) + self.bytes as u8
    }
}

/// How it's getting on with what it's being told.
#[derive(Clone, Default)]
pub struct Wire {
    selected: bool,
    clock: bool,
    /// The bits of the command so far, after the one that starts it, and how many.
    command: u32,
    bits: u8,
    started: bool,
    /// Bits going out, and how many have.
    out: u16,
    sent: u8,
    sending: bool,
    pub level: bool,
    can_write: bool,
}
sync_fields!(Wire { selected, clock, command, bits, started, out, sent, sending, level, can_write });

impl Wire {
    /// Its pins, whenever one of them might have changed. Gives whether anything was saved.
    pub fn pins(&mut self, chip: Eeprom, memory: &mut [u8], select: bool, clock: bool, data: bool) -> bool {
        let rising = clock && !self.clock;
        self.clock = clock;
        if !select {
            *self = Wire { clock, can_write: self.can_write, level: true, ..Default::default() };
            return false;
        }
        self.selected = true;
        if !rising {
            return false;
        }
        let width = if chip.bytes { 8 } else { 16 };
        if self.sending {
            // (After the last it goes on to the next address.)
            self.level = self.out >> (width - 1 - self.sent) & 1 != 0;
            self.sent += 1;
            if self.sent == width {
                self.command = self.command.wrapping_add(1);
                (self.out, self.sent) = (self.word(chip, memory), 0);
            }
            return false;
        }
        if !self.started {
            self.started = data;
            return false;
        }
        let length = 2 + chip.address();
        if self.bits >= length + width {
            return false;
        }
        self.command = self.command << 1 | data as u32;
        self.bits += 1;
        if self.bits == length {
            let address = self.command & ((1 << chip.address()) - 1);
            match (self.command >> chip.address(), address >> (chip.address() - 2)) {
                (2, _) => {
                    self.out = self.word(chip, memory);
                    (self.sending, self.sent, self.level) = (true, 0, false);
                    return false;
                }
                (3, _) => return self.put(chip, memory, Some(address), 0xFFFF),
                (0, 0) => self.can_write = false,
                (0, 3) => self.can_write = true,
                (0, 2) => return self.put(chip, memory, None, 0xFFFF),
                _ => return false,
            }
            self.bits = length + width;
        } else if self.bits == length + width {
            let c = self.command >> width;
            let address = c & ((1 << chip.address()) - 1);
            let all = c >> chip.address() == 0;
            return self.put(chip, memory, (!all).then_some(address), self.command as u16);
        }
        false
    }
    fn word(&self, chip: Eeprom, memory: &[u8]) -> u16 {
        let a = self.command as usize & ((1 << chip.address()) - 1);
        if chip.bytes { memory[a % memory.len()] as u16 } else { u16::from_le_bytes([memory[a * 2 % memory.len()], memory[(a * 2 + 1) % memory.len()]]) }
    }
    fn put(&mut self, chip: Eeprom, memory: &mut [u8], address: Option<u32>, v: u16) -> bool {
        self.bits = 99;
        self.level = true;
        if !self.can_write {
            return false;
        }
        let n = memory.len();
        match address {
            None => (0..n).for_each(|i| memory[i] = if chip.bytes { v as u8 } else { v.to_le_bytes()[i & 1] }),
            Some(a) if chip.bytes => memory[a as usize % n] = v as u8,
            Some(a) => {
                let a = a as usize * 2 % n;
                memory[a..a + 2].copy_from_slice(&v.to_le_bytes());
            }
        }
        true
    }
}

/// What a file's called, without its extension.
fn title(n: &str) -> String {
    n.rsplit_once('.').map_or(n, |x| x.0).trim().to_string()
}
fn ends(n: &str, with: &[&str]) -> bool {
    let l = n.to_lowercase();
    with.iter().any(|e| l.ends_with(e))
}
/// Whether a file's name is one a program for the Lynx might have.
pub fn is_rom_name(n: &str) -> bool {
    ends(n, &[".lnx", ".lyx", ".o", ".com", ".bin", ".rom"])
}

/// What was in a file, and what that was called.
fn unwrap(b: &[u8]) -> Result<(std::borrow::Cow<'_, [u8]>, String), String> {
    if b.starts_with(&[0x1F, 0x8B]) {
        let mut out = vec![];
        flate2::read::GzDecoder::new(b).take(BIGGEST as u64 + 1024).read_to_end(&mut out).map_err(|_| "It’s compressed, but damaged.")?;
        return Ok((out.into(), String::new()));
    }
    if b.starts_with(b"PK\x03\x04") {
        return unzip(b).map(|x| (x.0.into(), x.1));
    }
    if b.starts_with(b"7z\xBC\xAF") {
        return Err("It’s a 7-Zip archive: take the ROM out of it first.".into());
    }
    Ok((b.into(), String::new()))
}

/// The ROM in a ZIP: the first file that's called one, or else the biggest.
fn unzip(b: &[u8]) -> Result<(Vec<u8>, String), String> {
    let bad = || "The ZIP’s damaged.".to_string();
    let le = |at: usize, n: usize| b.get(at..at + n).map(|b| b.iter().rev().fold(0usize, |v, b| v << 8 | *b as usize)).ok_or_else(bad);
    let end = (0..=b.len().saturating_sub(22)).rev().take(70_000).find(|i| b[*i..].starts_with(b"PK\x05\x06")).ok_or_else(bad)?;
    let (n, mut at) = (le(end + 10, 2)?, le(end + 16, 4)?);
    let mut best: Option<(bool, usize, usize, usize, usize, String)> = None;
    for _ in 0..n {
        if b.get(at..at + 4) != Some(b"PK\x01\x02") {
            return Err(bad());
        }
        let (method, packed, size, name, local) = (le(at + 10, 2)?, le(at + 20, 4)?, le(at + 24, 4)?, le(at + 28, 2)?, le(at + 42, 4)?);
        let text = String::from_utf8_lossy(b.get(at + 46..at + 46 + name).ok_or_else(bad)?).to_string();
        at += 46 + name + le(at + 30, 2)? + le(at + 32, 2)?;
        let is = is_rom_name(&text);
        if !text.ends_with('/') && best.as_ref().is_none_or(|x| (is, size) > (x.0, x.2)) {
            best = Some((is, packed, size, method, local, text));
        }
    }
    let (_, packed, size, method, local, text) = best.ok_or("There’s nothing in the ZIP.")?;
    let from = local + 30 + le(local + 26, 2)? + le(local + 28, 2)?;
    let d = b.get(from..from + packed).ok_or_else(bad)?;
    match method {
        0 => Ok((d.to_vec(), text)),
        8 => {
            let mut v = vec![];
            flate2::read::DeflateDecoder::new(d).take(size.min(BIGGEST + 1024) as u64).read_to_end(&mut v).map_err(|_| bad())?;
            Ok((v, text))
        }
        _ => Err("The ZIP’s compressed in a way that isn’t supported.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headed(rom: &[u8], rotation: u8, eeprom: u8) -> Vec<u8> {
        let mut h = b"LYNX\x00\x02\x00\x00\x01\x00".to_vec();
        h.extend(b"A Game");
        h.resize(58, 0);
        h.extend([rotation, 0, eeprom, 0, 0, 0]);
        h.extend(rom);
        h
    }

    #[test]
    fn wrappings() {
        let rom: Vec<u8> = (0..0x2_0000u32).map(|i| if i == 0 { 0xFB } else { (i >> 9) as u8 }).collect();
        let c = Cart::new(&headed(&rom, 1, 1)).unwrap();
        assert_eq!((c.title.as_str(), c.turn, c.blocks[0], c.start), ("A Game", Turn::Right, (512, 0), Start::Encrypted));
        assert_eq!(c.eeprom.unwrap().name(), "93C46");
        assert_eq!((c.read(0, 0x55, 3), c.read(0, 0x55, 0x203), c.read(1, 0, 0)), (0x55, 0x55, 0xFF));
        // Without its header it's the same one.
        assert_eq!(Cart::new(&rom).unwrap().id, c.id);
        assert!(Cart::new(&rom[..0x1_0001]).is_err());
        assert!(Cart::new(b"hello").is_err());
        let p = Cart::new(b"\x80\x08\x02\x00\x00\x0DBS93\x01\x02\x03").unwrap();
        assert_eq!((p.start, p.rom.as_slice()), (Start::Program { at: 0x200, from: 0x200 }, &[1u8, 2, 3][..]));
        use std::io::Write;
        let mut z = flate2::write::GzEncoder::new(vec![], flate2::Compression::fast());
        z.write_all(&rom).unwrap();
        assert_eq!(Cart::new(&z.finish().unwrap()).unwrap().id, c.id);
    }

    /// The other side of the wire, as a program would be.
    #[test]
    fn eeproms() {
        for (chip, value) in [(Eeprom { size: 128, bytes: false }, 0xBEEF), (Eeprom { size: 1024, bytes: true }, 0x5A)] {
            let (mut w, mut m) = (Wire::default(), vec![0xFF; chip.size]);
            let (address, width) = (chip.address() as u32, if chip.bytes { 8 } else { 16 });
            let send = |w: &mut Wire, m: &mut Vec<u8>, v: u32, n: u32| (0..n).rev().fold(false, |s, i| {
                let on = v >> i & 1 != 0;
                w.pins(chip, m, true, false, on);
                s | w.pins(chip, m, true, true, on)
            });
            let end = |w: &mut Wire, m: &mut Vec<u8>| w.pins(chip, m, false, false, false);
            // Nothing's written until it's been told it can be.
            assert!(!send(&mut w, &mut m, (5 << address | 9) << width | value, 3 + address + width));
            end(&mut w, &mut m);
            send(&mut w, &mut m, 4 << address | 3 << (address - 2), 3 + address);
            end(&mut w, &mut m);
            assert!(send(&mut w, &mut m, (5 << address | 9) << width | value, 3 + address + width));
            assert!(w.level, "ready");
            end(&mut w, &mut m);
            assert!(!send(&mut w, &mut m, 6 << address | 9, 3 + address));
            assert!(!w.level, "a nothing before what’s read");
            let got = (0..width).fold(0, |v, _| {
                w.pins(chip, &mut m, true, false, true);
                w.pins(chip, &mut m, true, true, true);
                v << 1 | w.level as u32
            });
            assert_eq!(got, value);
        }
    }
}
