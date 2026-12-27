#!/usr/bin/env python3
"""Draws the pictures for the programs that come with MacLynx, as rows of dots for its assembler.

    Tools/programs/art.py      writes resources/programs/lib/{font,hello,updraft,cairn}.inc
"""
import math, os, random
LIB = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../resources/programs/lib/')
HEX = '.123456789ABCDEF'
BAYER = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]

def shade(v, n, x, y):
    """0 to 1 as one of n shades, with dots where it's in between."""
    v = max(0, min(.9999, v)) * (n - 1)
    return min(n - 1, int(v) + (v % 1 > (BAYER[y % 4][x % 4] + .5) / 16))
def rows(bits, w, h, dot):
    return ''.join(f'        .row {bits}, "' + ''.join(HEX[dot(x, y)] for x in range(w)).rstrip('.') + '"\n' for y in range(h))
def part(name, bits, w, h, dot, note=''):
    """A sprite drawn from its top left corner."""
    return f'{name}:{" ; " + note if note else ""}\n' + rows(bits, w, h, dot) + '        .byte 0\n'
def middle(name, bits, w, h, dot, note=''):
    """A sprite drawn from its middle, a quarter at a time, so it grows from there. It starts with the one that goes down and right."""
    mx, my = w // 2, h // 2
    s = f'{name}:{" ; " + note if note else ""}\n'
    quarters = [(1, 1), (1, -1), (-1, -1), (-1, 1)]
    for i, (dx, dy) in enumerate(quarters):
        s += rows(bits, mx, my, lambda x, y: dot(mx + x if dx > 0 else mx - 1 - x, my + y if dy > 0 else my - 1 - y))
        s += f'        .byte {int(i < 3)}\n'
    return s
def colours(name, *c):
    """Sixteen colours of three digits, as red, green and blue: the greens, then the blues and reds."""
    c = list(c) + ['000'] * (16 - len(c))
    line = lambda v: '        .byte ' + ', '.join(f'${x:02X}' for x in v) + '\n'
    return f'{name}:\n' + line([int(x[1], 16) for x in c]) + line([int(x[2] + x[0], 16) for x in c])
def ramp(a, b, n):
    p = lambda c: [int(d, 16) for d in c]
    a, b = p(a), p(b)
    return [''.join(f'{round(a[k] + (b[k] - a[k]) * i / max(1, n - 1)):X}' for k in range(3)) for i in range(n)]
def sky(name, stops, n):
    """A colour for each line, for the interrupt that changes one as the picture goes down."""
    out = []
    for y in range(n):
        t = y / (n - 1)
        i = max(k for k in range(len(stops)) if stops[k][0] <= t)
        i = min(i, len(stops) - 2)
        (t0, a), (t1, b) = stops[i], stops[i + 1]
        f = (t - t0) / (t1 - t0)
        d = (BAYER[y % 4][1] + .5) / 16 - .5
        out.append(tuple(max(0, min(15, round(int(a[k], 16) + (int(b[k], 16) - int(a[k], 16)) * f + d * .45))) for k in range(3)))
    lines = lambda v: ''.join('        .byte ' + ', '.join(f'${x:02X}' for x in v[i:i + 17]) + '\n' for i in range(0, n, 17))
    return f'{name}Green:\n' + lines([c[1] for c in out]) + f'{name}Rest:\n' + lines([c[2] << 4 | c[0] for c in out])
def write(name, says, text):
    open(LIB + name, 'w').write(f'; {says} Drawn by Tools/programs/art.py.\n\n' + text)

# MARK: Letters, five dots by seven, and one more below for those that hang

