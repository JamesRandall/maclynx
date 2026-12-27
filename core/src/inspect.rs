//! The machine described as JSON, for the debugger and for agents; and its pictures.

use crate::board::HZ;
use crate::cart::{Boot, Cart, Start};
use crate::console::Console;
use crate::mikey::{rgb, Mikey, CHANNELS, HEIGHT, WIDTH};
use crate::pads::BUTTONS;
use crate::suzy::{self, Drawn, Suzy, TYPES};
use serde_json::{json, Value};

pub fn flags(p: u8) -> String {
    "nv-bdizc".chars().enumerate().map(|(i, c)| if p << i & 0x80 != 0 { c.to_ascii_uppercase() } else { c }).collect()
}

pub fn registers(c: &Console) -> Value {
    let z = &c.cpu;
    let r = |n: &str, v: u32, bits: u32| json!({"name": n, "value": v, "bits": bits});
    json!({
        "pc": c.pc(), "p": z.p, "flags": flags(z.p), "asleep": c.board.asleep, "instructions": z.instructions, "interrupts": z.interrupts,
        "main": [r("A", z.a as u32, 8), r("X", z.x as u32, 8), r("Y", z.y as u32, 8), r("SP", z.s as u32, 8), r("PC", z.pc as u32, 16), r("P", z.p as u32, 8)],
    })
}

/// What each timer's for, if it's always for the same.
const TIMERS: [&str; 8] = ["Lines", "", "Frames", "", "Serial port", "", "", ""];
const STEPS: [&str; 8] = ["1 µs", "2 µs", "4 µs", "8 µs", "16 µs", "32 µs", "64 µs", "Linked"];

fn timers(m: &Mikey) -> Value {
    (0..8).map(|n| {
        let t = &m.timers[n];
        let part = |r: u16| m.peek(0xFD00 + n as u16 * 4 + r);
        json!({
            "timer": n, "name": format!("Timer {n}"), "what": TIMERS[n], "on": t.counting(), "count": part(2), "reload": t.backup, "repeats": t.control & 0x10 != 0, "step": STEPS[t.control as usize & 7],
            "done": part(3) & 8 != 0, "interrupt": t.control & 0x80 != 0, "hz": if t.counting() { m.period(n).map_or(0.0, |p| HZ as f64 / p as f64) } else { 0.0 },
        })
    }).collect()
}

/// How long it is before a channel's shift register's where it was, from there on.
fn round(m: &Mikey, i: usize) -> u32 {
    let mut c = m.channels[i].clone();
    let control = m.timers[i + 8].control & 0x80;
    // (It may have a way to go before it's going round.)
    (0..4096).for_each(|_| c.clock(control));
    let was = c.shift;
    (1..=4096).find(|_| {
        c.clock(control);
        c.shift == was
    }).unwrap_or(4096)
}

fn voices(m: &Mikey) -> Value {
    (0..4).map(|i| {
        let (c, t) = (&m.channels[i], &m.timers[i + 8]);
        let control = t.control;
        let period = m.period(i + 8).filter(|_| t.counting());
        let round = round(m, i);
        let [l, r] = m.volumes(i);
        let kind = if period.is_none() { "direct" } else if round > 64 { "noise" } else if control & 0x20 != 0 { "integrated" } else { "tone" };
        let on = c.volume != 0 && period.is_some() && round > 1;
        let level = if on { (c.volume as i32).abs().min(127) * l.max(r) / 15 } else { 0 };
        json!({
            "voice": i, "name": CHANNELS[i], "kind": kind, "phase": if on { "on" } else { "off" }, "level": level * 1023 / 127, "volume": [l * 127 / 15, r * 127 / 15],
            "hz": period.map_or(0.0, |p| HZ as f64 / p as f64 / if kind == "noise" { 1.0 } else { round as f64 }), "output": c.out, "muted": m.sound.muted >> i & 1 != 0,
            "loudness": c.volume, "feedback": c.taps(control), "shift": c.shift, "integrate": control & 0x20 != 0, "reload": t.backup, "step": STEPS[control as usize & 7],
        })
    }).collect()
}

