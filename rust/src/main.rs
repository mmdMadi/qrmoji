use std::{env, fmt::Write, fs, process};

// Data codewords, RS block count, parity bytes per block, alignment centers.
const SPECS: [(usize, usize, usize, &[usize]); 40] = [
    (9, 1, 17, &[]),
    (16, 1, 28, &[6, 18]),
    (26, 2, 22, &[6, 22]),
    (36, 4, 16, &[6, 26]),
    (46, 4, 22, &[6, 30]),
    (60, 4, 28, &[6, 34]),
    (66, 5, 26, &[6, 22, 38]),
    (86, 6, 26, &[6, 24, 42]),
    (100, 8, 24, &[6, 26, 46]),
    (122, 8, 28, &[6, 28, 50]),
    (140, 11, 24, &[6, 30, 54]),
    (158, 11, 28, &[6, 32, 58]),
    (180, 16, 22, &[6, 34, 62]),
    (197, 16, 24, &[6, 26, 46, 66]),
    (223, 18, 24, &[6, 26, 48, 70]),
    (253, 16, 30, &[6, 26, 50, 74]),
    (283, 19, 28, &[6, 30, 54, 78]),
    (313, 21, 28, &[6, 30, 56, 82]),
    (341, 25, 26, &[6, 30, 58, 86]),
    (385, 25, 28, &[6, 34, 62, 90]),
    (406, 25, 30, &[6, 28, 50, 72, 94]),
    (442, 34, 24, &[6, 26, 50, 74, 98]),
    (464, 30, 30, &[6, 30, 54, 78, 102]),
    (514, 32, 30, &[6, 28, 54, 80, 106]),
    (538, 35, 30, &[6, 32, 58, 84, 110]),
    (596, 37, 30, &[6, 30, 58, 86, 114]),
    (628, 40, 30, &[6, 34, 62, 90, 118]),
    (661, 42, 30, &[6, 26, 50, 74, 98, 122]),
    (701, 45, 30, &[6, 30, 54, 78, 102, 126]),
    (745, 48, 30, &[6, 26, 52, 78, 104, 130]),
    (793, 51, 30, &[6, 30, 56, 82, 108, 134]),
    (845, 54, 30, &[6, 34, 60, 86, 112, 138]),
    (901, 57, 30, &[6, 30, 58, 86, 114, 142]),
    (961, 60, 30, &[6, 34, 62, 90, 118, 146]),
    (986, 63, 30, &[6, 30, 54, 78, 102, 126, 150]),
    (1054, 66, 30, &[6, 24, 50, 76, 102, 128, 154]),
    (1096, 70, 30, &[6, 28, 54, 80, 106, 132, 158]),
    (1142, 74, 30, &[6, 32, 58, 84, 110, 136, 162]),
    (1222, 77, 30, &[6, 26, 54, 82, 110, 138, 166]),
    (1276, 81, 30, &[6, 30, 58, 86, 114, 142, 170]),
];

fn gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut result = 0;
    while b != 0 {
        if b & 1 != 0 {
            result ^= a;
        }
        // Reduction by 0x11D after the high bit falls off.
        a = (a << 1) ^ if a & 128 != 0 { 0x1d } else { 0 };
        b >>= 1;
    }
    result
}

fn parity(data: &[u8], degree: usize) -> Vec<u8> {
    let mut generator = vec![1];
    let mut root = 1;
    for _ in 0..degree {
        generator.push(0);
        for i in (1..generator.len()).rev() {
            let term = gf_mul(generator[i - 1], root);
            generator[i] ^= term;
        }
        root = gf_mul(root, 2);
    }
    let mut work = data.to_vec();
    work.resize(data.len() + degree, 0);
    for i in 0..data.len() {
        let factor = work[i];
        for (j, &coefficient) in generator.iter().enumerate() {
            work[i + j] ^= gf_mul(coefficient, factor);
        }
    }
    work.split_off(data.len())
}

