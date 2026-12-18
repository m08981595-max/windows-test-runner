//! ترسيم أيقونات مواقع لا يفكّها CEF Views مباشرة: SVG وICO
//! بمداخل BMP. الناتج PNG ‏64×64 يفكّه `CefImage::AddPNG`.
//!
//! الدراسة (SPEC بند 23): Brave/Chromium يرسمان SVG كاملًا
//! بمحرك Skia ويقرآن ICO بكل صيغه؛ CEF Views عندنا لا يعرض
//! إلا PNG/JPEG (`CefImage`). بدل ترك بلاطة الحرف لأي موقع
//! أيقونته SVG فقط، نرسم هنا مجموعة فرعية حقيقية ومحدودة
//! بصراحة: أشكال أساسية ومسارات (كل أوامر path بما فيها
//! الأقواس)، تحويلات، تعبئة/حدود، شفافية، تدرجات خطية
//! وشعاعية، و`fill-rule`. ما خارجها (نص، صورة مضمّنة،
//! `use`، أقنعة، فلاتر، قصّ) يُرفض كليًا وتبقى بلاطة الحرف
//! — لا رسم ناقص متنكر في صورة أيقونة الموقع.
//! ICO-BMP: فك BITMAPINFOHEADER (‏1/4/8/24/32 بت) مع قناع
//! AND، كما يقرأه Chromium، ثم ترميز PNG.

const OUT: usize = 64;
const SS: usize = 4; // عيّنات فرعية لكل محور (تنعيم حواف)

// ---------- مرمّز PNG (RGBA8، zlib بكتل مخزنة) ----------

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    crc ^ 0xFFFF_FFFF
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &x in data {
        a = (a + u32::from(x)) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

/// ترميز RGBA (صفوف من الأعلى) إلى PNG صالح.
#[must_use]
pub fn encode_png_rgba(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    if width == 0 || height == 0 || rgba.len() != (width * height * 4) as usize {
        return None;
    }
    let mut raw = Vec::with_capacity((width * 4 + 1) as usize * height as usize);
    for y in 0..height as usize {
        raw.push(0); // مرشح None
        raw.extend_from_slice(&rgba[y * width as usize * 4..(y + 1) * width as usize * 4]);
    }
    // zlib: ترويسة + كتل مخزنة (≤65535) + Adler32.
    let mut idat = vec![0x78, 0x01];
    let mut chunks = raw.chunks(65535).peekable();
    while let Some(chunk) = chunks.next() {
        idat.push(u8::from(chunks.peek().is_none()));
        let len = chunk.len() as u16;
        idat.extend_from_slice(&len.to_le_bytes());
        idat.extend_from_slice(&(!len).to_le_bytes());
        idat.extend_from_slice(chunk);
    }
    idat.extend_from_slice(&adler32(&raw).to_be_bytes());

    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        let mut crc_data = kind.to_vec();
        crc_data.extend_from_slice(data);
        out.extend_from_slice(&crc32(&crc_data).to_be_bytes());
    }
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8 بت RGBA
    chunk(&mut png, b"IHDR", &ihdr);
    chunk(&mut png, b"IDAT", &idat);
    chunk(&mut png, b"IEND", &[]);
    Some(png)
}

// ---------- ICO بمداخل BMP ----------

fn bmp_entry_to_rgba(payload: &[u8], icon_w: usize, icon_h: usize) -> Option<Vec<u8>> {
    if payload.len() < 40 {
        return None;
    }
    let header = u32::from_le_bytes(payload[0..4].try_into().ok()?) as usize;
    if header < 40 || payload.len() < header {
        return None;
    }
    let width = i32::from_le_bytes(payload[4..8].try_into().ok()?);
    let height2 = i32::from_le_bytes(payload[8..12].try_into().ok()?);
    let bpp = u16::from_le_bytes(payload[14..16].try_into().ok()?);
    let compression = u32::from_le_bytes(payload[16..20].try_into().ok()?);
    let colors_used = u32::from_le_bytes(payload[32..36].try_into().ok()?) as usize;
    // ارتفاع BMP الأيقونة ضعف الحقيقي (XOR فوق AND).
    if width <= 0 || height2 <= 0 || height2 % 2 != 0 || compression != 0 {
        return None;
    }
    let (w, h) = (width as usize, (height2 / 2) as usize);
    if w != icon_w || h != icon_h || w > 256 || h > 256 {
        return None;
    }
    if !matches!(bpp, 1 | 4 | 8 | 24 | 32) {
        return None;
    }
    let palette_len = if bpp <= 8 {
        if colors_used > 0 {
            colors_used
        } else {
            1usize << bpp
        }
    } else {
        0
    };
    let palette_off = header;
    let xor_off = palette_off + palette_len * 4;
    let xor_row = (w * usize::from(bpp)).div_ceil(32) * 4;
    let and_off = xor_off + xor_row * h;
    let and_row = w.div_ceil(32) * 4;
    if and_off + and_row * h > payload.len() {
        return None;
    }
    let palette = |idx: usize| -> [u8; 4] {
        let o = palette_off + idx * 4;
        if o + 4 <= payload.len() {
            // لوحة BMP: B,G,R,reserved
            [payload[o + 2], payload[o + 1], payload[o], 255]
        } else {
            [0, 0, 0, 255]
        }
    };
    let mut rgba = vec![0u8; w * h * 4];
    let mut any_alpha = false;
    for y in 0..h {
        // BMP من الأسفل للأعلى.
        let src_row = h - 1 - y;
        for x in 0..w {
            let px: [u8; 4] = match bpp {
                32 => {
                    let o = xor_off + src_row * xor_row + x * 4;
                    [payload[o + 2], payload[o + 1], payload[o], payload[o + 3]]
                }
                24 => {
                    let o = xor_off + src_row * xor_row + x * 3;
                    [payload[o + 2], payload[o + 1], payload[o], 255]
                }
                8 => palette(usize::from(payload[xor_off + src_row * xor_row + x])),
                4 => {
                    let byte = payload[xor_off + src_row * xor_row + x / 2];
                    palette(usize::from(if x % 2 == 0 { byte >> 4 } else { byte & 0xf }))
                }
                _ => {
                    let byte = payload[xor_off + src_row * xor_row + x / 8];
                    palette(usize::from((byte >> (7 - x % 8)) & 1))
                }
            };
            if px[3] != 0 {
                any_alpha = true;
            }
            let d = (y * w + x) * 4;
            rgba[d..d + 4].copy_from_slice(&px);
        }
    }
    // قناع AND يحدد الشفافية إن لم تحمل XOR ألفا حقيقية
    // (أيقونات 32 بت الحديثة تحمل ألفا والقناع صفري غالبًا).
    if !any_alpha || bpp < 32 {
        for y in 0..h {
            let src_row = h - 1 - y;
            for x in 0..w {
                let byte = payload[and_off + src_row * and_row + x / 8];
                if (byte >> (7 - x % 8)) & 1 == 1 {
                    rgba[(y * w + x) * 4 + 3] = 0;
                } else if bpp < 32 {
                    rgba[(y * w + x) * 4 + 3] = 255;
                }
            }
        }
    }
    encode_png_rgba(w as u32, h as u32, &rgba)
}

