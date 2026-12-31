"""Offline QR-H byte encoder and SVG/text renderers."""
import argparse
from dataclasses import dataclass
from html import escape
from itertools import groupby
from pathlib import Path
import re
import sys

# Data codewords, number of RS blocks, parity bytes per block, alignment centers.
SPECS = [
    (9, 1, 17, ()), (16, 1, 28, (6, 18)), (26, 2, 22, (6, 22)),
    (36, 4, 16, (6, 26)), (46, 4, 22, (6, 30)), (60, 4, 28, (6, 34)),
    (66, 5, 26, (6, 22, 38)), (86, 6, 26, (6, 24, 42)),
    (100, 8, 24, (6, 26, 46)), (122, 8, 28, (6, 28, 50)),
    (140, 11, 24, (6, 30, 54)),
    (158, 11, 28, (6, 32, 58)),
    (180, 16, 22, (6, 34, 62)),
    (197, 16, 24, (6, 26, 46, 66)),
    (223, 18, 24, (6, 26, 48, 70)),
    (253, 16, 30, (6, 26, 50, 74)),
    (283, 19, 28, (6, 30, 54, 78)),
    (313, 21, 28, (6, 30, 56, 82)),
    (341, 25, 26, (6, 30, 58, 86)),
    (385, 25, 28, (6, 34, 62, 90)),
    (406, 25, 30, (6, 28, 50, 72, 94)),
    (442, 34, 24, (6, 26, 50, 74, 98)),
    (464, 30, 30, (6, 30, 54, 78, 102)),
    (514, 32, 30, (6, 28, 54, 80, 106)),
    (538, 35, 30, (6, 32, 58, 84, 110)),
    (596, 37, 30, (6, 30, 58, 86, 114)),
    (628, 40, 30, (6, 34, 62, 90, 118)),
    (661, 42, 30, (6, 26, 50, 74, 98, 122)),
    (701, 45, 30, (6, 30, 54, 78, 102, 126)),
    (745, 48, 30, (6, 26, 52, 78, 104, 130)),
    (793, 51, 30, (6, 30, 56, 82, 108, 134)),
    (845, 54, 30, (6, 34, 60, 86, 112, 138)),
    (901, 57, 30, (6, 30, 58, 86, 114, 142)),
    (961, 60, 30, (6, 34, 62, 90, 118, 146)),
    (986, 63, 30, (6, 30, 54, 78, 102, 126, 150)),
    (1054, 66, 30, (6, 24, 50, 76, 102, 128, 154)),
    (1096, 70, 30, (6, 28, 54, 80, 106, 132, 158)),
    (1142, 74, 30, (6, 32, 58, 84, 110, 136, 162)),
    (1222, 77, 30, (6, 26, 54, 82, 110, 138, 166)),
    (1276, 81, 30, (6, 30, 58, 86, 114, 142, 170)),
]
# Label windows verified against individual RS blocks in test_emoji_qr.
WINDOWS = [
    (7, 9, 7, 3), (7, 11, 11, 3), (7, 11, 15, 5), (8, 11, 17, 5),
    (9, 15, 19, 7), (10, 17, 21, 7), (11, 25, 23, 7), (12, 27, 25, 9),
    (13, 29, 27, 9), (14, 17, 29, 9), (15, 33, 31, 11), (16, 19, 33, 11),
    (17, 21, 35, 11), (18, 30, 37, 13), (19, 32, 39, 13), (20, 34, 41, 13),
    (21, 35, 43, 15), (23, 36, 43, 15), (23, 39, 47, 15), (24, 41, 49, 15),
    (25, 33, 51, 15), (26, 53, 53, 15), (27, 57, 55, 15), (28, 57, 57, 15),
    (29, 41, 59, 15), (30, 61, 61, 15), (31, 65, 63, 15), (32, 57, 65, 15),
    (33, 59, 67, 15), (34, 61, 69, 15), (35, 63, 71, 15), (36, 65, 73, 15),
    (37, 67, 75, 15), (38, 69, 77, 15), (39, 81, 79, 15), (40, 79, 81, 15),
    (41, 83, 83, 15), (42, 67, 85, 15), (43, 85, 87, 15), (44, 89, 89, 15),
]
PALETTES = {
    "hearts": "❤️,💜,💙,💚,💖", "animals": "🐶,🐱,🦊,🐼,🐸",
    "fruits": "🍎,🍋,🍉,🍇,🍓", "night": "🌙,⭐,🪐,🌠,✨",
}


def gf_mul(a, b):
    product = 0
    while b:
        if b & 1:
            product ^= a
        a = (a << 1) ^ (0x11D if a & 128 else 0)
        b >>= 1
    return product


