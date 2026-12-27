//! What a lot of programs have on the screen, on one sheet: `sheet FRAMES OUT.png COLUMNS FILE…`.
//! Source is assembled. BOOT is a boot ROM to use, and HOLD some buttons to press, as `a@200,left@300`.

use lynx_core::{asm, cart::{Boot, Cart}, console::buttons, expr::Nothing, png, Console, Setup, Stop};
use std::path::Path;
use std::sync::Arc;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (n, columns): (u64, usize) = (a[0].parse().unwrap(), a[2].parse().unwrap());
    let boot = std::env::var("BOOT").ok().map(|p| Arc::new(Boot::open(Path::new(&p)).unwrap()));
    let held = std::env::var("HOLD").unwrap_or_default();
    let held: Vec<(u64, u16)> = held.split(',').filter_map(|x| x.split_once('@')).map(|(b, f)| (f.parse().unwrap(), buttons(&[b]).unwrap())).collect();
    let (w, h) = (320, 204);
    let rows = a[3..].len().div_ceil(columns);
    let mut out = vec![0xFF60_6060u32; columns * (w + 8) * rows * (h + 8)];
    for (i, p) in a[3..].iter().enumerate() {
        let path = Path::new(p);
        let cart = if p.ends_with(".asm") { asm::assemble_file(path, &Nothing).map(|p| p.cart()) } else { Cart::open(path) };
        let cart = match cart {
            Ok(c) => c,
            Err(e) => {
                println!("{i}: {p}: {e}");
                continue;
            }
        };
        let start = cart.start;
        let mut c = Console::new(Arc::new(cart), Setup { boot: boot.clone(), ..Default::default() });
        let mut loudest = 0;
        let mut seen = std::collections::HashSet::new();
        for f in 0..n {
            c.board.pad.buttons = held.iter().filter(|h| (h.0..h.0 + 6).contains(&f)).fold(0, |v, h| v | h.1);
            while c.run(u64::MAX) != Stop::Frame {}
            c.settle();
            loudest = c.board.mikey.sound.output.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0).max(loudest);
            c.board.mikey.sound.output.clear();
            seen.insert(lynx_core::cart::crc(&c.board.mikey.frame.pixels.iter().flat_map(|p| p.to_le_bytes()).collect::<Vec<_>>()));
        }
        println!("{i}: {p}: {start:?}, {} different pictures, {} sprites, loudest {loudest}, pc {:04X}", seen.len(), c.board.suzy.sprites, c.cpu.pc);
        let (fw, fh, px) = c.picture();
        for y in 0..h {
            for x in 0..w * fw * h / fh / w {
                if x < w {
                    out[(i / columns * (h + 8) + y) * columns * (w + 8) + i % columns * (w + 8) + x] = px[y * fh / h * fw + x * fh / h];
                }
            }
        }
    }
    std::fs::write(&a[1], png::encode(&out, columns * (w + 8), 1, 1)).unwrap();
}