fn encode(text: &str) -> Result<(usize, Vec<u8>), String> {
    let len = text.len();
    for (i, &(size, _, _, _)) in SPECS.iter().enumerate() {
        let overhead = if i >= 9 { 3 } else { 2 };
        if len + overhead > size {
            continue;
        }
        // Mode and byte count leave a half byte for the first payload nibble.
        let mut data = if i >= 9 {
            vec![0x40 | (len >> 12) as u8, (len >> 4) as u8]
        } else {
            vec![0x40 | (len >> 4) as u8]
        };
        let mut high = (len as u8) << 4;
        for byte in text.bytes() {
            data.push(high | (byte >> 4));
            high = byte << 4;
        }
        data.push(high);
        let pads = size - data.len();
        data.extend([0xec, 0x11].into_iter().cycle().take(pads));
        return Ok((i + 1, data));
    }
    Err(format!("{len} UTF-8 bytes exceeds QR-H version 40 limit of 1273 bytes"))
}

fn interleave(version: usize, data: &[u8]) -> Vec<u8> {
    let (size, blocks, degree, _) = SPECS[version - 1];
    let mut chunks = Vec::new();
    let mut checks = Vec::new();
    let mut start = 0;
    for i in 0..blocks {
        let end = start + size / blocks + (i >= blocks - size % blocks) as usize;
        let chunk = &data[start..end];
        chunks.push(chunk);
        checks.push(parity(chunk, degree));
        start = end;
    }
    let mut out = Vec::new();
    for i in 0..=size / blocks {
        for chunk in &chunks {
            if i < chunk.len() {
                out.push(chunk[i]);
            }
        }
    }
    for i in 0..degree {
        for check in &checks {
            out.push(check[i]);
        }
    }
    out
}

type Grid = Vec<Vec<u8>>;
const FREE: u8 = 2;

fn bch(value: u32, polynomial: u32) -> u32 {
    let shifted = value << (31 - polynomial.leading_zeros());
    let mut rem = shifted;
    while rem.leading_zeros() <= polynomial.leading_zeros() {
        rem ^= polynomial << (polynomial.leading_zeros() - rem.leading_zeros());
    }
    shifted | rem
}

fn format_info(grid: &mut Grid, mask: usize) {
    let n = grid.len();
    let bits = bch(16 | mask as u32, 0x537) ^ 0x5412;
    for i in 0..15 {
        let bit = ((bits >> i) & 1) as u8;
        if i < 8 {
            grid[i + (i >= 6) as usize][8] = bit;
            grid[8][n - 1 - i] = bit;
        } else {
            grid[8][if i == 8 { 7 } else { 14 - i }] = bit;
            grid[n - 15 + i][8] = bit;
        }
    }
    grid[n - 8][8] = 1;
}

fn patterns(version: usize) -> Grid {
    let n = 17 + 4 * version;
    let mut grid = vec![vec![FREE; n]; n];
    for i in 0..n {
        grid[i][6] = 1 - (i % 2) as u8;
        grid[6][i] = grid[i][6];
    }
    for (x, y) in [(3usize, 3usize), (n - 4, 3), (3, n - 4)] {
        for j in y.saturating_sub(4)..n.min(y + 5) {
            for i in x.saturating_sub(4)..n.min(x + 5) {
                grid[j][i] = matches!(i.abs_diff(x).max(j.abs_diff(y)), 0 | 1 | 3) as u8;
            }
        }
    }
    let centers = SPECS[version - 1].3;
    for &x in centers {
        for &y in centers {
            if [(6, 6), (6, n - 7), (n - 7, 6)].contains(&(x, y)) {
                continue;
            }
            for j in y - 2..=y + 2 {
                for i in x - 2..=x + 2 {
                    grid[j][i] = (i.abs_diff(x).max(j.abs_diff(y)) != 1) as u8;
                }
            }
        }
    }
    format_info(&mut grid, 0);
    if version >= 7 {
        let bits = bch(version as u32, 0x1f25);
        for i in 0..18 {
            let (x, y) = (n - 11 + i % 3, i / 3);
            grid[y][x] = ((bits >> i) & 1) as u8;
            grid[x][y] = grid[y][x];
        }
    }
    grid
}