pub fn hardware(c: &Console) -> Value {
    let b = &c.board;
    let (m, s) = (&b.mikey, &b.suzy);
    let asking = m.asking();
    let list: Vec<Value> = (0..8).map(|n| json!({
        "name": if n == 4 { "Serial port".into() } else { format!("Timer {n}") }, "what": TIMERS[n], "asking": m.pending >> n & 1 != 0, "disabled": m.enabled() >> n & 1 == 0,
    })).collect();
    let modes = s.modes;
    json!({
        "picture": {
            "on": m.display & 1 != 0, "address": m.address, "flipped": m.display & 2 != 0, "colour": m.display & 8 != 0, "line": m.line, "lines": m.lines(), "dot": m.dot(b.now), "row": m.row(), "frame": m.frame_number, "refresh": b.refresh_rate(),
            "turn": b.turn.name(), "colours": (0..16).map(|i| json!({"pen": i, "green": m.greens[i], "blue": m.blue_reds[i] >> 4, "red": m.blue_reds[i] & 15, "rgb": rgb(m.greens[i], m.blue_reds[i])})).collect::<Vec<_>>(),
        },
        "suzy": {
            "busy": s.busy, "allowed": s.allowed, "asleep": b.asleep, "done": b.done, "drawing": s.words[suzy::VIDBAS], "collisions": s.words[suzy::COLLBAS], "colliding": modes & 0x20 == 0, "offset": [s.words[suzy::HOFF] as i16, s.words[suzy::VOFF] as i16],
            "next": s.words[suzy::SCBNEXT], "sprite": s.words[suzy::SCBADR], "result": s.words[suzy::COLLOFF], "sprites": s.list().len(), "total": s.sprites, "stretchesDown": modes & 0x10 != 0, "leftHanded": s.left_handed(),
            "sums": {"busy": s.sums_until > b.now, "signed": modes & 0x80 != 0, "adding": modes & 0x40 != 0, "abcd": long(s, 0xFC52), "np": word(s, 0xFC56), "efgh": long(s, 0xFC60), "jklm": long(s, 0xFC6C)},
        },
        "timers": timers(m),
        "interrupts": {"asking": asking, "enabled": m.enabled(), "pending": m.pending, "list": list},
        "cartridge": {"block": b.page, "offset": b.counter, "address": b.page as usize * b.cart.blocks[0].0 + b.counter as usize, "power": m.data & 2 != 0, "eeprom": b.cart.eeprom.map(|e| e.name())},
        "serial": {"control": m.serial.control, "status": m.peek(0xFD8C), "received": m.serial.received, "baud": m.period(4).filter(|_| m.timers[4].counting()).map_or(0.0, |p| HZ as f64 / p as f64 / 8.0)},
        "memory": {"map": b.map, "suzy": b.map & 1 == 0, "mikey": b.map & 2 == 0, "rom": b.map & 4 == 0, "vectors": b.map & 8 == 0},
        "pads": [{"kind": "pad", "buttons": BUTTONS.iter().enumerate().filter(|(i, _)| b.pad.buttons >> i & 1 != 0).map(|x| *x.1).collect::<Vec<_>>()}],
        "sound": {"voices": voices(m), "stereo": m.second, "silenced": m.silenced, "panning": m.panning},
    })
}
fn word(s: &Suzy, a: u16) -> u32 {
    s.peek(a, 0) as u32 | (s.peek(a + 1, 0) as u32) << 8
}
fn long(s: &Suzy, a: u16) -> u32 {
    word(s, a) | word(s, a + 2) << 16
}

pub fn boot(b: &Boot) -> Value {
    json!({"name": b.name, "ours": b.ours, "crc": format!("{:08x}", b.crc)})
}

pub fn cart(c: &Cart) -> Value {
    let start = match c.start {
        Start::Program { .. } => "program",
        Start::Pages { .. } | Start::Second { .. } => "loader",
        Start::Encrypted => "encrypted",
        Start::Empty => "empty",
    };
    json!({
        "title": c.title, "maker": c.maker, "kind": c.kind(), "size": c.rom.len(), "romSize": c.rom.len(), "header": c.header, "turn": c.turn.name(), "loader": c.loader,
        // What decides whether it can be run with our boot ROM.
        "start": start, "needsBootRom": c.start == Start::Encrypted, "address": if let Start::Program { at, .. } = c.start { json!(at) } else { Value::Null },
        "banks": c.blocks.iter().filter(|b| b.0 > 0).map(|b| json!({"block": b.0, "blocks": 256})).collect::<Vec<_>>(),
        "crc": format!("{:08x}", c.crc), "id": format!("{:08x}", c.id), "eeprom": c.eeprom.map(|e| json!({"name": e.name(), "size": e.size})), "ram": 0x1_0000, "battery": c.eeprom.is_some(),
    })
}

pub fn sprites(c: &Console) -> Value {
    c.board.suzy.list().iter().enumerate().map(|(n, d)| {
        let ([control, how, hit], (h, v)) = (d.control, d.size);
        json!({
            "number": n, "address": d.block, "data": d.data, "x": d.at.0, "y": d.at.1, "scale": [h as f64 / 256.0, v as f64 / 256.0], "stretch": d.stretch as i16 as f64 / 256.0, "tilt": d.tilt as i16 as f64 / 256.0,
            "type": TYPES[control as usize & 7], "bits": (control >> 6) + 1, "flipX": control & 0x20 != 0, "flipY": control & 0x10 != 0, "packed": how & 0x80 == 0, "collides": hit & 0x20 == 0 && !matches!(control & 7, 1 | 5), "collision": hit & 15, "pens": d.pens,
        })
    }).collect()
}