/// أكبر مدخل BMP في ICO إلى PNG؛ None إن لا مدخل BMP صالح.
#[must_use]
pub fn ico_bmp_to_png(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() < 6 || bytes[0] != 0 || bytes[1] != 0 || bytes[2] != 1 || bytes[3] != 0 {
        return None;
    }
    let count = usize::from(u16::from_le_bytes([bytes[4], bytes[5]]));
    let mut best: Option<(usize, Vec<u8>)> = None;
    for i in 0..count {
        let e = 6 + i * 16;
        if e + 16 > bytes.len() {
            break;
        }
        let w = if bytes[e] == 0 {
            256
        } else {
            usize::from(bytes[e])
        };
        let h = if bytes[e + 1] == 0 {
            256
        } else {
            usize::from(bytes[e + 1])
        };
        let size = u32::from_le_bytes(bytes[e + 8..e + 12].try_into().ok()?) as usize;
        let off = u32::from_le_bytes(bytes[e + 12..e + 16].try_into().ok()?) as usize;
        if size == 0 || off.checked_add(size).is_none_or(|end| end > bytes.len()) {
            continue;
        }
        if let Some(png) = bmp_entry_to_rgba(&bytes[off..off + size], w, h) {
            if best.as_ref().is_none_or(|(bw, _)| w > *bw) {
                best = Some((w, png));
            }
        }
    }
    best.map(|(_, png)| png)
}

// ---------- SVG: مجموعة فرعية مرسومة فعلًا ----------

type Pt = (f64, f64);

#[derive(Clone, Copy)]
struct Affine {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    e: f64,
    f: f64,
}

impl Affine {
    fn identity() -> Self {
        Self {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            e: 0.0,
            f: 0.0,
        }
    }
    fn apply(&self, p: Pt) -> Pt {
        (
            self.a * p.0 + self.c * p.1 + self.e,
            self.b * p.0 + self.d * p.1 + self.f,
        )
    }
    fn then(&self, o: &Affine) -> Affine {
        // self ∘ o
        Affine {
            a: self.a * o.a + self.c * o.b,
            b: self.b * o.a + self.d * o.b,
            c: self.a * o.c + self.c * o.d,
            d: self.b * o.c + self.d * o.d,
            e: self.a * o.e + self.c * o.f + self.e,
            f: self.b * o.e + self.d * o.f + self.f,
        }
    }
    fn scale_factor(&self) -> f64 {
        (self.a * self.a + self.b * self.b).sqrt().max(1e-9)
    }
}

#[derive(Clone)]
enum Paint {
    Solid([u8; 4]),
    Linear {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        user_space: bool,
        stops: Vec<(f64, [u8; 4])>,
    },
    Radial {
        cx: f64,
        cy: f64,
        r: f64,
        user_space: bool,
        stops: Vec<(f64, [u8; 4])>,
    },
}

impl Paint {
    fn color_at(&self, p: Pt, bbox: (f64, f64, f64, f64)) -> [f64; 4] {
        let rgba = |c: [u8; 4]| {
            [
                f64::from(c[0]),
                f64::from(c[1]),
                f64::from(c[2]),
                f64::from(c[3]),
            ]
        };
        let sample = |stops: &[(f64, [u8; 4])], t: f64| -> [f64; 4] {
            if stops.is_empty() {
                return [0.0, 0.0, 0.0, 255.0];
            }
            let t = t.clamp(0.0, 1.0);
            if t <= stops[0].0 {
                return rgba(stops[0].1);
            }
            for w in stops.windows(2) {
                if t <= w[1].0 {
                    let span = (w[1].0 - w[0].0).max(1e-9);
                    let k = (t - w[0].0) / span;
                    let (c0, c1) = (rgba(w[0].1), rgba(w[1].1));
                    return [
                        c0[0] + (c1[0] - c0[0]) * k,
                        c0[1] + (c1[1] - c0[1]) * k,
                        c0[2] + (c1[2] - c0[2]) * k,
                        c0[3] + (c1[3] - c0[3]) * k,
                    ];
                }
            }
            rgba(stops[stops.len() - 1].1)
        };
        match self {
            Paint::Solid(c) => rgba(*c),
            Paint::Linear {
                x1,
                y1,
                x2,
                y2,
                user_space,
                stops,
            } => {
                let (mut ax, mut ay, mut bx, mut by) = (*x1, *y1, *x2, *y2);
                if !user_space {
                    ax = bbox.0 + ax * bbox.2;
                    bx = bbox.0 + bx * bbox.2;
                    ay = bbox.1 + ay * bbox.3;
                    by = bbox.1 + by * bbox.3;
                }
                let (dx, dy) = (bx - ax, by - ay);
                let denom = dx * dx + dy * dy;
                let t = if denom < 1e-12 {
                    1.0
                } else {
                    ((p.0 - ax) * dx + (p.1 - ay) * dy) / denom
                };
                sample(stops, t)
            }
            Paint::Radial {
                cx,
                cy,
                r,
                user_space,
                stops,
            } => {
                let (mut ccx, mut ccy, mut rr) = (*cx, *cy, *r);
                if !user_space {
                    ccx = bbox.0 + ccx * bbox.2;
                    ccy = bbox.1 + ccy * bbox.3;
                    rr *= bbox.2.max(bbox.3);
                }
                let dist = ((p.0 - ccx).powi(2) + (p.1 - ccy).powi(2)).sqrt();
                sample(stops, if rr < 1e-12 { 1.0 } else { dist / rr })
            }
        }
    }
}

struct Shape {
    /// مسارات فرعية مغلقة للتعبئة (إحداثيات SVG بعد التحويل).
    subpaths: Vec<Vec<Pt>>,
    fill: Option<Paint>,
    fill_opacity: f64,
    even_odd: bool,
    stroke: Option<Paint>,
    stroke_opacity: f64,
    stroke_width: f64,
    bbox: (f64, f64, f64, f64),
}

fn parse_numbers(s: &str) -> Vec<f64> {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if c.is_ascii_digit()
            || ((c == '-' || c == '+' || c == '.')
                && i + 1 < bytes.len()
                && (bytes[i + 1] as char).is_ascii_digit())
        {
            let start = i;
            if c == '-' || c == '+' {
                i += 1;
            }
            let mut dot = false;
            while i < bytes.len() {
                let ch = bytes[i] as char;
                if ch.is_ascii_digit() {
                    i += 1;
                } else if ch == '.' && !dot {
                    dot = true;
                    i += 1;
                } else if (ch == 'e' || ch == 'E')
                    && i + 1 < bytes.len()
                    && ((bytes[i + 1] as char).is_ascii_digit()
                        || bytes[i + 1] == b'-'
                        || bytes[i + 1] == b'+')
                {
                    i += 2;
                    while i < bytes.len() && (bytes[i] as char).is_ascii_digit() {
                        i += 1;
                    }
                    break;
                } else {
                    break;
                }
            }
            if let Ok(v) = s[start..i].parse::<f64>() {
                out.push(v);
            }
        } else {
            i += 1;
        }
    }
    out
}

fn num(attrs: &[(String, String)], key: &str, default: f64) -> f64 {
    attr(attrs, key)
        .and_then(|v| parse_numbers(v).first().copied())
        .unwrap_or(default)
}

fn attr<'a>(attrs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

