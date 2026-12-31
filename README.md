# qrmoji

Generate an SVG or a copyable emoji grid entirely offline. The Python 3.11+ module and Rust 2021 binary each implement the encoder with their standard library. No package downloads, web fonts, image libraries, or network services are used.

## Offline studio

Open `qrmoji.html` directly in a modern browser. The Persian interface includes a standalone JavaScript encoder, needs no server and makes no network requests. Choose text, web link, Wi-Fi, vCard, phone, SMS, email, coordinates, WhatsApp or Telegram. A scanner decides which action to offer. A Wi-Fi QR contains the actual credentials, so share it only with intended recipients.

Choose a short visible label or large lettering made from the two tones of the QR grid. Lettering uses at least version 7 for detail. The underlying QR stays square. Activate the pen to draw with a pointer or touch, adjust width and color, undo strokes or clear the drawing. The pen and large lettering tint dark and light data cells separately. Colors are adjusted for contrast. Export PNG to freeze the appearance of fonts and emojis or SVG for a scalable graphic. Refreshing the page clears the drawing.

## Quick start

Run these commands from the repository root. Quote hex colors and text containing shell punctuation.

### Python

```sh
python python/emoji_qr.py --text "سلام | https://example.org" --palette night --out samples/python.svg
python python/emoji_qr.py --text "Hello" --mode text --dark-emoji "🟪"
```

With the `python` directory on the import path, the module also works directly.

```python
from emoji_qr import generate, render_svg, render_text

code = generate("سلام دنیا")
print(code.version, code.mask)
svg = render_svg(code, custom_emojis="🚀,⭐,🔥", seed=7)
print(render_text(code))
```

### Rust

Use a locally installed Rust toolchain with Cargo and a platform linker.

```sh
cargo run --offline --manifest-path rust/Cargo.toml -- --text "سلام | https://example.org" --palette night --out samples/rust.svg
cargo run --offline --manifest-path rust/Cargo.toml -- --text "Hello" --mode text --dark-emoji "🟪"
cargo build --offline --release --manifest-path rust/Cargo.toml
```

The release binary is `rust/target/release/emoji_qr` (add `.exe` on Windows). Pass the flags directly when using the binary.

## Shared options

| Flag | Default | Meaning |
| --- | --- | --- |
| `--text` | required | Text or URL, up to 1273 UTF-8 bytes |
| `--mode` | `svg` | Write an SVG file or use `text` to print a grid to stdout |
| `--out` | `emoji_qr.svg` | SVG destination, overwritten if it exists |
| `--style` | `emoji` | SVG style, one of `emoji`, `classic`, `dots`, `doodle` |
| `--label` | empty | Short visible SVG label, independent of the encoded text |
| `--palette` | `hearts` | Choose `hearts`, `animals`, `fruits`, or `night` |
| `--custom-emojis` | unset | Comma-separated override, e.g. `"🚀,⭐,🔥"` |
| `--seed` | `42` | Integer for the 32-bit linear congruential generator |
| `--module-size` | `28` | Pixels per module, 1–1,000,000 |
| `--quiet-zone` | `4` | Empty modules on each side, 0–1024 |
| `--bg` | `#FFFDF7` | Background in #RGB or #RRGGBB |
| `--tile` | `#1F2937` | Dark module color in the same format |
| `--radius` | `0.28` | Corner radius as a fraction of module width, 0–0.5 |
| `--emoji-scale` | `0.42` | Font size as a fraction of module width, 0–1. Zero hides emojis |
| `--dark-emoji` | ⬛ | Dark cell in text mode |
| `--light-emoji` | ⬜ | Light cell in text mode |

The seed changes only the decoration. Text mode uses the same two symbols throughout. Use equal-width symbols and disable line wrapping when copying a grid.

## Encoding and scannability

Byte mode stores raw UTF-8 without a BOM or ECI header. Readers that assume a legacy character set may misinterpret Unicode. Versions 1 through 40 are supported at level H. The first ten hold **7, 14, 24, 34, 44, 58, 64, 84, 98, and 119 bytes**, respectively. The encoder picks the smallest size that fits.

Each block gets Reed–Solomon parity over GF(256) with polynomial `0x11D`. The encoder interleaves blocks, places BCH format and version information, and scores all eight masks for long runs, uniform blocks, finder-like sequences, and dark/light balance. Ties favor the lower mask number.

Square function modules preserve the finders, separators, alignment marks, timing tracks, fixed dark module, and metadata. Each decorated dark module retains a dark base and clips its emoji to the cell. Level H can recover roughly 30% of codewords under favorable conditions. Damage concentrated in one block or on a finder can still prevent scanning.

Keep at least four light modules around the code and use strong contrast. Emoji fonts vary across devices. Test the final image at its intended size with a phone. If scanning is unreliable, reduce `--emoji-scale` and `--radius`, or set both to zero for square monochrome modules.

### Separate display and scan text

```sh
python python/emoji_qr.py --text "Have a wonderful day" --label "Hello" --style classic --out greeting.svg
cargo run --offline --manifest-path rust/Cargo.toml -- --text "Have a wonderful day" --label "Hello" --style dots --out greeting-rust.svg
```

The visible label is decorative. It does not encrypt the payload. Its position shifts away from alignment marks. The window is sized to leave at least two correctable codeword errors per block after counting every codeword touched by the label. Printing, focus and styling can consume that margin. Test actual scans before sharing.

## Verification

```sh
python -m unittest discover -s python -v
cargo test --offline --manifest-path rust/Cargo.toml
python verify.py
```

The last command runs both suites, regenerates the two samples, parses their XML, compares the SVG bytes, and compares text grids at the capacity of all 40 versions.
