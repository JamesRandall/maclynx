# MacLynx

An Atari Lynx emulator for the Mac and Linux, both models: a Rust core with a native app for each (SwiftUI and Metal, or GTK 4 and libadwaita), a Game Library, a debugger that steps backwards, and an MCP server for AI agents.

![The welcome screen](docs/welcome.jpg)

It comes with three small programs of its own, so there's something to run. It doesn't come with games: use ones you own.

> **Most cartridges need the Lynx's own boot ROM, which isn't included.** See [below](#the-boot-rom).

MacLynx is a sibling of the [Acorn Playground](https://acornplayground.org) emulators, and is built the way they are:

- **[MacBeeb](https://github.com/acorn-playground/macbeeb)**: the BBC Micro
- **[MacElk](https://github.com/acorn-playground/macelk)**: the Acorn Electron
- **[MacArch](https://github.com/acorn-playground/macarch)**: the Acorn Archimedes

You can try all three in your browser at [acornplayground.org](https://acornplayground.org).

## Build and run

You need macOS 26, Xcode 26 and Rust (`rustup`, with the `aarch64-apple-darwin` target, and `x86_64-apple-darwin` for universal builds).

```sh
scripts/build-app.sh && open build/MacLynx.app
DEV=1 scripts/build-app.sh      # while working on it: quicker
```

`scripts/release.sh` makes a signed and notarised release.

### On Linux

MacLynx is a GNOME app on Linux, with the same core, library, debugger and agent tools. Releases have a `.deb` for Ubuntu and Debian (26.04's libraries or later) and a `.tar.xz` with an installer for others, for Intel and Arm. To build it you need Swift 6.2, Rust, GTK 4 and libadwaita:

```sh
scripts/linux-deps.sh           # what it builds against
scripts/install-linux.sh        # builds it, and installs it in ~/.local
```

Shortcuts use Ctrl where this page has ⌘. [docs/linux.md](docs/linux.md) has the rest.

## The app

![Updraft, one of the programs that come with it](docs/console.jpg)

- **Welcome screen**, with ways into the console, the library and the debugger. Choose what opens first at its foot.
- **Programs** (`.o`, as BLL and Handy have them), **cartridges** (`.lnx`, `.lyx`, and those without a header where they can be recognised), zipped or not. **Source**: `.asm` files are assembled and run. Open one, drop it on the window, or double-click it in the Finder.
- **Game Library** (⌘L): drag in games or whole folders. They stay where they are. Covers are yours to choose. The Lynx Classics shelf is a Top 25 that lights up as you add your own.
- **States**: Quick Save ⌘S, Quick Load ⌥⌘S, four slots, or files. Games continue where you left them.
- **Saved games**: a cartridge's EEPROM is kept as a `.sav` file, which you can copy in and out.
- **Rewind** (⌘Z, or ⌥⌘Z for the timeline) over the last minute.
- **Controllers**: anything that works with your Mac. Or the keyboard: arrows, X and Z are A and B, A and S are Option 1 and 2, Return is Pause. Change them in Settings.
- **Upright games** are turned as their header says, or as you choose, and up on the D-pad stays up.
- Lynx or Lynx II (stereo); sharp, smooth or LCD display, with paler colours if you like, screenshots, movies, full speed.

### The boot ROM

A Lynx has 512 bytes of ROM that read the first few hundred of a cartridge, decrypt them, and run what they get. The ROM is Atari's, so it isn't here; and MacLynx's own replacement (`resources/boot`) deliberately doesn't decrypt anything. So without the real one:

- **Programs** (`.o`) run: they're put straight in memory.
- **Cartridges with a free loader that's recognised** run. Those are new_bll's and cc65's. Their encrypted bytes are known by checksum, and as their source is published, MacLynx does what they do instead.
- **Every other cartridge**, so every game that was sold, stops at a screen that says it needs the boot ROM.

Of the freely available homebrew we found, 111 different programs, 79 (71%) start without one: all 71 `.o` files, but only 10 of the 75 cartridge files. The other 32 programs exist only as encrypted cartridges, and are nearly all tiny size-coded demos.

If you've copied your console's ROM (it's usually called `lynxboot.img`), add it in Settings ▸ Boot ROM. It then does the job itself, as on the machine. (`--boot FILE` for `maclynx-cli` and `maclynx-mcp`.)

## The debugger (⌘D)

![The debugger, stopped at the interrupt for a frame](docs/debugger.png)

Disassembly with your source lines; an editor for every kind of memory; registers, the call stack and the hardware. Breakpoints on code, reads, writes, interrupts, crashes and lines of the picture, with conditions, counts, and messages instead of stopping. Step over F6, into F7, out F8, a frame F9, **back ⇧F7**, and run backwards to a breakpoint ⇧F5. Trace, profile, and change instructions as it runs.

**Pictures in Memory** (⇧⌘D) shows what's on the screen, what's being drawn, collisions, every sprite in the last frame with its scale and colours, and the palette. **Hardware** shows each register written on the way down the picture, the four sound channels with their shift registers (click one to silence it), the eight timers, and Suzy.

![Updraft's sky, line by line](docs/raster.png)

Expressions work wherever an address does: `x + 4`, `w[$FD94]`, `Main`. Symbols come from the assembler, from ca65's debugging information (with source lines), ld65's labels, or a plain list of names and addresses.

**VS Code**: `Tools/vscode` is an extension that debugs in the app's window. Any editor with DAP can use `maclynx-mcp --dap --attach`.

## AI agents (MCP)

MCP ▸ Connect an AI Agent… has the command for Claude Code or Codex. With `--attach` agents use the console in the window as you watch, and the Activity Log shows what they did; without it, `maclynx-mcp` has a hidden one of its own. There are tools to play, look, search memory, set breakpoints, step, patch, trace and profile.

## Layout

| | |
|---|---|
| `core/` | The console, in Rust: the 65C02, Mikey (timers, sound, display, serial port), Suzy (sprites, sums, the pad), cartridges and their EEPROMs; rewind, debugger, assembler, symbols. `session.rs` puts them behind named commands |
| `ffi/` | The C interface Swift uses |
| `cli/` | `maclynx-cli`: runs, inspects and measures without a window |
| `resources/programs/` | Hello, Updraft and Cairn, in 65C02 source. `Tools/programs/art.py` drew their pictures |
| `resources/boot/` | Our own boot code, and the screen for a cartridge it can't start |
| `Apps/LynxKit` | Swift over the C interface |
| `Apps/MacLynx` | The app; its Linux interface is in `Linux/` |
| `Apps/System` | The libraries it uses on Linux |
| `Tools/LynxAgent`, `Tools/maclynx-mcp` | MCP and DAP |

The core is deterministic: the same input gives the same machine to the cycle, which is what makes rewind and stepping backwards work.

## Tests

```sh
cargo test --profile quick                    # the core
swift test                                    # the agent tools (after scripts/build-core.sh)
Tests/scripts/agents.py mcp build/MacLynx.app/Contents/MacOS/maclynx-mcp resources/programs/Updraft.asm
Tests/scripts/agents.py dap build/MacLynx.app/Contents/MacOS/maclynx-mcp resources/programs/Updraft.asm
Tests/scripts/selftest.sh FOLDER              # the app
node Tests/scripts/wasm.mjs WEBSITE           # the WebAssembly build (after scripts/build-wasm.sh)
```

`selftest.sh` goes through the app's windows, and leaves pictures and `results.txt` in the folder. It keeps its settings and files apart from yours. Its F7 test needs the screen unlocked.

The core's own tests cover sums, sprites, collisions, stretching and tilting, shift registers, stepping and going back, states, breakpoints, turned pictures, saves, and starting each kind of file. Besides those:

- **65C02**: all 2,210,000 cases in 221 files of SingleStepTests' `synertek65c02` suite, for registers, memory and each bus access. (139,571 of them take a cycle less than that chip, as the Lynx's does.) The other 35 files are for codes that differ on the Lynx's processor, and are left out. Set `LYNX_CPU_TESTS` to its `v1` folder.
- **Timing**: against times that people have measured on consoles and published, for instructions with the display on and for sprites of each type, it's within 1.8%. It isn't exact to the cycle.
- **Homebrew**: the programs above that start were looked at by eye, and draw what we'd expect.

## What it doesn't do yet

- **Start encrypted cartridges without the console's own boot ROM.** That's nearly all of them: see [above](#the-boot-rom).
- ComLynx: the serial port works, but there's no cable between two consoles.
- Newer `.lnx` headers, cartridges with memory of their own, and SD cartridges.
- The display's two-bit mode, and turning the power off by program.
- Breakpoints on memory see what the processor reads and writes, not what Suzy draws.
- There are no layers to hide, as the Lynx has none: everything's a sprite, drawn into one picture.

## Thanks

To the authors of [SingleStepTests](https://github.com/SingleStepTests); to 42Bastian Schick, for new_bll, a great deal of homebrew, and measuring what no document said; to cc65's authors; and to [Gearlynx](https://github.com/drhelius/Gearlynx)'s, whose source settled which way games are turned. None of their code is here. Licences for what is are in `Licences/`.

MacLynx is free under the GPL, version 3 or later. Atari and Lynx are other people's trademarks, and they have nothing to do with this.

## Licensing

This project is publicly distributed under the GNU General Public License, version 3 or later.

James Randall, as copyright holder, retains the right to distribute and license his original code under alternative terms, including incorporation into proprietary commercial products published under the Playable Things brand.

Third-party components remain subject to their respective licences. This statement does not alter the rights granted to recipients under the GNU General Public License.