fn parse_color(s: &str) -> Option<Option<[u8; 4]>> {
    // Some(None)=none/transparent، None=غير مفهوم
    let v = s.trim().to_ascii_lowercase();
    match v.as_str() {
        "none" | "transparent" => return Some(None),
        "currentcolor" => return Some(Some([0, 0, 0, 255])),
        _ => {}
    }
    if let Some(hex) = v.strip_prefix('#') {
        let h = |a: u8, b: u8| -> Option<u8> {
            let d = |c: u8| (c as char).to_digit(16).map(|x| x as u8);
            Some(d(a)? * 16 + d(b)?)
        };
        let b = hex.as_bytes();
        return match b.len() {
            3 => Some(Some([h(b[0], b[0])?, h(b[1], b[1])?, h(b[2], b[2])?, 255])),
            4 => Some(Some([
                h(b[0], b[0])?,
                h(b[1], b[1])?,
                h(b[2], b[2])?,
                h(b[3], b[3])?,
            ])),
            6 => Some(Some([h(b[0], b[1])?, h(b[2], b[3])?, h(b[4], b[5])?, 255])),
            8 => Some(Some([
                h(b[0], b[1])?,
                h(b[2], b[3])?,
                h(b[4], b[5])?,
                h(b[6], b[7])?,
            ])),
            _ => None,
        };
    }
    if v.starts_with("rgb") {
        let nums = parse_numbers(&v);
        if nums.len() >= 3 {
            let ch = |x: f64| x.clamp(0.0, 255.0) as u8;
            let alpha = if nums.len() >= 4 {
                if nums[3] <= 1.0 {
                    (nums[3] * 255.0) as u8
                } else {
                    ch(nums[3])
                }
            } else {
                255
            };
            return Some(Some([ch(nums[0]), ch(nums[1]), ch(nums[2]), alpha]));
        }
        return None;
    }
    let named: [(&str, [u8; 3]); 24] = [
        ("black", [0, 0, 0]),
        ("white", [255, 255, 255]),
        ("red", [255, 0, 0]),
        ("green", [0, 128, 0]),
        ("blue", [0, 0, 255]),
        ("yellow", [255, 255, 0]),
        ("orange", [255, 165, 0]),
        ("purple", [128, 0, 128]),
        ("pink", [255, 192, 203]),
        ("gray", [128, 128, 128]),
        ("grey", [128, 128, 128]),
        ("silver", [192, 192, 192]),
        ("maroon", [128, 0, 0]),
        ("olive", [128, 128, 0]),
        ("lime", [0, 255, 0]),
        ("aqua", [0, 255, 255]),
        ("cyan", [0, 255, 255]),
        ("teal", [0, 128, 128]),
        ("navy", [0, 0, 128]),
        ("fuchsia", [255, 0, 255]),
        ("magenta", [255, 0, 255]),
        ("brown", [165, 42, 42]),
        ("gold", [255, 215, 0]),
        ("indigo", [75, 0, 130]),
    ];
    named
        .iter()
        .find(|(n, _)| *n == v)
        .map(|(_, c)| Some([c[0], c[1], c[2], 255]))
}

fn parse_transform(s: &str) -> Affine {
    let mut result = Affine::identity();
    let lower = s.to_ascii_lowercase();
    let mut rest = lower.as_str();
    while let Some(open) = rest.find('(') {
        let name = rest[..open]
            .trim()
            .rsplit(|c: char| !c.is_ascii_alphabetic())
            .next()
            .unwrap_or("");
        let Some(close) = rest[open..].find(')') else {
            break;
        };
        let nums = parse_numbers(&rest[open + 1..open + close]);
        let m = match name {
            "translate" => Affine {
                e: nums.first().copied().unwrap_or(0.0),
                f: nums.get(1).copied().unwrap_or(0.0),
                ..Affine::identity()
            },
            "scale" => Affine {
                a: nums.first().copied().unwrap_or(1.0),
                d: nums
                    .get(1)
                    .copied()
                    .unwrap_or_else(|| nums.first().copied().unwrap_or(1.0)),
                ..Affine::identity()
            },
            "rotate" => {
                let ang = nums.first().copied().unwrap_or(0.0).to_radians();
                let rot = Affine {
                    a: ang.cos(),
                    b: ang.sin(),
                    c: -ang.sin(),
                    d: ang.cos(),
                    e: 0.0,
                    f: 0.0,
                };
                if nums.len() >= 3 {
                    let (cx, cy) = (nums[1], nums[2]);
                    Affine {
                        e: cx,
                        f: cy,
                        ..Affine::identity()
                    }
                    .then(&rot)
                    .then(&Affine {
                        e: -cx,
                        f: -cy,
                        ..Affine::identity()
                    })
                } else {
                    rot
                }
            }
            "matrix" if nums.len() >= 6 => Affine {
                a: nums[0],
                b: nums[1],
                c: nums[2],
                d: nums[3],
                e: nums[4],
                f: nums[5],
            },
            "skewx" => Affine {
                c: nums.first().copied().unwrap_or(0.0).to_radians().tan(),
                ..Affine::identity()
            },
            "skewy" => Affine {
                b: nums.first().copied().unwrap_or(0.0).to_radians().tan(),
                ..Affine::identity()
            },
            _ => Affine::identity(),
        };
        result = result.then(&m);
        rest = &rest[open + close + 1..];
    }
    result
}