fn mask_at(m: usize, x: usize, y: usize) -> u8 {
    let p = x * y;
    let value = match m {
        0 => (x + y) % 2,
        1 => y % 2,
        2 => x % 3,
        3 => (x + y) % 3,
        4 => (y / 2 + x / 3) % 2,
        5 => p % 2 + p % 3,
        6 => (p % 2 + p % 3) % 2,
        7 => ((x + y) % 2 + p % 3) % 2,
        _ => unreachable!(),
    };
    (value == 0) as u8
}

fn line_score(line: &[u8]) -> usize {
    let mut runs = vec![0usize];
    let mut color = 0;
    for &cell in line {
        if cell != color {
            runs.push(0);
            color = cell;
        }
        *runs.last_mut().unwrap() += 1;
    }
    let mut score: usize = runs.iter().filter(|&&k| k >= 5).map(|&k| k - 2).sum();
    if color == 1 {
        runs.push(0);
    }
    // Treat the light margin as an extension of the first and last runs.
    runs[0] += line.len();
    *runs.last_mut().unwrap() += line.len();
    for w in runs.windows(7).step_by(2) {
        let k = w[1];
        if w[2] == k && w[3] == 3 * k && w[4] == k && w[5] == k {
            if w[0] >= 4 * k && w[6] >= k { score += 40; }
            if w[6] >= 4 * k && w[0] >= k { score += 40; }
        }
    }
    score
}

fn penalty(grid: &Grid) -> usize {
    let n = grid.len();
    let mut score = 0;
    let mut dark = 0usize;
    for i in 0..n {
        let col: Vec<_> = grid.iter().map(|row| row[i]).collect();
        score += line_score(&grid[i]) + line_score(&col);
        for j in 0..n {
            let v = grid[i][j];
            dark += v as usize;
            if i > 0 && j > 0 && v == grid[i-1][j] && v == grid[i][j-1]
                && v == grid[i-1][j-1] {
                score += 3;
            }
        }
    }
    score + 10 * ((20 * dark).abs_diff(10 * n * n) / (n * n))
}

struct Qr {
    matrix: Grid,
    reserved: Grid,
}

fn generate(text: &str) -> Result<Qr, String> {
    let (version, data) = encode(text)?;
    let stream = interleave(version, &data);
    let reserved = patterns(version);
    let n = reserved.len();
    let mut cells = Vec::new();
    let (mut right, mut upward) = (n - 1, true);
    while right > 0 {
        if right == 6 { right -= 1; }
        for j in 0..n {
            let y = if upward { n - 1 - j } else { j };
            for x in [right, right - 1] {
                if reserved[y][x] == FREE {
                    let i = cells.len();
                    let byte = stream.get(i / 8).copied().unwrap_or(0);
                    cells.push((x, y, (byte >> (7 - i % 8)) & 1));
                }
            }
        }
        upward = !upward;
        right = right.saturating_sub(2);
    }
    assert_eq!(cells.len() / 8, stream.len());
    let mut grid = reserved.clone();
    let mut matrix = Vec::new();
    let mut best = usize::MAX;
    for mask in 0..8 {
        for &(x, y, bit) in &cells {
            grid[y][x] = bit ^ mask_at(mask, x, y);
        }
        format_info(&mut grid, mask);
        let score = penalty(&grid);
        if score < best {
            best = score;
            matrix.clone_from(&grid);
        }
    }
    Ok(Qr { matrix, reserved })
}

// x, y, width and height in modules, excluding the quiet zone.
const WINDOWS: [(usize, usize, usize, usize); 40] = [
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
];

struct Options {
    label: String,
    text: String,
    out: String,
    mode: String,
    style: String,
    palette: String,
    custom: Option<String>,
    seed: u32,
    size: usize,
    quiet: usize,
    bg: String,
    tile: String,
    radius: f64,
    scale: f64,
    dark: String,
    light: String,
}

fn palette(name: &str) -> Result<&'static str, String> {
    match name {
        "hearts" => Ok("❤️,💜,💙,💚,💖"),
        "animals" => Ok("🐶,🐱,🦊,🐼,🐸"),
        "fruits" => Ok("🍎,🍋,🍉,🍇,🍓"),
        "night" => Ok("🌙,⭐,🪐,🌠,✨"),
        _ => Err("palette must be hearts, animals, fruits or night".into()),
    }
}

