// The emulator core (Rust) as C: see ffi/src/lib.rs.
#pragma once
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

/// A console with something to run in it, its debugger and rewind. Use it from one thread at a time.
typedef struct LynxSession LynxSession;

#define LYNX_SOUND_RATE 48000
/// Dots in a small picture: 80 by 51, or the other way for a screen that's held upright.
#define LYNX_THUMB_SIZE 4080

/// From JSON: {"path": a cartridge, a program or its source, "console": "auto", "lynx1" or "lynx2",
/// "turn": "auto", "none", "right", "left" or "over", "boot": a boot ROM to use (or there's our own)}.
/// NULL if it can't, with why in `error` (free it with lynx_string_free).
LynxSession *lynx_new(const char *description, char **error);
void lynx_free(LynxSession *s);
void lynx_string_free(char *s);
void lynx_bytes_free(uint8_t *p, size_t length);

/// Runs for at most `clocks`: 0 it did, 1 a frame ended, 2 the debugger stopped it.
int32_t lynx_run(LynxSession *s, uint64_t clocks);
uint64_t lynx_now(const LynxSession *s);
/// Its clocks, a second.
double lynx_hz(const LynxSession *s);
double lynx_refresh_rate(const LynxSession *s);
/// Whether it's gone where there's no memory to run a program from.
bool lynx_crashed(const LynxSession *s);
/// The last whole frame, RGBA, the right way up, until it next runs or this is asked again: 160 by 102, or 102 by 160.
const uint32_t *lynx_frame(LynxSession *s, uint32_t *width, uint32_t *height, uint64_t *number);
/// What's in memory as a picture, RGBA: "screen", "buffer", "drawing", "collisions", "sprites", "sprite" or "palette". Free it with lynx_bytes_free. NULL if there isn't one.
uint8_t *lynx_picture(const LynxSession *s, const char *what, const char *arguments, uint32_t *width, uint32_t *height, size_t *length);
/// Takes the sound made since last time: 48 kHz, left and right. Says how many numbers.
size_t lynx_audio(LynxSession *s, int16_t *out, size_t max);

/// What's held, with the picture the right way up. From the lowest bit: up, right, down, left, A, B, option 1, option 2, pause.
void lynx_input(LynxSession *s, uint16_t buttons);

/// Everything else, as JSON: {"ok": …} or {"error": "…"}. With no session, the few that don't need one.
char *lynx_command(LynxSession *s, const char *name, const char *arguments);
void lynx_peek(const LynxSession *s, uint32_t address, uint8_t *out, size_t length);
bool lynx_poke(LynxSession *s, uint32_t address, const uint8_t *data, size_t length);

/// Free it with lynx_bytes_free.
uint8_t *lynx_save_state(LynxSession *s, size_t *length);
/// NULL if it worked, or why it didn't.
char *lynx_load_state(LynxSession *s, const uint8_t *data, size_t length);

/// The cartridge's EEPROM, for saved games; or none, if there isn't one or nothing's been kept there. Free it with lynx_bytes_free.
uint8_t *lynx_ram(const LynxSession *s, size_t *length);
bool lynx_load_ram(LynxSession *s, const uint8_t *data, size_t length);

/// A small picture of a moment there is to go back to, how big it is, and when it was.
uint64_t lynx_thumbnail(const LynxSession *s, size_t index, uint32_t *out, uint32_t *width, uint32_t *height);