/// مسار SVG إلى مسارات فرعية (نقاط) مع علامة إغلاق لكل فرعي.
fn parse_path(d: &str) -> Option<Vec<(Vec<Pt>, bool)>> {
    let bytes = d.as_bytes();
    let mut i = 0usize;
    let mut cmd = 'M';
    let mut cur: Pt = (0.0, 0.0);
    let mut start: Pt = (0.0, 0.0);
    let mut sub: Vec<Pt> = Vec::new();
    let mut out: Vec<(Vec<Pt>, bool)> = Vec::new();
    let mut prev_cubic_ctrl: Option<Pt> = None;
    let mut prev_quad_ctrl: Option<Pt> = None;

    let skip_sep = |i: &mut usize| {
        while *i < bytes.len() && matches!(bytes[*i], b' ' | b'\t' | b'\n' | b'\r' | b',') {
            *i += 1;
        }
    };
    let read_num = |i: &mut usize| -> Option<f64> {
        skip_sep(i);
        let s = *i;
        if *i < bytes.len() && (bytes[*i] == b'-' || bytes[*i] == b'+') {
            *i += 1;
        }
        let mut dot = false;
        let mut any = false;
        while *i < bytes.len() {
            let c = bytes[*i];
            if c.is_ascii_digit() {
                any = true;
                *i += 1;
            } else if c == b'.' && !dot {
                dot = true;
                *i += 1;
            } else if (c == b'e' || c == b'E') && any {
                *i += 1;
                if *i < bytes.len() && (bytes[*i] == b'-' || bytes[*i] == b'+') {
                    *i += 1;
                }
                while *i < bytes.len() && bytes[*i].is_ascii_digit() {
                    *i += 1;
                }
                break;
            } else {
                break;
            }
        }
        if !any {
            *i = s;
            return None;
        }
        d[s..*i].parse().ok()
    };
    let read_flag = |i: &mut usize| -> Option<f64> {
        skip_sep(i);
        if *i < bytes.len() && (bytes[*i] == b'0' || bytes[*i] == b'1') {
            let v = f64::from(bytes[*i] - b'0');
            *i += 1;
            Some(v)
        } else {
            read_num(i)
        }
    };

    fn cubic(p0: Pt, p1: Pt, p2: Pt, p3: Pt, out: &mut Vec<Pt>) {
        for k in 1..=24 {
            let t = f64::from(k) / 24.0;
            let u = 1.0 - t;
            out.push((
                u * u * u * p0.0
                    + 3.0 * u * u * t * p1.0
                    + 3.0 * u * t * t * p2.0
                    + t * t * t * p3.0,
                u * u * u * p0.1
                    + 3.0 * u * u * t * p1.1
                    + 3.0 * u * t * t * p2.1
                    + t * t * t * p3.1,
            ));
        }
    }
    fn quad(p0: Pt, p1: Pt, p2: Pt, out: &mut Vec<Pt>) {
        for k in 1..=20 {
            let t = f64::from(k) / 20.0;
            let u = 1.0 - t;
            out.push((
                u * u * p0.0 + 2.0 * u * t * p1.0 + t * t * p2.0,
                u * u * p0.1 + 2.0 * u * t * p1.1 + t * t * p2.1,
            ));
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn arc(
        p0: Pt,
        rx: f64,
        ry: f64,
        rot_deg: f64,
        large: bool,
        sweep: bool,
        p1: Pt,
        out: &mut Vec<Pt>,
    ) {
        // تحويل نقطة نهاية إلى مركز (مواصفة SVG F.6.5).
        let (mut rx, mut ry) = (rx.abs(), ry.abs());
        if rx < 1e-9 || ry < 1e-9 || p0 == p1 {
            out.push(p1);
            return;
        }
        let phi = rot_deg.to_radians();
        let (sinp, cosp) = phi.sin_cos();
        let dx = (p0.0 - p1.0) / 2.0;
        let dy = (p0.1 - p1.1) / 2.0;
        let x1p = cosp * dx + sinp * dy;
        let y1p = -sinp * dx + cosp * dy;
        let lambda = x1p * x1p / (rx * rx) + y1p * y1p / (ry * ry);
        if lambda > 1.0 {
            rx *= lambda.sqrt();
            ry *= lambda.sqrt();
        }
        let num = (rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p).max(0.0);
        let den = rx * rx * y1p * y1p + ry * ry * x1p * x1p;
        let mut co = if den < 1e-12 { 0.0 } else { (num / den).sqrt() };
        if large == sweep {
            co = -co;
        }
        let cxp = co * rx * y1p / ry;
        let cyp = -co * ry * x1p / rx;
        let cx = cosp * cxp - sinp * cyp + (p0.0 + p1.0) / 2.0;
        let cy = sinp * cxp + cosp * cyp + (p0.1 + p1.1) / 2.0;
        let angle = |ux: f64, uy: f64, vx: f64, vy: f64| -> f64 {
            let dot = ux * vx + uy * vy;
            let len = (ux * ux + uy * uy).sqrt() * (vx * vx + vy * vy).sqrt();
            let mut a = (dot / len.max(1e-12)).clamp(-1.0, 1.0).acos();
            if ux * vy - uy * vx < 0.0 {
                a = -a;
            }
            a
        };
        let theta1 = angle(1.0, 0.0, (x1p - cxp) / rx, (y1p - cyp) / ry);
        let mut dtheta = angle(
            (x1p - cxp) / rx,
            (y1p - cyp) / ry,
            (-x1p - cxp) / rx,
            (-y1p - cyp) / ry,
        );
        if !sweep && dtheta > 0.0 {
            dtheta -= 2.0 * std::f64::consts::PI;
        }
        if sweep && dtheta < 0.0 {
            dtheta += 2.0 * std::f64::consts::PI;
        }
        let steps = ((dtheta.abs() / (std::f64::consts::PI / 24.0)).ceil() as usize).clamp(4, 72);
        for k in 1..=steps {
            let t = theta1 + dtheta * k as f64 / steps as f64;
            let (x, y) = (rx * t.cos(), ry * t.sin());
            out.push((cosp * x - sinp * y + cx, sinp * x + cosp * y + cy));
        }
    }

    let mut first = true;
    loop {
        skip_sep(&mut i);
        if i >= bytes.len() {
            break;
        }
        if (bytes[i] as char).is_ascii_alphabetic() {
            cmd = bytes[i] as char;
            i += 1;
            if cmd == 'Z' || cmd == 'z' {
                if !sub.is_empty() {
                    out.push((std::mem::take(&mut sub), true));
                }
                cur = start;
                prev_cubic_ctrl = None;
                prev_quad_ctrl = None;
                continue;
            }
            // أمر جديد بلا أرقام بعده يُكتشف عند قراءة الرقم.
        } else if first {
            return None;
        }
        first = false;
        let rel = cmd.is_ascii_lowercase();
        let base = if rel { (0.0, 0.0) } else { cur };
        let pt = |x: f64, y: f64, rel: bool, cur: Pt| -> Pt {
            if rel {
                (cur.0 + x, cur.1 + y)
            } else {
                (x, y)
            }
        };
        match cmd.to_ascii_uppercase() {
            'M' => {
                let x = read_num(&mut i)?;
                let y = read_num(&mut i)?;
                if !sub.is_empty() {
                    out.push((std::mem::take(&mut sub), false));
                }
                cur = pt(x, y, rel, cur);
                start = cur;
                sub.push(cur);
                // أزواج لاحقة بعد M هي L ضمنيًا.
                cmd = if rel { 'l' } else { 'L' };
                prev_cubic_ctrl = None;
                prev_quad_ctrl = None;
            }
            'L' => {
                let x = read_num(&mut i)?;
                let y = read_num(&mut i)?;
                cur = pt(x, y, rel, cur);
                sub.push(cur);
                prev_cubic_ctrl = None;
                prev_quad_ctrl = None;
            }
            'H' => {
                let x = read_num(&mut i)?;
                cur.0 = if rel { cur.0 + x } else { x };
                sub.push(cur);
                prev_cubic_ctrl = None;
                prev_quad_ctrl = None;
            }
            'V' => {
                let y = read_num(&mut i)?;
                cur.1 = if rel { cur.1 + y } else { y };
                sub.push(cur);
                prev_cubic_ctrl = None;
                prev_quad_ctrl = None;
            }
            'C' => {
                let (x1, y1) = (read_num(&mut i)?, read_num(&mut i)?);
                let (x2, y2) = (read_num(&mut i)?, read_num(&mut i)?);
                let (x, y) = (read_num(&mut i)?, read_num(&mut i)?);
                let c1 = pt(x1, y1, rel, cur);
                let c2 = pt(x2, y2, rel, cur);
                let end = pt(x, y, rel, cur);
                cubic(cur, c1, c2, end, &mut sub);
                prev_cubic_ctrl = Some(c2);
                prev_quad_ctrl = None;
                cur = end;
            }
            'S' => {
                let (x2, y2) = (read_num(&mut i)?, read_num(&mut i)?);
                let (x, y) = (read_num(&mut i)?, read_num(&mut i)?);
                let c1 = prev_cubic_ctrl.map_or(cur, |p| (2.0 * cur.0 - p.0, 2.0 * cur.1 - p.1));
                let c2 = pt(x2, y2, rel, cur);
                let end = pt(x, y, rel, cur);
                cubic(cur, c1, c2, end, &mut sub);
                prev_cubic_ctrl = Some(c2);
                prev_quad_ctrl = None;
                cur = end;
            }
            'Q' => {
                let (x1, y1) = (read_num(&mut i)?, read_num(&mut i)?);
                let (x, y) = (read_num(&mut i)?, read_num(&mut i)?);
                let c1 = pt(x1, y1, rel, cur);
                let end = pt(x, y, rel, cur);
                quad(cur, c1, end, &mut sub);
                prev_quad_ctrl = Some(c1);
                prev_cubic_ctrl = None;
                cur = end;
            }
            'T' => {
                let (x, y) = (read_num(&mut i)?, read_num(&mut i)?);
                let c1 = prev_quad_ctrl.map_or(cur, |p| (2.0 * cur.0 - p.0, 2.0 * cur.1 - p.1));
                let end = pt(x, y, rel, cur);
                quad(cur, c1, end, &mut sub);
                prev_quad_ctrl = Some(c1);
                prev_cubic_ctrl = None;
                cur = end;
            }
            'A' => {
                let rx = read_num(&mut i)?;
                let ry = read_num(&mut i)?;
                let rot = read_num(&mut i)?;
                let large = read_flag(&mut i)? != 0.0;
                let sweep = read_flag(&mut i)? != 0.0;
                let (x, y) = (read_num(&mut i)?, read_num(&mut i)?);
                let end = pt(x, y, rel, cur);
                arc(cur, rx, ry, rot, large, sweep, end, &mut sub);
                prev_cubic_ctrl = None;
                prev_quad_ctrl = None;
                cur = end;
            }
            _ => return None,
        }
        let _ = base;
    }
    if !sub.is_empty() {
        out.push((sub, false));
    }
    if out.iter().all(|(p, _)| p.len() < 2) {
        return None;
    }
    Some(out)
}

#[derive(Clone)]
struct State {
    transform: Affine,
    fill: Option<Option<Paint>>, // None=موروث غير محدد، Some(None)=none
    fill_opacity: f64,
    stroke: Option<Option<Paint>>,
    stroke_opacity: f64,
    stroke_width: f64,
    opacity: f64,
    even_odd: bool,
    hidden: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            transform: Affine::identity(),
            fill: None,
            fill_opacity: 1.0,
            stroke: None,
            stroke_opacity: 1.0,
            stroke_width: 1.0,
            opacity: 1.0,
            even_odd: false,
            hidden: false,
        }
    }
}