LETTERS = '''
  ..... ..... ..... ..... ..... ..... .....
! ..#.. ..#.. ..#.. ..#.. ..#.. ..... ..#..
" .#.#. .#.#. ..... ..... ..... ..... .....
# .#.#. .#.#. ##### .#.#. ##### .#.#. .#.#.
$ ..#.. .#### #.#.. .###. ..#.# ####. ..#..
% ##..# ##.#. ..#.. .#... #.##. ..##. .....
& .##.. #..#. .##.. .#.#. #..#. #..#. .##.#
' ..#.. ..#.. ..... ..... ..... ..... .....
( ...#. ..#.. .#... .#... .#... ..#.. ...#.
) .#... ..#.. ...#. ...#. ...#. ..#.. .#...
* ..... ..#.. #.#.# .###. #.#.# ..#.. .....
+ ..... ..#.. ..#.. ##### ..#.. ..#.. .....
, ..... ..... ..... ..... ..... .##.. ..#.. .#...
- ..... ..... ..... ##### ..... ..... .....
. ..... ..... ..... ..... ..... .##.. .##..
/ ....# ...#. ...#. ..#.. .#... .#... #....
0 .###. #...# #..## #.#.# ##..# #...# .###.
1 ..#.. .##.. ..#.. ..#.. ..#.. ..#.. .###.
2 .###. #...# ....# ...#. ..#.. .#... #####
3 .###. #...# ....# ..##. ....# #...# .###.
4 ...#. ..##. .#.#. #..#. ##### ...#. ...#.
5 ##### #.... ####. ....# ....# #...# .###.
6 ..##. .#... #.... ####. #...# #...# .###.
7 ##### ....# ...#. ...#. ..#.. ..#.. ..#..
8 .###. #...# #...# .###. #...# #...# .###.
9 .###. #...# #...# .#### ....# ...#. .##..
: ..... .##.. .##.. ..... .##.. .##.. .....
; ..... ..... .##.. .##.. ..... .##.. ..#.. .#...
< ...#. ..#.. .#... #.... .#... ..#.. ...#.
= ..... ..... ##### ..... ##### ..... .....
> .#... ..#.. ...#. ....# ...#. ..#.. .#...
? .###. #...# ....# ..##. ..#.. ..... ..#..
@ .###. #...# #.### #.#.# #.##. #.... .###.
A .###. #...# #...# ##### #...# #...# #...#
B ####. #...# #...# ####. #...# #...# ####.
C .###. #...# #.... #.... #.... #...# .###.
D ####. #...# #...# #...# #...# #...# ####.
E ##### #.... #.... ####. #.... #.... #####
F ##### #.... #.... ####. #.... #.... #....
G .###. #...# #.... #.### #...# #...# .###.
H #...# #...# #...# ##### #...# #...# #...#
I .###. ..#.. ..#.. ..#.. ..#.. ..#.. .###.
J ..### ...#. ...#. ...#. ...#. #..#. .##..
K #...# #..#. #.#.. ##... #.#.. #..#. #...#
L #.... #.... #.... #.... #.... #.... #####
M #...# ##.## #.#.# #.#.# #...# #...# #...#
N #...# ##..# ##..# #.#.# #..## #..## #...#
O .###. #...# #...# #...# #...# #...# .###.
P ####. #...# #...# ####. #.... #.... #....
Q .###. #...# #...# #...# #.#.# #..#. .##.#
R ####. #...# #...# ####. #.#.. #..#. #...#
S .#### #.... #.... .###. ....# ....# ####.
T ##### ..#.. ..#.. ..#.. ..#.. ..#.. ..#..
U #...# #...# #...# #...# #...# #...# .###.
V #...# #...# #...# #...# #...# .#.#. ..#..
W #...# #...# #...# #.#.# #.#.# ##.## #...#
X #...# #...# .#.#. ..#.. .#.#. #...# #...#
Y #...# #...# .#.#. ..#.. ..#.. ..#.. ..#..
Z ##### ....# ...#. ..#.. .#... #.... #####
[ .###. .#... .#... .#... .#... .#... .###.
\\ #.... .#... .#... ..#.. ...#. ...#. ....#
] .###. ...#. ...#. ...#. ...#. ...#. .###.
^ ..#.. .#.#. #...# ..... ..... ..... .....
_ ..... ..... ..... ..... ..... ..... #####
` .#... ..#.. ..... ..... ..... ..... .....
a ..... ..... .###. ....# .#### #...# .####
b #.... #.... ####. #...# #...# #...# ####.
c ..... ..... .###. #.... #.... #.... .###.
d ....# ....# .#### #...# #...# #...# .####
e ..... ..... .###. #...# ##### #.... .###.
f ..##. .#... ####. .#... .#... .#... .#...
g ..... ..... .#### #...# #...# .#### ....# .###.
h #.... #.... ####. #...# #...# #...# #...#
i ..#.. ..... .##.. ..#.. ..#.. ..#.. .###.
j ...#. ..... ..##. ...#. ...#. ...#. #..#. .##..
k #.... #.... #..#. #.#.. ##... #.#.. #..#.
l .##.. ..#.. ..#.. ..#.. ..#.. ..#.. .###.
m ..... ..... ##.#. #.#.# #.#.# #.#.# #.#.#
n ..... ..... ####. #...# #...# #...# #...#
o ..... ..... .###. #...# #...# #...# .###.
p ..... ..... ####. #...# #...# ####. #.... #....
q ..... ..... .#### #...# #...# .#### ....# ....#
r ..... ..... #.##. ##..# #.... #.... #....
s ..... ..... .#### #.... .###. ....# ####.
t .#... .#... ####. .#... .#... .#... ..##.
u ..... ..... #...# #...# #...# #...# .####
v ..... ..... #...# #...# #...# .#.#. ..#..
w ..... ..... #...# #.#.# #.#.# #.#.# .#.#.
x ..... ..... #...# .#.#. ..#.. .#.#. #...#
y ..... ..... #...# #...# #...# .#### ....# .###.
z ..... ..... ##### ...#. ..#.. .#... #####
'''
font = {}
for line in LETTERS.split('\n')[1:-1]:
    font[line[0]] = ([[c == '#' for c in r] for r in line[2:].split(' ')] + [[False] * 5])[:8]