const CLEAR: u32 = 0;
/// Shades for collision numbers, which haven't colours of their own: nothing's dark, and the rest are easy to tell apart.
const NUMBERS: [u32; 16] = [
    0xFF18_1818, 0xFF4B_4BE6, 0xFF3C_B4F5, 0xFF46_E6E6, 0xFF4B_C83C, 0xFFF0_F046, 0xFFE6_8246, 0xFFE6_3CB4, 0xFFFF_8CC8, 0xFFFF_FFFF, 0xFF28_6EAA, 0xFF80_0000, 0xFF00_8080, 0xFFC3_FFAA, 0xFFBE_BEFA, 0xFF80_8080,
];

fn largest(ram: &[u8], l: &[Drawn]) -> (usize, usize) {
    l.iter().fold((8, 8), |(w, h), d| {
        let p = Suzy::unpack(ram, d);
        (w.max(p.2.min(WIDTH)), h.max((p.3.len() / p.2).min(HEIGHT)))
    })
}

/// Pictures of what's in memory: `screen`, `buffer`, `drawing`, `collisions`, `sprites`, `sprite` or `palette`. RGBA, clear where there's nothing.
pub fn picture(c: &Console, what: &str, a: &Value) -> Result<(usize, usize, Vec<u32>), String> {
    let b = &c.board;
    let m = &b.mikey;
    let colour = |i: u8| rgb(m.greens[i as usize & 15], m.blue_reds[i as usize & 15]);
    let number = |k: &str, or: u64| a[k].as_u64().unwrap_or(or) as usize;
    // Memory two dots to a byte, as both chips have it.
    let buffer = |at: usize, w: usize, h: usize, shade: &dyn Fn(u8) -> u32| (w, h, (0..w * h).map(|i| shade(b.ram[(at + i / 2) & 0xFFFF] >> (if i & 1 == 0 { 4 } else { 0 }) & 15)).collect::<Vec<_>>());
    let suzy = &b.suzy;
    Ok(match what {
        "screen" => {
            // (The way the console has it, if that's asked for.)
            if a["turned"] == false {
                let f = &m.frame;
                return Ok((f.width, f.height, f.pixels.clone()));
            }
            let (w, h, px) = c.picture();
            (w, h, px.into_owned())
        }
        "buffer" => buffer(number("address", m.address as u64), number("width", WIDTH as u64).clamp(2, 1024) & !1, number("height", HEIGHT as u64).clamp(1, 1024), &colour),
        "drawing" => buffer(suzy.words[suzy::VIDBAS] as usize, WIDTH, HEIGHT, &colour),
        "collisions" => buffer(suzy.words[suzy::COLLBAS] as usize, WIDTH, HEIGHT, &|v| NUMBERS[v as usize]),
        "palette" => (16, 1, (0..16).map(colour).collect()),
        "sprite" => {
            let n = number("number", 0);
            let d = suzy.list().get(n).ok_or(format!("There’s no sprite {n}: there were {} in the last picture.", suzy.list().len()))?;
            let (_, _, w, px) = Suzy::unpack(&b.ram, d);
            (w, px.len() / w, px.iter().map(|p| p.map_or(CLEAR, colour)).collect())
        }
        // All of them, each in as much room as the largest takes. (With a great many, that's the first of them.)
        "sprites" => {
            let list = &suzy.list()[..suzy.list().len().min(number("max", 256).clamp(1, 1024))];
            let (w, h) = largest(&b.ram, list);
            let columns = number("columns", (512 / (w + 1)).max(1) as u64).clamp(1, 64);
            let (wide, high) = (columns * (w + 1), list.len().div_ceil(columns).max(1) * (h + 1));
            let mut out = vec![CLEAR; wide * high];
            for (n, d) in list.iter().enumerate() {
                let (_, _, pw, px) = Suzy::unpack(&b.ram, d);
                for (i, p) in px.iter().enumerate().filter(|(i, _)| i % pw < w && i / pw < h) {
                    out[(n / columns * (h + 1) + i / pw) * wide + n % columns * (w + 1) + i % pw] = p.map_or(CLEAR, colour);
                }
            }
            (wide, high, out)
        }
        _ => return Err(format!("There’s no picture of “{what}”: it’s screen, buffer, drawing, collisions, sprites, sprite or palette.")),
    })
}

/// How the debugger writes an address.
pub fn written(a: u32) -> String {
    format!("${a:04X}")
}