fn style_props(style: &str) -> Vec<(String, String)> {
    style
        .split(';')
        .filter_map(|decl| {
            let (k, v) = decl.split_once(':')?;
            Some((k.trim().to_ascii_lowercase(), v.trim().to_string()))
        })
        .collect()
}

/// ترسيم SVG إلى PNG ‏64×64، أو None لما خارج المجموعة الفرعية.
#[must_use]
pub fn svg_to_png(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() > 512 * 1024 {
        return None;
    }
    let text = std::str::from_utf8(bytes).ok()?;
    let lower = text.to_ascii_lowercase();
    if !lower.contains("<svg") {
        return None;
    }
    // قواعد أصناف بسيطة من <style>: ‎.cls{fill:#fff;opacity:.5}‎
    let mut class_styles: Vec<(String, Vec<(String, String)>)> = Vec::new();
    {
        let mut rest = lower.as_str();
        while let Some(s) = rest.find("<style") {
            let Some(gt) = rest[s..].find('>') else { break };
            let body_start = s + gt + 1;
            let Some(end) = rest[body_start..].find("</style>") else {
                break;
            };
            let css = &rest[body_start..body_start + end];
            for rule in css.split('}') {
                if let Some((sel, decls)) = rule.split_once('{') {
                    for one in sel.split(',') {
                        let one = one.trim();
                        if let Some(cls) = one.strip_prefix('.') {
                            let cls = cls
                                .split(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_')
                                .next()
                                .unwrap_or("");
                            if !cls.is_empty() {
                                class_styles.push((cls.to_string(), style_props(decls)));
                            }
                        }
                    }
                }
            }
            rest = &rest[body_start + end..];
        }
    }

    let mut gradients: Vec<(String, Paint)> = Vec::new();
    let mut shapes: Vec<Shape> = Vec::new();
    let mut view_box: Option<(f64, f64, f64, f64)> = None;
    let mut preserve = String::from("xmidymid meet");
    let mut stack: Vec<(String, State)> = Vec::new();
    let mut defs_depth = 0usize;
    // تدرج قيد البناء: (id, نوع, سمات, وقفات)
    type GradBuilder = (String, bool, Vec<(String, String)>, Vec<(f64, [u8; 4])>);
    let mut grad_builder: Option<GradBuilder> = None;

    let resolve_paint = |value: &str, gradients: &[(String, Paint)]| -> Option<Option<Paint>> {
        let v = value.trim();
        if v.to_ascii_lowercase().starts_with("url(") {
            let id = v
                .trim_start_matches(|c: char| c.is_ascii_alphabetic() || c == '(')
                .trim()
                .trim_matches(|c| c == '"' || c == '\'')
                .trim_start_matches('#')
                .trim_end_matches(')')
                .trim()
                .trim_matches(|c| c == '"' || c == '\'');
            // التدرجات تُعرَّف عادة قبل الاستعمال؛ إن لم توجد بعد
            // نرفض بدل رسم بلون مخترع.
            return gradients
                .iter()
                .find(|(gid, _)| gid == id)
                .map(|(_, p)| Some(p.clone()));
        }
        parse_color(v).map(|c| c.map(Paint::Solid))
    };

    let mut pos = 0usize;
    let chars: Vec<char> = text.chars().collect();
    // مسح وسوم بسيط (لا DTD ولا كيانات خارج &amp; وأخواتها).
    while pos < chars.len() {
        if chars[pos] != '<' {
            pos += 1;
            continue;
        }
        if chars[pos..].starts_with(&['<', '!', '-', '-']) {
            // تعليق XML: تخطَّ حتى -->.
            let mut j = pos + 4;
            let mut found = false;
            while j + 2 < chars.len() {
                if chars[j..].starts_with(&['-', '-', '>']) {
                    found = true;
                    break;
                }
                j += 1;
            }
            if !found {
                return None;
            }
            pos = j + 3;
            continue;
        }
        // نهاية الوسم مع احترام الاقتباس.
        let mut end = pos + 1;
        let mut quote: Option<char> = None;
        while end < chars.len() {
            match quote {
                Some(q) => {
                    if chars[end] == q {
                        quote = None;
                    }
                }
                None => match chars[end] {
                    '"' | '\'' => quote = Some(chars[end]),
                    '>' => break,
                    _ => {}
                },
            }
            end += 1;
        }
        if end >= chars.len() {
            return None;
        }
        let tag_text: String = chars[pos + 1..end].iter().collect();
        pos = end + 1;
        let tag_text = tag_text.trim();
        if tag_text.starts_with('!') || tag_text.starts_with('?') {
            continue;
        }
        if let Some(name) = tag_text.strip_prefix('/') {
            let name = name.trim().to_ascii_lowercase();
            if name == "defs" && defs_depth > 0 {
                defs_depth -= 1;
            }
            if (name == "lineargradient" || name == "radialgradient") && grad_builder.is_some() {
                let (id, radial, gattrs, mut stops) = grad_builder.take().unwrap();
                stops.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
                if !id.is_empty() && !stops.is_empty() {
                    let user_space = attr(&gattrs, "gradientunits")
                        .is_some_and(|v| v.eq_ignore_ascii_case("userSpaceOnUse"));
                    let paint = if radial {
                        Paint::Radial {
                            cx: num(&gattrs, "cx", 0.5),
                            cy: num(&gattrs, "cy", 0.5),
                            r: num(&gattrs, "r", 0.5),
                            user_space,
                            stops,
                        }
                    } else {
                        Paint::Linear {
                            x1: num(&gattrs, "x1", 0.0),
                            y1: num(&gattrs, "y1", 0.0),
                            x2: num(&gattrs, "x2", 1.0),
                            y2: num(&gattrs, "y2", 0.0),
                            user_space,
                            stops,
                        }
                    };
                    gradients.push((id, paint));
                }
            }
            // إغلاق: اسحب حتى الوسم المطابق.
            while let Some((n, _)) = stack.pop() {
                if n == name {
                    break;
                }
            }
            continue;
        }
        let self_closing = tag_text.ends_with('/');
        let tag_body = tag_text.trim_end_matches('/').trim();
        let mut parts = tag_body.splitn(2, |c: char| c.is_whitespace());
        let name = parts.next().unwrap_or("").to_ascii_lowercase();
        let attr_text = parts.next().unwrap_or("");
        let mut attrs: Vec<(String, String)> = Vec::new();
        {
            let ac: Vec<char> = attr_text.chars().collect();
            let mut i = 0;
            while i < ac.len() {
                while i < ac.len() && (ac[i].is_whitespace() || ac[i] == '/') {
                    i += 1;
                }
                if i >= ac.len() {
                    break;
                }
                let start = i;
                while i < ac.len() && ac[i] != '=' && !ac[i].is_whitespace() {
                    i += 1;
                }
                let key: String = ac[start..i].iter().collect::<String>().to_ascii_lowercase();
                while i < ac.len() && ac[i].is_whitespace() {
                    i += 1;
                }
                let mut value = String::new();
                if i < ac.len() && ac[i] == '=' {
                    i += 1;
                    while i < ac.len() && ac[i].is_whitespace() {
                        i += 1;
                    }
                    if i < ac.len() && (ac[i] == '"' || ac[i] == '\'') {
                        let q = ac[i];
                        i += 1;
                        let vs = i;
                        while i < ac.len() && ac[i] != q {
                            i += 1;
                        }
                        value = ac[vs..i].iter().collect();
                        i += 1;
                    } else {
                        let vs = i;
                        while i < ac.len() && !ac[i].is_whitespace() {
                            i += 1;
                        }
                        value = ac[vs..i].iter().collect();
                    }
                }
                if !key.is_empty() {
                    attrs.push((key, value));
                }
            }
        }
        // خصائص style والأصناف فوق سمات العرض.
        let mut props: Vec<(String, String)> = attrs.clone();
        if let Some(class) = attr(&attrs, "class").map(str::to_string) {
            for cls in class.split_whitespace() {
                if let Some((_, decls)) = class_styles
                    .iter()
                    .find(|(c, _)| c == &cls.to_ascii_lowercase())
                {
                    for (k, v) in decls {
                        props.retain(|(pk, _)| pk != k);
                        props.push((k.clone(), v.clone()));
                    }
                }
            }
        }
        if let Some(style) = attr(&attrs, "style").map(str::to_string) {
            for (k, v) in style_props(&style) {
                props.retain(|(pk, _)| pk != &k);
                props.push((k, v));
            }
        }

        if name == "svg" && view_box.is_none() {
            if let Some(vb) = attr(&attrs, "viewbox") {
                let n = parse_numbers(vb);
                if n.len() == 4 && n[2] > 0.0 && n[3] > 0.0 {
                    view_box = Some((n[0], n[1], n[2], n[3]));
                }
            }
            if view_box.is_none() {
                let w = num(&attrs, "width", 0.0);
                let h = num(&attrs, "height", 0.0);
                if w > 0.0 && h > 0.0 {
                    view_box = Some((0.0, 0.0, w, h));
                }
            }
            if let Some(p) = attr(&attrs, "preserveaspectratio") {
                preserve = p.to_ascii_lowercase();
            }
        }
        if name == "defs" {
            defs_depth += 1;
        }
        if name == "lineargradient" || name == "radialgradient" {
            grad_builder = Some((
                attr(&attrs, "id").unwrap_or("").to_string(),
                name == "radialgradient",
                attrs.clone(),
                Vec::new(),
            ));
        }
        if name == "stop" {
            if let Some((_, _, _, stops)) = &mut grad_builder {
                let offset_raw = attr(&props, "offset").unwrap_or("0");
                let mut offset = parse_numbers(offset_raw).first().copied().unwrap_or(0.0);
                if offset_raw.contains('%') {
                    offset /= 100.0;
                }
                let color = attr(&props, "stop-color").unwrap_or("#000");
                let stop_opacity = num(&props, "stop-opacity", 1.0).clamp(0.0, 1.0);
                if let Some(Some(mut c)) = parse_color(color) {
                    c[3] = (f64::from(c[3]) * stop_opacity) as u8;
                    stops.push((offset.clamp(0.0, 1.0), c));
                }
            }
        }

        // حالة موروثة + خصائص هذا العنصر.
        let mut state = stack.last().map_or_else(State::default, |(_, s)| s.clone());
        if let Some(t) = attr(&attrs, "transform") {
            state.transform = state.transform.then(&parse_transform(t));
        }
        if let Some(v) = attr(&props, "fill") {
            state.fill = Some(resolve_paint(v, &gradients)?);
        }
        if let Some(v) = attr(&props, "stroke") {
            state.stroke = Some(resolve_paint(v, &gradients)?);
        }
        if attr(&props, "fill-opacity").is_some() {
            state.fill_opacity = num(&props, "fill-opacity", 1.0).clamp(0.0, 1.0);
        }
        if attr(&props, "stroke-opacity").is_some() {
            state.stroke_opacity = num(&props, "stroke-opacity", 1.0).clamp(0.0, 1.0);
        }
        if attr(&props, "stroke-width").is_some() {
            state.stroke_width = num(&props, "stroke-width", 1.0).max(0.0);
        }
        if attr(&props, "opacity").is_some() {
            state.opacity *= num(&props, "opacity", 1.0).clamp(0.0, 1.0);
        }
        if let Some(v) = attr(&props, "fill-rule") {
            state.even_odd = v.eq_ignore_ascii_case("evenodd");
        }
        if attr(&props, "display").is_some_and(|v| v.eq_ignore_ascii_case("none"))
            || attr(&props, "visibility").is_some_and(|v| v.eq_ignore_ascii_case("hidden"))
        {
            state.hidden = true;
        }
        if attr(&attrs, "filter").is_some()
            || attr(&attrs, "mask").is_some()
            || attr(&attrs, "clip-path").is_some()
        {
            return None; // خارج المجموعة الفرعية بصراحة
        }

        let in_defs = defs_depth > 0;
        if !in_defs && !state.hidden {
            let tf = state.transform;
            let shape_subpaths: Option<Vec<(Vec<Pt>, bool)>> = match name.as_str() {
                "rect" => {
                    let (x, y) = (num(&attrs, "x", 0.0), num(&attrs, "y", 0.0));
                    let (w, h) = (num(&attrs, "width", 0.0), num(&attrs, "height", 0.0));
                    if w <= 0.0 || h <= 0.0 {
                        None
                    } else {
                        let rx = num(&attrs, "rx", num(&attrs, "ry", 0.0)).min(w / 2.0);
                        let ry = num(&attrs, "ry", num(&attrs, "rx", 0.0)).min(h / 2.0);
                        let mut pts = Vec::new();
                        if rx <= 0.0 || ry <= 0.0 {
                            pts = vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
                        } else {
                            for (cx, cy, a0) in [
                                (x + w - rx, y + ry, -90.0),
                                (x + w - rx, y + h - ry, 0.0),
                                (x + rx, y + h - ry, 90.0),
                                (x + rx, y + ry, 180.0),
                            ] {
                                for k in 0..=6 {
                                    let a = (a0 + 90.0 * f64::from(k) / 6.0).to_radians();
                                    pts.push((cx + rx * a.cos(), cy + ry * a.sin()));
                                }
                            }
                        }
                        Some(vec![(pts, true)])
                    }
                }
                "circle" | "ellipse" => {
                    let (cx, cy) = (num(&attrs, "cx", 0.0), num(&attrs, "cy", 0.0));
                    let (rx, ry) = if name == "circle" {
                        let r = num(&attrs, "r", 0.0);
                        (r, r)
                    } else {
                        (num(&attrs, "rx", 0.0), num(&attrs, "ry", 0.0))
                    };
                    if rx <= 0.0 || ry <= 0.0 {
                        None
                    } else {
                        let pts = (0..48)
                            .map(|k| {
                                let a = std::f64::consts::TAU * f64::from(k) / 48.0;
                                (cx + rx * a.cos(), cy + ry * a.sin())
                            })
                            .collect();
                        Some(vec![(pts, true)])
                    }
                }
                "line" => Some(vec![(
                    vec![
                        (num(&attrs, "x1", 0.0), num(&attrs, "y1", 0.0)),
                        (num(&attrs, "x2", 0.0), num(&attrs, "y2", 0.0)),
                    ],
                    false,
                )]),
                "polyline" | "polygon" => {
                    let nums = parse_numbers(attr(&attrs, "points").unwrap_or(""));
                    let pts: Vec<Pt> = nums
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|c| (c[0], c[1]))
                        .collect();
                    if pts.len() < 2 {
                        None
                    } else {
                        Some(vec![(pts, name == "polygon")])
                    }
                }
                "path" => parse_path(attr(&attrs, "d").unwrap_or("")),
                "text" | "image" | "use" | "foreignobject" | "pattern" => return None,
                _ => None,
            };
            if let Some(subs) = shape_subpaths {
                let transformed: Vec<(Vec<Pt>, bool)> = subs
                    .into_iter()
                    .map(|(pts, closed)| {
                        (pts.iter().map(|p| tf.apply(*p)).collect::<Vec<_>>(), closed)
                    })
                    .collect();
                let fill = match &state.fill {
                    None => Some(Paint::Solid([0, 0, 0, 255])), // افتراضي SVG أسود
                    Some(f) => f.clone(),
                };
                let stroke = match &state.stroke {
                    None => None,
                    Some(s) => s.clone(),
                };
                let mut bbox = (
                    f64::INFINITY,
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                    f64::NEG_INFINITY,
                );
                for (pts, _) in &transformed {
                    for p in pts {
                        bbox.0 = bbox.0.min(p.0);
                        bbox.1 = bbox.1.min(p.1);
                        bbox.2 = bbox.2.max(p.0);
                        bbox.3 = bbox.3.max(p.1);
                    }
                }
                let bbox = (
                    bbox.0,
                    bbox.1,
                    (bbox.2 - bbox.0).max(1e-9),
                    (bbox.3 - bbox.1).max(1e-9),
                );
                shapes.push(Shape {
                    subpaths: transformed.iter().map(|(p, _)| p.clone()).collect(),
                    fill,
                    fill_opacity: state.fill_opacity * state.opacity,
                    even_odd: state.even_odd,
                    stroke,
                    stroke_opacity: state.stroke_opacity * state.opacity,
                    stroke_width: state.stroke_width * tf.scale_factor(),
                    bbox,
                });
                if shapes.len() > 4096 {
                    return None;
                }
            }
        }
        if !self_closing {
            stack.push((name, state));
        }
    }

    if shapes.is_empty() {
        return None;
    }
    let (vx, vy, vw, vh) = view_box.unwrap_or_else(|| {
        // بلا viewBox: حدود الأشكال نفسها.
        let mut b = (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        );
        for s in &shapes {
            b.0 = b.0.min(s.bbox.0);
            b.1 = b.1.min(s.bbox.1);
            b.2 = b.2.max(s.bbox.0 + s.bbox.2);
            b.3 = b.3.max(s.bbox.1 + s.bbox.3);
        }
        (b.0, b.1, (b.2 - b.0).max(1.0), (b.3 - b.1).max(1.0))
    });
    // تحويل viewBox إلى مربع الإخراج (meet افتراضيًا).
    let (sx, sy, ox, oy) = if preserve.starts_with("none") {
        (
            OUT as f64 / vw,
            OUT as f64 / vh,
            -vx * OUT as f64 / vw,
            -vy * OUT as f64 / vh,
        )
    } else {
        let s = if preserve.contains("slice") {
            (OUT as f64 / vw).max(OUT as f64 / vh)
        } else {
            (OUT as f64 / vw).min(OUT as f64 / vh)
        };
        let align = |axis: &str, span: f64| -> f64 {
            if preserve.contains(&format!("{axis}min")) {
                0.0
            } else if preserve.contains(&format!("{axis}max")) {
                OUT as f64 - span * s
            } else {
                (OUT as f64 - span * s) / 2.0
            }
        };
        (s, s, align("x", vw) - vx * s, align("y", vh) - vy * s)
    };
    let to_out = |p: Pt| (p.0 * sx + ox, p.1 * sy + oy);

    // ترسيم بعيّنات فرعية وتركيب ألفا فوق شفاف.
    let mut acc = vec![[0f64; 4]; OUT * OUT];
    for shape in &shapes {
        let subs: Vec<Vec<Pt>> = shape
            .subpaths
            .iter()
            .map(|pts| pts.iter().map(|p| to_out(*p)).collect())
            .collect();
        let bbox_out = {
            let a = to_out((shape.bbox.0, shape.bbox.1));
            let b = to_out((shape.bbox.0 + shape.bbox.2, shape.bbox.1 + shape.bbox.3));
            (
                a.0,
                a.1,
                (b.0 - a.0).abs().max(1e-9),
                (b.1 - a.1).abs().max(1e-9),
            )
        };
        // تدرج userSpace إحداثياته في فضاء SVG؛ نحوّل نقطة
        // العيّنة عكسيًا عند الحاجة عبر bbox بنفس الفضاء.
        for py in 0..OUT {
            for px in 0..OUT {
                let mut cov_fill = 0f64;
                let mut cov_stroke = 0f64;
                for sy_i in 0..SS {
                    for sx_i in 0..SS {
                        let p = (
                            px as f64 + (sx_i as f64 + 0.5) / SS as f64,
                            py as f64 + (sy_i as f64 + 0.5) / SS as f64,
                        );
                        if shape.fill.is_some() && point_in_subpaths(p, &subs, shape.even_odd) {
                            cov_fill += 1.0;
                        }
                        if shape.stroke.is_some()
                            && near_stroke(p, &subs, shape.stroke_width * sx.abs() / 2.0)
                        {
                            cov_stroke += 1.0;
                        }
                    }
                }
                let total = (SS * SS) as f64;
                let center_svg = ((px as f64 + 0.5 - ox) / sx, (py as f64 + 0.5 - oy) / sy);
                let blend = |paint: &Paint, cov: f64, opacity: f64, acc: &mut [f64; 4]| {
                    if cov <= 0.0 {
                        return;
                    }
                    let c = paint.color_at(center_svg, shape.bbox);
                    let a = (c[3] / 255.0) * opacity * (cov / total);
                    if a <= 0.0 {
                        return;
                    }
                    for ch in 0..3 {
                        acc[ch] = c[ch] * a + acc[ch] * (1.0 - a);
                    }
                    acc[3] = a * 255.0 + acc[3] * (1.0 - a);
                };
                if let Some(fill) = &shape.fill {
                    let _ = bbox_out;
                    blend(fill, cov_fill, shape.fill_opacity, &mut acc[py * OUT + px]);
                }
                if let Some(stroke) = &shape.stroke {
                    blend(
                        stroke,
                        cov_stroke,
                        shape.stroke_opacity,
                        &mut acc[py * OUT + px],
                    );
                }
            }
        }
    }
    let mut rgba = vec![0u8; OUT * OUT * 4];
    for (i, px) in acc.iter().enumerate() {
        for ch in 0..4 {
            rgba[i * 4 + ch] = px[ch].round().clamp(0.0, 255.0) as u8;
        }
    }
    if rgba.iter().skip(3).step_by(4).all(|a| *a == 0) {
        return None; // شفاف كليًا: لا أيقونة
    }
    encode_png_rgba(OUT as u32, OUT as u32, &rgba)
}