order = [chr(c) for c in range(32, 123)]
assert all(c in font and len(font[c]) == 8 for c in order)

s = 'LETTERBYTES = 17              ; how many bytes each takes\n'
byte = lambda bits: '$%02X' % sum(b << (7 - i) for i, b in enumerate(bits))
for name, turned in (('Font', False), ('Font', True)):
    # Each is a sprite of its own: rows of two bytes or three, and a nothing. The second set is for a screen that's held upright:
    # each row's a column, from the top.
    s += f'\n.if UPRIGHT == {int(turned)}\n{name}:' + (' ; for a screen held upright: each row is a column, down from the top' if turned else '') + '\n'
    for c in order:
        g = font[c]
        lines = [[g[y][x] for y in range(8)] for x in range(5)] if turned else g
        s += '        .byte ' + ', '.join(f'3,{byte(l)},0' if turned else f'2,{byte(l)}' for l in lines) + (',0,0' if turned else ',0') + f'  ; {c}\n'
    s += '.endif\n'
write('font.inc', 'Letters, five dots by eight, from space to z.', s)

# MARK: Hello

def big(c):
    """A letter as thick as wood: lit from the top left, with sides."""
    n = 4
    g = font[c]
    on = lambda x, y: 0 <= x < 5 * n and 0 <= y < 7 * n and g[y // n][x // n]
    # (Round the corners a little.)
    def solid(x, y):
        if not on(x, y): return False
        cx, cy = x % n in (0, n - 1), y % n in (0, n - 1)
        if cx and cy:
            dx, dy = (-1 if x % n == 0 else 1), (-1 if y % n == 0 else 1)
            if not on(x + dx, y) and not on(x, y + dy): return False
        return True
    def dot(x, y):
        x, y = x - 2, y - 2
        if solid(x, y):
            if not solid(x - 1, y) or not solid(x, y - 1): return 8
            if not solid(x + 1, y) or not solid(x, y + 1): return 3
            return 4 + shade(1 - y / 26, 4, x, y)
        if any(solid(x - k, y - k) for k in (1, 2, 3)): return 2 if solid(x - 1, y - 1) else 1
        return 0
    return dot
def ball(x, y):
    dx, dy = (x - 11.5) / 11.6, (y - 11.5) / 11.6
    r = dx * dx + dy * dy
    if r > 1: return 0
    z = math.sqrt(1 - r)
    light = max(0, -dx * .5 - dy * .6 + z * .62)
    return 15 if light > .985 else 9 + shade(light, 6, x, y)
s = colours('Colours', '013', '310', '520', '830', 'B50', 'D70', 'F90', 'FB3', 'FE8', '024', '046', '068', '29B', '5CD', '9EF', 'FFF')
s += sky('Sky', [(0, '013'), (.55, '147'), (.8, '58A'), (.801, '132'), (1, '041')], 102)
for c in 'HELO': s += middle('Letter' + c, 4, 28, 32, big(c))
s += middle('Ball', 4, 24, 24, ball) + middle('Shadow', 1, 24, 8, lambda x, y: ((x - 11.5) / 12) ** 2 + ((y - 3.5) / 4) ** 2 < 1)
write('hello.inc', 'Letters, a ball and a sky.', s)

# MARK: Updraft

# Pens: 0 the sky, which changes on the way down; 1-4 cloud, 5-8 ring, 9-12 the glider, 13 lightning, 14 shade, 15 white.
def ring(x, y):
    dx, dy = x - 23.5, y - 23.5
    r = math.hypot(dx, dy)
    if not 16.5 < r < 23.6: return 0
    a = math.atan2(dy, dx)
    tube = 1 - ((r - 20) / 3.7) ** 2
    light = .45 + .4 * math.cos(a + 2.2) * (1 if r > 20 else -1) + tube * .25
    return 15 if light > .97 else 5 + shade(light, 4, x, y)
def cloud(x, y):
    puffs = [(14, 20, 11), (25, 14, 12), (37, 18, 11), (31, 23, 11), (19, 24, 9), (42, 24, 7)]
    best = 0
    for cx, cy, r in puffs:
        dx, dy = (x - cx) / r, (y - cy) / (r * .9)
        d = dx * dx + dy * dy
        if d < 1: best = max(best, .25 + .75 * max(0, (-dx * .4 - dy * .75 + math.sqrt(1 - d) * .55)))
    return 1 + shade(best * .95, 4, x, y) if best else 0
def bolt(x, y):
    at = [8, 7, 6, 5, 4, 3, 6, 9, 8, 7, 6, 5, 4, 3, 2, 1][y]
    return 15 if x == at else 13 if x in (at + 1, at + 2) else 0
def glider(bank):
    """From behind: a wing, a body, and how far it's leaning."""
    ca, sa = math.cos(bank), math.sin(bank)
    def dot(x, y):
        dx, dy = x - 23.5, y - 11.5
        u, v = dx * ca + dy * sa, -dx * sa + dy * ca
        span = abs(u) / 22.5
        if (u / 3.2) ** 2 + ((v - 1) / 4.2) ** 2 < 1:
            return 15 if (u + 1) ** 2 + (v + 1) ** 2 < 1.6 else 9 + shade(.75 - v * .13 - u * .1, 4, x, y)
        if span < 1:
            # The wing bends up at its ends, and has a stripe.
            line = 1 - span * span * 4.5
            thick = 2.4 * (1 - span * .72)
            if abs(v - line) < thick:
                if .62 < span < .78: return 7
                return 12 if v < line - thick * .35 else 11 if v < line + thick * .3 else 9
        if abs(u) < .8 and -8 < v < -2: return 10
        if abs(u) < 5 and abs(v + 7.5) < .9: return 12
        return 0
    return dot
s = colours('Colours', '000', '446', '779', 'AAC', 'EEF', '850', 'B80', 'EB0', 'FE6', '612', 'A23', 'E54', 'FA8', 'FF5', '235', 'FFF')
s += sky('Sky', [(0, '126'), (.3, '36A'), (.62, 'BAA'), (.70, 'FC9'), (.701, '257'), (1, '013')], 102)
s += sky('Dusk', [(0, '112'), (.3, '325'), (.62, 'C54'), (.70, 'FA5'), (.701, '423'), (1, '102')], 102)
s += middle('Ring', 4, 48, 48, ring) + middle('Cloud', 4, 50, 34, cloud) + middle('Bolt', 4, 12, 16, lambda x, y: bolt(x, y))
s += middle('Glider', 4, 48, 24, glider(0)) + middle('Banked', 4, 48, 24, glider(-.42), 'leaning to the left: turned over for the right')
s += middle('Spot', 1, 32, 6, lambda x, y: ((x - 15.5) / 16) ** 2 + ((y - 2.5) / 3) ** 2 < 1, 'its shadow on the water')
s += part('Wave', 1, 9, 1, lambda x, y: 1, 'a stripe, as long as it needs to be')
write('updraft.inc', 'A glider, rings, clouds and two skies.', s)

# MARK: Cairn (which is played with the screen upright, so these lie on their sides: what's up is right)

def upright(dot, w, h):
    """A picture w across and h down as it's seen, as the console has it."""
    return h, w, lambda x, y: dot(y, h - 1 - x)
def stone(seed, base):
    r = random.Random(seed)
    specks = [(r.uniform(-.8, .8), r.uniform(-.7, .7), r.uniform(.05, .13)) for _ in range(9)]
    def dot(x, y):
        dx, dy = (x - 15.5) / 16, (y - 7.5) / 8
        r4 = abs(dx) ** 3.2 + abs(dy) ** 2.6
        if r4 > 1: return 0
        light = .62 - dy * .5 - dx * .16 - r4 * .22
        for sx, sy, sr in specks:
            if math.hypot(dx - sx, (dy - sy) * .55) < sr: light -= .22
        return base + shade(light, 5, x, y)
    return dot
def heron(x, y):
    """One that stands and watches."""
    if (x - 7) ** 2 + (y - 4) ** 2 < 6: return 15 if (x, y) != (7, 3) else 1
    if y == 4 and 9 <= x < 15: return 12
    if y in (2, 3) and 1 <= x < 6 and y == 2 + (x > 3): return 1
    neck = 7 - math.sin((y - 5) / 9 * 3.1) * 2.5
    if 5 <= y < 14 and abs(x - neck) < 1.3: return 15
    b = ((x - 7 + (y - 19) * .35) / 5.2) ** 2 + ((y - 19) / 6) ** 2
    if b < 1: return 11 if x < 7 and y > 16 else 15 if x > 8 else 10
    if 24 <= y < 34 and x in (5, 8): return 12
    if y == 34 and 5 <= x < 12: return 12
    return 0
s = colours('Colours', '8BC', '112', '334', '556', '88A', 'BBC', '321', '643', '875', 'BA8', 'DDE', '79B', 'D83', '263', '494', 'FFF')
def add(name, dot, w, h, note=''):
    global s
    a, b, d = upright(dot, w, h)
    s += middle(name, 4, a, b, d, note)
add('Grey', stone(3, 1), 32, 16)
add('Brown', stone(8, 6), 32, 16)
add('Heron', heron, 16, 36)
def hills(x, y):
    top = 9 + 5 * math.sin(x / 102 * 6.28 * 1.5 + 1) + 3 * math.sin(x / 102 * 6.28 * 4)
    return 0 if y < top else 14 if y < top + 2 + (x * 7 % 3) else 13
a, b, d = upright(hills, 102, 24)
s += part('Hills', 4, a, b, d)
write('cairn.inc', 'Stones, a heron and hills.', s)