def parity(data, degree):
    generator = [1]
    root = 1
    for _ in range(degree):
        generator.append(0)
        for i in range(len(generator) - 1, 0, -1):
            generator[i] ^= gf_mul(generator[i - 1], root)
        root = gf_mul(root, 2)
    work = bytearray(data) + bytearray(degree)
    for i in range(len(data)):
        factor = work[i]
        for j, coefficient in enumerate(generator):
            work[i + j] ^= gf_mul(coefficient, factor)
    return work[-degree:]


def encode(text):
    raw = text.encode("utf-8")
    for version, (size, _, _, _) in enumerate(SPECS, 1):
        count = 8 if version < 10 else 16
        if len(raw) + count // 8 + 1 <= size:
            break
    else:
        raise ValueError(f"{len(raw)} UTF-8 bytes exceeds QR-H version 40 limit of 1273 bytes")
    # Four mode bits + count + bytes + four terminator bits are byte aligned.
    bits = "0100" + format(len(raw), f"0{count}b")
    bits += "".join(f"{b:08b}" for b in raw) + "0000"
    data = int(bits, 2).to_bytes(len(bits) // 8, "big")
    return version, (data + b"\xec\x11" * size)[:size]


def interleave(version, data):
    size, blocks, degree, _ = SPECS[version - 1]
    short, extra = divmod(size, blocks)
    chunks = []
    start = 0
    for i in range(blocks):
        end = start + short + (i >= blocks - extra)
        chunks.append(data[start:end])
        start = end
    checks = [parity(chunk, degree) for chunk in chunks]
    return bytes(row[i] for rows in (chunks, checks)
                 for i in range(max(map(len, rows))) for row in rows if i < len(row))


def bch(value, polynomial):
    shift = polynomial.bit_length() - 1
    remainder = value << shift
    while remainder.bit_length() > shift:
        remainder ^= polynomial << (remainder.bit_length() - shift - 1)
    return (value << shift) | remainder


def format_info(grid, mask):
    n = len(grid)
    bits = bch(16 | mask, 0x537) ^ 0x5412
    for i in range(15):
        bit = (bits >> i) & 1
        if i < 8:
            grid[i + (i >= 6)][8] = bit
            grid[8][n - 1 - i] = bit
        else:
            grid[8][7 if i == 8 else 14 - i] = bit
            grid[n - 15 + i][8] = bit
    grid[n - 8][8] = 1


def patterns(version):
    n = 17 + 4 * version
    grid = [[None] * n for _ in range(n)]
    for i in range(n):
        grid[i][6] = grid[6][i] = 1 - i % 2
    for x, y in ((3, 3), (n - 4, 3), (3, n - 4)):
        for j in range(max(0, y - 4), min(n, y + 5)):
            for i in range(max(0, x - 4), min(n, x + 5)):
                grid[j][i] = int(max(abs(i - x), abs(j - y)) in (0, 1, 3))
    centers = SPECS[version - 1][3]
    for x in centers:
        for y in centers:
            if (x, y) in ((6, 6), (6, n - 7), (n - 7, 6)):
                continue
            for j in range(-2, 3):
                for i in range(-2, 3):
                    grid[y+j][x+i] = int(max(abs(i), abs(j)) != 1)
    format_info(grid, 0)
    if version >= 7:
        bits = bch(version, 0x1F25)
        for i in range(18):
            x, y = n - 11 + i % 3, i // 3
            grid[y][x] = grid[x][y] = (bits >> i) & 1
    return grid


def mask_at(m, x, y):
    p = x * y
    return ((x+y) % 2, y % 2, x % 3, (x+y) % 3, (y//2+x//3) % 2,
            p % 2+p % 3, (p % 2+p % 3) % 2, ((x+y) % 2+p % 3) % 2)[m] == 0


def penalty(grid):
    n = len(grid)
    score = 0
    for line in [*grid, *zip(*grid)]:
        runs = [(color, len(list(group))) for color, group in groupby(line)]
        score += sum(k - 2 for _, k in runs if k >= 5)
        # Include light borders for finder-like 1:1:3:1:1 runs.
        lengths = [k for _, k in runs]
        if line[0]:
            lengths.insert(0, 0)
        if line[-1]:
            lengths.append(0)
        lengths[0] += n
        lengths[-1] += n
        for i in range(0, len(lengths) - 6, 2):
            a, k, b, c, d, e, f = lengths[i:i+7]
            if b == d == e == k and c == 3*k:
                score += 40 * ((a >= 4*k and f >= k) + (f >= 4*k and a >= k))
    for row, below in zip(grid, grid[1:]):
        score += 3 * sum(row[i] == row[i+1] == below[i] == below[i+1]
                         for i in range(n-1))
    return score + 10 * (abs(20 * sum(map(sum, grid)) - 10*n*n) // (n*n))


@dataclass
class QR:
    version: int
    mask: int
    matrix: list
    function: list


def generate(text):
    version, data = encode(text)
    stream = interleave(version, data)
    grid = patterns(version)
    n = len(grid)
    function = [[cell is not None for cell in row] for row in grid]
    cells = []
    right, upward = n - 1, True
    while right > 0:
        if right == 6:
            right -= 1
        for y in (reversed(range(n)) if upward else range(n)):
            for x in (right, right - 1):
                if not function[y][x]:
                    i = len(cells)
                    bit = (stream[i//8] >> (7-i%8)) & 1 if i < len(stream)*8 else 0
                    cells.append((x, y, bit))
        upward = not upward
        right -= 2
    assert len(cells) // 8 == len(stream)
    best = float("inf")
    for m in range(8):
        for x, y, bit in cells:
            grid[y][x] = bit ^ mask_at(m, x, y)
        format_info(grid, m)
        score = penalty(grid)
        if score < best:
            best = score
            result = QR(version, m, [row[:] for row in grid], function)
    return result


def render_text(qr, quiet_zone=4, dark_emoji="⬛", light_emoji="⬜"):
    if not 0 <= quiet_zone <= 1024:
        raise ValueError("quiet zone must be 0..1024")
    margin = light_emoji * quiet_zone
    border = [light_emoji * (len(qr.matrix) + 2 * quiet_zone)] * quiet_zone
    rows = [margin + "".join(dark_emoji if v else light_emoji for v in row) + margin
            for row in qr.matrix]
    return "\n".join(border + rows + border)


# Paths use a 100-unit drawing grid per stamp. Only dark data cells can join.
STAMPS = (
    "M4 36C3 9 38-8 51 18C80-9 106 18 94 45Q90 67 49 96Q4 63 4 36Z",
    "M38 15Q50-9 64 19Q102 6 86 40Q111 57 80 69Q86 103 52 87Q24 107 21 77Q-8 75 12 47Q-6 17 38 15Z",
    "M50 2L68 27L98 33L81 60L83 92L50 81L17 95L20 62L2 36L33 28Z",
    "M8 29Q12 1 52 6Q96 3 95 48Q100 92 58 94Q4 100 8 62Z",
    "M4 48Q4 4 46 3C111-1 113 91 56 97Q6 101 4 48Z",
    "M7 27Q8 5 33 7L77 4Q98 5 94 38L97 75Q93 100 63 93L22 97Q1 92 7 65Z",
)
FACES = (
    "M23 39Q23 32 25 31M72 30L73 39M29 61Q50 88 72 59",
    "M17 37L33 34M68 32L80 37M38 64Q44 73 50 64Q55 73 63 63M9 54L26 57M75 55L91 52",
    "M18 29L32 42M31 28L19 43M69 27L82 41M81 26L70 42M29 67Q38 59 49 67T71 66",
)


def doodles(qr, margin, seed, bg):
    cells = {(x, y) for y, row in enumerate(qr.matrix) for x, v in enumerate(row)
             if v and not qr.function[y][x]}
    for x, y in sorted(cells, key=lambda p: (p[1], p[0])):
        if (x, y) not in cells:
            continue
        seed = (1664525 * seed + 1013904223) & 0xFFFFFFFF
        choice = seed >> 16
        block = {(x, y), (x+1, y), (x, y+1), (x+1, y+1)}
        face = block <= cells
        if face:
            cells -= block
        scale = ".02" if face else ".01"
        yield f'<g transform="translate({x+margin} {y+margin}) scale({scale})">'
        if face:
            yield f'<path d="{STAMPS[5]}"/>'
            yield (f'<path d="{FACES[choice % 3]}" fill="none" stroke="{bg}" '
                   'stroke-width="6" stroke-linecap="round" stroke-linejoin="round"/>')
        else:
            right, down = (x+1, y) in cells, (x, y+1) in cells
            if right:
                yield '<path d="M42 14Q94 9 147 19L147 83Q97 92 42 85Z"/>'
            if down:
                yield '<path d="M14 42Q10 91 17 148H84Q91 96 84 42Z"/>'
            index = 3 + choice % 3 if right or down else choice % len(STAMPS)
            yield f'<path d="{STAMPS[index]}"/>'
        yield '</g>'


def render_svg(qr, palette="hearts", custom_emojis=None, seed=42, module_size=28,
               quiet_zone=4, bg="#FFFDF7", tile="#1F2937", radius=0.28, emoji_scale=0.42,
               style="emoji", label=""):
    if style not in ("emoji", "doodle", "classic", "dots"):
        raise ValueError("invalid style")
    if not 0 <= quiet_zone <= 1024 or not 1 <= module_size <= 1000000:
        raise ValueError("quiet zone must be 0..1024 and module size 1..1000000")
    if not 0 <= radius <= 0.5 or not 0 <= emoji_scale <= 1:
        raise ValueError("radius must be 0..0.5 and emoji scale 0..1")
    if not all(re.fullmatch(r"#[0-9a-fA-F]{3}(?:[0-9a-fA-F]{3})?", c) for c in (bg, tile)):
        raise ValueError("colors must be #RGB or #RRGGBB")
    source = PALETTES[palette] if custom_emojis is None else custom_emojis
    emojis = [escape(s.strip()) for s in source.split(",") if s.strip()]
    if not emojis or re.search(r"[\x00-\x08\x0b\x0c\x0e-\x1f\ud800-\udfff\ufffe\uffff]", source):
        raise ValueError("provide at least one XML-safe emoji")
    n = len(qr.matrix) + 2 * quiet_zone
    px = n * module_size
    lines = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{px}" height="{px}" viewBox="0 0 {n} {n}">',
             f'<rect width="{n}" height="{n}" fill="{bg}"/>', f'<g fill="{tile}">']
    if style == "doodle":
        lines.extend(doodles(qr, quiet_zone, seed, bg))
    for y, row in enumerate(qr.matrix, quiet_zone):
        for x, dark in enumerate(row, quiet_zone):
            if not dark:
                continue
            fixed = qr.function[y-quiet_zone][x-quiet_zone]
            if style == "doodle" and not fixed:
                continue
            if style == "dots" and not fixed:
                lines.append(f'<circle cx="{x}.5" cy="{y}.5" r=".48"/>')
                continue
            rounding = "" if fixed or style == "classic" else f' rx="{radius:.6f}"'
            lines.append(f'<rect x="{x}" y="{y}" width="1" height="1"{rounding}/>')
            if style == "emoji" and not fixed and emoji_scale:
                seed = (1664525 * seed + 1013904223) & 0xFFFFFFFF
                emoji = emojis[(seed * len(emojis)) >> 32]
                lines.append(f'<svg x="{x}" y="{y}" width="1" height="1" overflow="hidden">'
                             f'<text x=".5" y=".5" dy=".35em" text-anchor="middle" '
                             f'font-size="{emoji_scale:.6f}" font-family="Segoe UI Emoji,Apple Color Emoji,Noto Color Emoji,sans-serif">{emoji}</text></svg>')
    if label:
        if re.search(r"[\x00-\x1f\ud800-\udfff\ufffe\uffff]", label):
            raise ValueError("label must be one line of XML-safe text")
        x, y, w, h = WINDOWS[qr.version-1]
        lines.append(f'<svg x="{x+quiet_zone}" y="{y+quiet_zone}" width="{w}" height="{h}" overflow="hidden">'
                     f'<rect width="{w}" height="{h}" fill="{bg}"/>'
                     f'<text x="50%" y="50%" dy=".32em" text-anchor="middle" font-family="Tahoma,sans-serif" '
                     f'font-weight="bold" font-size="{h*.70:.2f}" textLength="{w-1}" lengthAdjust="spacingAndGlyphs">'
                     f'{escape(label)}</text></svg>')
    return "\n".join(lines + ["</g>", "</svg>", ""])


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("--text", required=True)
    parser.add_argument("--out", default="emoji_qr.svg")
    parser.add_argument("--mode", choices=("svg", "text"), default="svg")
    parser.add_argument("--style", choices=("emoji", "doodle", "classic", "dots"), default="emoji")
    parser.add_argument("--label", default="")
    parser.add_argument("--palette", choices=PALETTES, default="hearts")
    parser.add_argument("--custom-emojis")
    for flag, default in (("seed", 42), ("module-size", 28), ("quiet-zone", 4),
                          ("bg", "#FFFDF7"), ("tile", "#1F2937"), ("radius", 0.28),
                          ("emoji-scale", 0.42), ("dark-emoji", "⬛"), ("light-emoji", "⬜")):
        parser.add_argument("--" + flag, type=type(default), default=default)
    args = vars(parser.parse_args())
    try:
        qr = generate(args.pop("text"))
        out, mode = args.pop("out"), args.pop("mode")
        dark, light = args.pop("dark_emoji"), args.pop("light_emoji")
        if mode == "text":
            sys.stdout.reconfigure(encoding="utf-8")
            print(render_text(qr, args["quiet_zone"], dark, light))
        else:
            Path(out).write_text(render_svg(qr, **args), encoding="utf-8", newline="\n")
    except (ValueError, OSError) as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    main()