fn parse(args: impl Iterator<Item = String>) -> Result<Options, String> {
    let mut opts = Options {
        label: String::new(),
        text: String::new(),
        out: "emoji_qr.svg".into(),
        mode: "svg".into(),
        style: "emoji".into(),
        palette: "hearts".into(),
        custom: None,
        seed: 42,
        size: 28,
        quiet: 4,
        bg: "#FFFDF7".into(),
        tile: "#1F2937".into(),
        radius: 0.28,
        scale: 0.42,
        dark: "⬛".into(),
        light: "⬜".into(),
    };
    let mut args = args;
    let mut has_text = false;
    while let Some(arg) = args.next() {
        if arg == "--help" || arg == "-h" {
            println!("emoji_qr --text TEXT [--out FILE] [--mode svg|text] [--style emoji|doodle|dots|classic] [--label TEXT]
  --palette hearts|animals|fruits|night  --custom-emojis LIST  --seed INT
  --module-size INT  --quiet-zone INT  --bg HEX  --tile HEX
  --radius 0..0.5  --emoji-scale 0..1  --dark-emoji STR  --light-emoji STR");
            process::exit(0);
        }
        let (flag, value) = match arg.split_once('=') {
            Some((flag, v)) => (flag, v.to_owned()),
            None => (arg.as_str(), args.next().ok_or_else(|| format!("missing value for {arg}"))?),
        };
        let invalid = |_: std::num::ParseIntError| format!("invalid integer for {flag}");
        match flag {
            "--text" => { opts.text = value; has_text = true; }
            "--out" => opts.out = value,
            "--label" => opts.label = value,
            "--style" => opts.style = value,
            "--mode" => opts.mode = value,
            "--palette" => opts.palette = value,
            "--custom-emojis" => opts.custom = Some(value),
            "--seed" => opts.seed = value.parse::<i64>().map_err(invalid)? as u32,
            "--module-size" => opts.size = value.parse().map_err(invalid)?,
            "--quiet-zone" => opts.quiet = value.parse().map_err(invalid)?,
            "--bg" => opts.bg = value,
            "--tile" => opts.tile = value,
            "--radius" => opts.radius = value.parse().map_err(|_| "invalid radius")?,
            "--emoji-scale" => opts.scale = value.parse().map_err(|_| "invalid emoji scale")?,
            "--dark-emoji" => opts.dark = value,
            "--light-emoji" => opts.light = value,
            _ => return Err(format!("unknown option {flag}")),
        }
    }
    if !has_text { return Err("--text is required".into()); }
    if opts.mode != "svg" && opts.mode != "text" {
        return Err("mode must be svg or text".into());
    }
    if !matches!(opts.style.as_str(), "emoji" | "doodle" | "classic" | "dots") {
        return Err("invalid style".into());
    }
    palette(&opts.palette)?;
    if opts.quiet > 1024 || !(1..=1_000_000).contains(&opts.size) {
        return Err("quiet zone must be 0..1024 and module size 1..1000000".into());
    }
    if !(0.0..=0.5).contains(&opts.radius) || !(0.0..=1.0).contains(&opts.scale) {
        return Err("radius must be 0..0.5 and emoji scale 0..1".into());
    }
    for color in [&opts.bg, &opts.tile] {
        if !color.starts_with('#') || !matches!(color.len(), 4 | 7)
            || !color.bytes().skip(1).all(|b| b.is_ascii_hexdigit()) {
            return Err("colors must be #RGB or #RRGGBB".into());
        }
    }
    Ok(opts)
}

fn render_text(qr: &Qr, opts: &Options) -> String {
    let q = opts.quiet;
    let n = qr.matrix.len() + 2 * q;
    let mut out = String::new();
    for y in 0..n {
        for x in 0..n {
            let dark = x >= q && y >= q && x < n-q && y < n-q
                && qr.matrix[y-q][x-q] == 1;
            out.push_str(if dark { &opts.dark } else { &opts.light });
        }
        out.push('\n');
    }
    out
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
        .replace('"', "&quot;").replace('\'', "&#x27;")
}

// 100 drawing units per stamp. A face occupies four dark data cells.
const STAMPS: [&str; 6] = [
    "M4 36C3 9 38-8 51 18C80-9 106 18 94 45Q90 67 49 96Q4 63 4 36Z",
    "M38 15Q50-9 64 19Q102 6 86 40Q111 57 80 69Q86 103 52 87Q24 107 21 77Q-8 75 12 47Q-6 17 38 15Z",
    "M50 2L68 27L98 33L81 60L83 92L50 81L17 95L20 62L2 36L33 28Z",
    "M8 29Q12 1 52 6Q96 3 95 48Q100 92 58 94Q4 100 8 62Z",
    "M4 48Q4 4 46 3C111-1 113 91 56 97Q6 101 4 48Z",
    "M7 27Q8 5 33 7L77 4Q98 5 94 38L97 75Q93 100 63 93L22 97Q1 92 7 65Z",
];
const FACES: [&str; 3] = [
    "M23 39Q23 32 25 31M72 30L73 39M29 61Q50 88 72 59",
    "M17 37L33 34M68 32L80 37M38 64Q44 73 50 64Q55 73 63 63M9 54L26 57M75 55L91 52",
    "M18 29L32 42M31 28L19 43M69 27L82 41M81 26L70 42M29 67Q38 59 49 67T71 66",
];

fn doodles(out: &mut String, qr: &Qr, opts: &Options) {
    let n = qr.matrix.len();
    let mut cells = vec![vec![false; n + 1]; n + 1];
    for (y, row) in qr.matrix.iter().enumerate() {
        for (x, &v) in row.iter().enumerate() {
            cells[y][x] = v == 1 && qr.reserved[y][x] == FREE;
        }
    }
    let mut seed = opts.seed;
    for y in 0..n {
        for x in 0..n {
            if !cells[y][x] { continue; }
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let choice = (seed >> 16) as usize;
            let right = cells[y][x + 1];
            let down = cells[y + 1][x];
            let face = right && down && cells[y + 1][x + 1];
            let scale = if face { ".02" } else { ".01" };
            writeln!(out, r#"<g transform="translate({} {}) scale({scale})">"#,
                     x + opts.quiet, y + opts.quiet).unwrap();
            if face {
                cells[y][x + 1] = false;
                cells[y + 1][x] = false;
                cells[y + 1][x + 1] = false;
                writeln!(out, r#"<path d="{}"/>"#, STAMPS[5]).unwrap();
                writeln!(out, r#"<path d="{}" fill="none" stroke="{}" stroke-width="6" stroke-linecap="round" stroke-linejoin="round"/>"#, FACES[choice % 3], opts.bg).unwrap();
            } else {
                if right {
                    writeln!(out, r#"<path d="M42 14Q94 9 147 19L147 83Q97 92 42 85Z"/>"#).unwrap();
                }
                if down {
                    writeln!(out, r#"<path d="M14 42Q10 91 17 148H84Q91 96 84 42Z"/>"#).unwrap();
                }
                let index = if right || down { 3 + choice % 3 } else { choice % STAMPS.len() };
                writeln!(out, r#"<path d="{}"/>"#, STAMPS[index]).unwrap();
            }
            out.push_str("</g>\n");
        }
    }
}

fn render_svg(qr: &Qr, opts: &Options) -> Result<String, String> {
    let source = opts.custom.as_deref().unwrap_or(palette(&opts.palette)?);
    let emojis: Vec<_> = source.split(',').map(str::trim)
        .filter(|s| !s.is_empty()).map(escape).collect();
    if emojis.is_empty() || source.chars().any(|c| matches!(c,
        '\0'..='\x08' | '\x0b' | '\x0c' | '\x0e'..='\x1f' | '\u{fffe}' | '\u{ffff}')) {
        return Err("provide at least one XML-safe emoji".into());
    }
    let n = qr.matrix.len() + 2 * opts.quiet;
    let px = n * opts.size;
    let mut out = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{px}" height="{px}" viewBox="0 0 {n} {n}">
<rect width="{n}" height="{n}" fill="{}"/>
<g fill="{}">
"#, opts.bg, opts.tile);
    if opts.style == "doodle" { doodles(&mut out, qr, opts); }
    let rounding = format!(r#" rx="{:.6}""#, opts.radius);
    let mut seed = opts.seed;
    for (j, row) in qr.matrix.iter().enumerate() {
        for (i, &dark) in row.iter().enumerate() {
            if dark == 0 { continue; }
            let (x, y) = (i + opts.quiet, j + opts.quiet);
            let fixed = qr.reserved[j][i] != FREE;
            if !fixed && opts.style == "doodle" { continue; }
            if !fixed && opts.style == "dots" {
                writeln!(out, r#"<circle cx="{x}.5" cy="{y}.5" r=".48"/>"#).unwrap();
                continue;
            }
            let rx = if fixed || opts.style == "classic" { "" } else { rounding.as_str() };
            writeln!(out, r#"<rect x="{x}" y="{y}" width="1" height="1"{rx}/>"#).unwrap();
            if opts.style == "emoji" && !fixed && opts.scale != 0.0 {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let index = (u64::from(seed) * emojis.len() as u64) >> 32;
                let emoji = &emojis[index as usize];
                writeln!(out, r#"<svg x="{x}" y="{y}" width="1" height="1" overflow="hidden"><text x=".5" y=".5" dy=".35em" text-anchor="middle" font-size="{:.6}" font-family="Segoe UI Emoji,Apple Color Emoji,Noto Color Emoji,sans-serif">{emoji}</text></svg>"#, opts.scale).unwrap();
            }
        }
    }
    if !opts.label.is_empty() {
        if opts.label.chars().any(|c| c < ' ' || matches!(c, '\u{fffe}' | '\u{ffff}')) {
            return Err("label must be one line of XML-safe text".into());
        }
        let (x, y, w, h) = WINDOWS[(qr.matrix.len() - 21) / 4];
        writeln!(out, r#"<svg x="{}" y="{}" width="{w}" height="{h}" overflow="hidden"><rect width="{w}" height="{h}" fill="{}"/><text x="50%" y="50%" dy=".32em" text-anchor="middle" font-family="Tahoma,sans-serif" font-weight="bold" font-size="{:.2}" textLength="{}" lengthAdjust="spacingAndGlyphs">{}</text></svg>"#,
                 x + opts.quiet, y + opts.quiet, opts.bg, h as f64 * 0.70, w - 1, escape(&opts.label)).unwrap();
    }
    out.push_str("</g>\n</svg>\n");
    Ok(out)
}

fn run() -> Result<(), String> {
    let opts = parse(env::args().skip(1))?;
    let qr = generate(&opts.text)?;
    if opts.mode == "text" {
        print!("{}", render_text(&qr, &opts));
    } else {
        fs::write(&opts.out, render_svg(&qr, &opts)?).map_err(|e| format!("{}: {e}", opts.out))?;
    }
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error}");
        process::exit(2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options() -> Options {
        parse(["--text", "سلام"].into_iter().map(String::from)).unwrap()
    }

    #[test]
    fn field_and_parity() {
        assert_eq!(gf_mul(128, 2), 0x1d);
        assert_eq!(gf_mul(0x53, 0xca), 0x8f);
        let data = [32, 91, 11, 120, 209, 114, 220, 77, 67, 64, 236, 17, 236, 17, 236, 17];
        assert_eq!(parity(&data, 10), [196, 35, 39, 119, 235, 215, 231, 226, 93, 23]);
    }

    #[test]
    fn byte_mode() {
        assert_eq!(encode("A").unwrap().1, [0x40, 0x14, 0x10, 236, 17, 236, 17, 236, 17]);
        let (v, bytes) = encode("سلام").unwrap();
        assert_eq!(v, 2);
        assert_eq!(bytes, [0x40, 0x8d, 0x8b, 0x3d, 0x98, 0x4d, 0x8a, 0x7d,
                           0x98, 0x50, 236, 17, 236, 17, 236, 17]);
        assert_eq!(&encode(&"a".repeat(119)).unwrap().1[..3], &[0x40, 7, 0x76]);
    }

    #[test]
    fn versions_and_finders() {
        let limits = [
            7, 14, 24, 34, 44, 58, 64, 84, 98, 119, 137, 155, 177, 194, 220, 250,
            280, 310, 338, 382, 403, 439, 461, 511, 535, 593, 625, 658, 698, 742,
            790, 842, 898, 958, 983, 1051, 1093, 1139, 1219, 1273,
        ];
        for (i, limit) in limits.into_iter().enumerate() {
            let text = "x".repeat(limit);
            assert_eq!(encode(&text).unwrap().0, i + 1);
            let code = generate(&text).unwrap();
            let n = 21 + 4 * i;
            assert_eq!(code.matrix.len(), n);
            assert!(code.matrix.iter().all(|row| row.len() == n));
            for (x, y) in [(0, 0), (n - 7, 0), (0, n - 7)] {
                for j in 0usize..7 {
                    for k in 0usize..7 {
                        let dark = j.abs_diff(3).max(k.abs_diff(3)) != 2;
                        assert_eq!(code.matrix[y+j][x+k], dark as u8);
                        assert_ne!(code.reserved[y+j][x+k], FREE);
                    }
                }
            }
            assert_eq!(&code.matrix[7][..8], &[0; 8]);
            assert_eq!(code.matrix[n-8][8], 1);
            if i < 39 {
                assert_eq!(encode(&"x".repeat(limit + 1)).unwrap().0, i + 2);
            }
        }
        assert!(encode(&"🚀".repeat(319)).unwrap_err().contains("1273"));
    }

    #[test]
    fn label_and_payload_are_separate() {
        let mut opts = options();
        opts.label = "<hello>".into();
        let code = generate("different payload").unwrap();
        for mode in ["dots", "classic", "emoji", "doodle"] {
            opts.style = mode.into();
            let xml = render_svg(&code, &opts).unwrap();
            assert!(xml.contains("&lt;hello&gt;"));
            assert!(!xml.contains("different payload"));
        }
    }

    #[test]
    fn bch_vectors() {
        assert_eq!(bch(16, 0x537) ^ 0x5412, 0x1689);
        assert_eq!(bch(7, 0x1f25), 0x7c94);
    }

    #[test]
    fn text_margin() {
        let grid = render_text(&generate("abc").unwrap(), &options());
        assert_eq!(grid.lines().count(), 29);
        for (y, row) in grid.lines().enumerate() {
            assert_eq!(row.chars().count(), 29);
            for (x, cell) in row.chars().enumerate() {
                if !(4..25).contains(&x) || !(4..25).contains(&y) {
                    assert_eq!(cell, '⬜');
                }
            }
        }
    }

    #[test]
    fn deterministic_shuffle() {
        let mut opts = options();
        let qr = generate(&opts.text).unwrap();
        let svg = render_svg(&qr, &opts).unwrap();
        assert_eq!(svg, render_svg(&qr, &opts).unwrap());
        opts.seed += 1;
        assert_ne!(svg, render_svg(&qr, &opts).unwrap());
    }

    #[test]
    fn svg_structure_and_escaping() {
        let mut opts = options();
        opts.custom = Some("<&>\"'".into());
        let qr = generate("A").unwrap();
        let svg = render_svg(&qr, &opts).unwrap();
        assert!(svg.starts_with(r#"<svg xmlns="http://www.w3.org/2000/svg" width="812""#));
        assert!(svg.ends_with("</g>\n</svg>\n"));
        assert!(svg.contains(">&lt;&amp;&gt;&quot;&#x27;</text>"));
        assert_eq!(svg.matches("<svg ").count(), svg.matches("</svg>").count());
        for (y, row) in qr.matrix.iter().enumerate() {
            for (x, &bit) in row.iter().enumerate() {
                let tag = format!(r#"<svg x="{}" y="{}""#, x + 4, y + 4);
                assert_eq!(svg.contains(tag.as_str()), bit == 1 && qr.reserved[y][x] == FREE);
            }
        }
        opts.custom = Some("\0".into());
        assert!(render_svg(&qr, &opts).is_err());
    }
}
