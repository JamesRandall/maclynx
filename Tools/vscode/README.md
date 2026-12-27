# MacLynx: Atari Lynx debugger

Debug Atari Lynx programs from VS Code, running in [MacLynx](../../README.md)'s window.

Press F5 in some 65C02 source, or with a configuration like this in `launch.json`:

```json
{ "type": "maclynx", "request": "launch", "name": "Run", "program": "${workspaceFolder}/main.asm" }
```

MacLynx assembles `.asm` files itself. If you build with something else, make `program` the `.o` or `.lnx` and `symbols` its `.dbg` (from cc65's tools), which has your source lines too, or ld65's labels. `"request": "attach"` joins whatever's running in the window.

There are breakpoints on lines, functions, instructions and data, with conditions, counts and log messages; stepping back and running backwards, over the last minute; registers and flags (which you can change), memory and disassembly.

To install it from here: `npx @vscode/vsce package` in this folder, then *Install from VSIX…* in VS Code.