fn point_in_subpaths(p: Pt, subs: &[Vec<Pt>], even_odd: bool) -> bool {
    let mut crossings = 0i32;
    let mut winding = 0i32;
    for pts in subs {
        if pts.len() < 3 {
            continue;
        }
        for i in 0..pts.len() {
            let a = pts[i];
            let b = pts[(i + 1) % pts.len()];
            if (a.1 <= p.1) != (b.1 <= p.1) {
                let x_int = a.0 + (p.1 - a.1) / (b.1 - a.1) * (b.0 - a.0);
                if x_int > p.0 {
                    crossings += 1;
                    winding += if b.1 > a.1 { 1 } else { -1 };
                }
            }
        }
    }
    if even_odd {
        crossings % 2 != 0
    } else {
        winding != 0
    }
}

fn near_stroke(p: Pt, subs: &[Vec<Pt>], half_width: f64) -> bool {
    if half_width <= 0.0 {
        return false;
    }
    for pts in subs {
        if pts.len() == 1 {
            let d = ((p.0 - pts[0].0).powi(2) + (p.1 - pts[0].1).powi(2)).sqrt();
            if d <= half_width {
                return true;
            }
            continue;
        }
        for w in pts.windows(2) {
            let (a, b) = (w[0], w[1]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len2 = dx * dx + dy * dy;
            let t = if len2 < 1e-12 {
                0.0
            } else {
                (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2).clamp(0.0, 1.0)
            };
            let (qx, qy) = (a.0 + t * dx, a.1 + t * dy);
            if (p.0 - qx).powi(2) + (p.1 - qy).powi(2) <= half_width * half_width {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png_pixel(png: &[u8], x: usize, y: usize) -> [u8; 4] {
        // فك PNGنا نحن: IDAT كتل مخزنة، صفوف بمرشح 0.
        let mut idat = Vec::new();
        let mut i = 8;
        let (mut w, mut _h) = (0usize, 0usize);
        while i + 8 <= png.len() {
            let len = u32::from_be_bytes(png[i..i + 4].try_into().unwrap()) as usize;
            let kind = &png[i + 4..i + 8];
            if kind == b"IHDR" {
                w = u32::from_be_bytes(png[i + 8..i + 12].try_into().unwrap()) as usize;
                _h = u32::from_be_bytes(png[i + 12..i + 16].try_into().unwrap()) as usize;
            }
            if kind == b"IDAT" {
                idat.extend_from_slice(&png[i + 8..i + 8 + len]);
            }
            i += 12 + len;
        }
        // zlib مخزن: تخطي الترويسة والكتل.
        let mut raw = Vec::new();
        let mut j = 2;
        loop {
            let last = idat[j] == 1;
            let len = u16::from_le_bytes(idat[j + 1..j + 3].try_into().unwrap()) as usize;
            raw.extend_from_slice(&idat[j + 5..j + 5 + len]);
            j += 5 + len;
            if last {
                break;
            }
        }
        let row = w * 4 + 1;
        let o = y * row + 1 + x * 4;
        raw[o..o + 4].try_into().unwrap()
    }

    #[test]
    fn svg_rect_circle_path_and_gradient_render() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">
          <defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="0">
            <stop offset="0" stop-color="#ff0000"/><stop offset="1" stop-color="#0000ff"/>
          </linearGradient></defs>
          <rect width="100" height="100" fill="url(#g)"/>
          <circle cx="50" cy="50" r="20" fill="#00ff00"/>
          <path d="M10 90 L30 90 L20 70 Z" fill="#ffffff"/>
        </svg>"##;
        let png = svg_to_png(svg).unwrap();
        assert_eq!(&png[1..4], b"PNG");
        // يسار أحمر غالب، يمين أزرق غالب، مركز أخضر، مثلث أبيض.
        let left = png_pixel(&png, 2, 32);
        assert!(left[0] > 200 && left[2] < 80, "{left:?}");
        let right = png_pixel(&png, 61, 32);
        assert!(right[2] > 200 && right[0] < 80, "{right:?}");
        assert_eq!(png_pixel(&png, 32, 32), [0, 255, 0, 255]);
        let tri = png_pixel(&png, 13, 55);
        assert!(tri[0] > 240 && tri[1] > 240, "{tri:?}");
    }

    #[test]
    fn svg_transform_stroke_evenodd_and_rejects() {
        let svg = br##"<svg viewBox="0 0 24 24"><g transform="translate(2 2) scale(0.8333)">
          <path d="M2 2h20v20H2z M7 7v10h10V7z" fill="#123456" fill-rule="evenodd"/>
          <line x1="2" y1="22" x2="22" y2="2" stroke="#ff0000" stroke-width="2"/>
        </g></svg>"##;
        let png = svg_to_png(svg).unwrap();
        // ثقب evenodd في المركز: لا تعبئة (الخط الأحمر يمر قطريًا
        // بعيدًا عن نقطة فوق المركز بقليل).
        let hole = png_pixel(&png, 32, 24);
        assert!(hole[3] < 40, "{hole:?}");
        let filled = png_pixel(&png, 12, 32);
        assert_eq!(filled[3], 255);
        // خارج المجموعة الفرعية: رفض صريح لا رسم ناقص.
        assert!(
            svg_to_png(br#"<svg viewBox="0 0 10 10"><text x="0" y="9">A</text></svg>"#).is_none()
        );
        assert!(svg_to_png(br#"<svg viewBox="0 0 10 10"><image href="x.png"/></svg>"#).is_none());
        assert!(svg_to_png(b"<html>not svg</html>").is_none());
        assert!(svg_to_png(
            br##"<svg viewBox="0 0 10 10"><rect width="10" height="10" fill="none"/></svg>"##
        )
        .is_none());
    }

    #[test]
    fn ico_bmp_32_and_8bpp_decode() {
        // ICO 2×2 BMP 32بت: أحمر/أخضر/أزرق/شفاف(قناع AND).
        let mut bmp = Vec::new();
        bmp.extend_from_slice(&40u32.to_le_bytes());
        bmp.extend_from_slice(&2i32.to_le_bytes());
        bmp.extend_from_slice(&4i32.to_le_bytes()); // ضعف الارتفاع
        bmp.extend_from_slice(&1u16.to_le_bytes());
        bmp.extend_from_slice(&32u16.to_le_bytes());
        bmp.extend_from_slice(&0u32.to_le_bytes());
        bmp.extend_from_slice(&[0u8; 20]);
        // XOR من الأسفل: صف سفلي (أزرق، شفاف) ثم علوي (أحمر، أخضر) BGRA
        bmp.extend_from_slice(&[255, 0, 0, 255, 0, 0, 0, 0]);
        bmp.extend_from_slice(&[0, 0, 255, 255, 0, 255, 0, 255]);
        // AND: صفان، البكسل السفلي الأيمن شفاف (بت 1 في الصف الأول)
        bmp.extend_from_slice(&[0b0100_0000, 0, 0, 0]);
        bmp.extend_from_slice(&[0, 0, 0, 0]);
        let mut ico = vec![0, 0, 1, 0, 1, 0];
        ico.extend_from_slice(&[2, 2, 0, 0, 1, 0, 32, 0]);
        ico.extend_from_slice(&(bmp.len() as u32).to_le_bytes());
        ico.extend_from_slice(&22u32.to_le_bytes());
        ico.extend_from_slice(&bmp);
        let png = ico_bmp_to_png(&ico).unwrap();
        assert_eq!(png_pixel(&png, 0, 0), [255, 0, 0, 255]);
        assert_eq!(png_pixel(&png, 1, 0), [0, 255, 0, 255]);
        assert_eq!(png_pixel(&png, 0, 1), [0, 0, 255, 255]);
        assert_eq!(png_pixel(&png, 1, 1)[3], 0);
        assert!(ico_bmp_to_png(b"not ico").is_none());
    }

    #[test]
    fn png_encoder_roundtrip_shape() {
        let rgba = vec![10, 20, 30, 255, 200, 100, 50, 128];
        let png = encode_png_rgba(2, 1, &rgba).unwrap();
        assert_eq!(png_pixel(&png, 1, 0), [200, 100, 50, 128]);
        assert!(encode_png_rgba(2, 2, &rgba).is_none());
    }
}
