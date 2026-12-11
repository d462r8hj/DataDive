//! Number formats, axis ticks, palettes and page colours shared by every front end.

use crate::model::NumFmt;

// ------------------------------------------------------------------ number formats

pub fn group(s: String) -> String {
    let (neg, body) = match s.strip_prefix('-') {
        Some(b) => (true, b.to_string()),
        None => (false, s),
    };
    let (int, frac) = match body.split_once('.') {
        Some((i, f)) => (i.to_string(), Some(f.to_string())),
        None => (body, None),
    };
    let mut out = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if let Some(f) = frac {
        out.push('.');
        out.push_str(&f);
    }
    if neg { format!("-{out}") } else { out }
}

pub fn trim_zeros(s: String) -> String {
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
}

pub fn compact(v: f64) -> String {
    let a = v.abs();
    if a >= 1e9 {
        format!("{}B", trim_zeros(format!("{:.2}", v / 1e9)))
    } else if a >= 1e6 {
        format!("{}M", trim_zeros(format!("{:.2}", v / 1e6)))
    } else if a >= 1e4 {
        format!("{}K", trim_zeros(format!("{:.1}", v / 1e3)))
    } else if a >= 1e3 {
        group(format!("{:.0}", v))
    } else if v.fract() == 0.0 {
        format!("{}", v as i64)
    } else {
        trim_zeros(format!("{:.2}", v))
    }
}

pub fn fmt_num(v: f64, fmt: NumFmt, cur: &str) -> String {
    if v.is_nan() {
        return String::new();
    }
    match fmt {
        NumFmt::Auto => compact(v),
        NumFmt::Integer => group(format!("{:.0}", v)),
        NumFmt::Decimal => group(format!("{:.2}", v)),
        NumFmt::Percent => format!("{}%", group(format!("{:.1}", v * 100.0))),
        NumFmt::Currency => {
            if v.abs() >= 1e4 {
                let c = compact(v);
                match c.strip_prefix('-') {
                    Some(r) => format!("-{cur}{r}"),
                    None => format!("{cur}{c}"),
                }
            } else {
                let g = group(format!("{:.2}", v));
                match g.strip_prefix('-') {
                    Some(r) => format!("-{cur}{r}"),
                    None => format!("{cur}{g}"),
                }
            }
        }
    }
}

pub fn axis_fmt(v: f64, fmt: NumFmt, cur: &str) -> String {
    match fmt {
        NumFmt::Percent => format!("{}%", trim_zeros(format!("{:.1}", v * 100.0))),
        NumFmt::Currency => format!("{cur}{}", compact(v)),
        _ => compact(v),
    }
}

pub fn nice_ticks(lo: f64, hi: f64, target: usize) -> (f64, f64, f64) {
    let range = (hi - lo).max(1e-9);
    let raw = range / target as f64;
    let mag = 10f64.powf(raw.log10().floor());
    let norm = raw / mag;
    let step = if norm <= 1.0 { 1.0 } else if norm <= 2.0 { 2.0 } else if norm <= 5.0 { 5.0 } else { 10.0 } * mag;
    ((lo / step).floor() * step, (hi / step).ceil() * step, step)
}


pub const PALETTE_NAMES: [&str; 4] = ["Dive", "Sunset", "Forest", "Slate"];

/// The eight series colours of a palette, as 0xRRGGBB.
pub fn palette(i: usize) -> [u32; 8] {
    match i % 4 {
        0 => [0x1FB5A3, 0x4C7CF3, 0xF5A524, 0xE5586E, 0x8B6CEF, 0x4FC36B, 0xF27D42, 0x5BC0EB],
        1 => [0xE76F51, 0xF4A261, 0xE9C46A, 0x2A9D8F, 0x457B9D, 0xD62828, 0x9B5DE5, 0xF15BB5],
        2 => [0x2D6A4F, 0x52B788, 0x95D5B2, 0xB08968, 0x6A994E, 0xA7C957, 0x386641, 0xBC4749],
        _ => [0x3B82F6, 0x64748B, 0x94A3B8, 0x1D4ED8, 0x475569, 0x93C5FD, 0x0EA5E9, 0xCBD5E1],
    }
}

/// Colours of a report page: background, card, card border, text, secondary text, grid lines.
pub fn page_theme(dark: bool) -> [u32; 6] {
    if dark {
        [0x181C26, 0x222734, 0x32394A, 0xE8ECF4, 0x969FB2, 0x343B4D]
    } else {
        [0xF0F2F6, 0xFFFFFF, 0xDFE3EB, 0x1F2430, 0x6E7687, 0xE5E8EF]
    }
}

pub fn hex(c: u32) -> String {
    format!("#{c:06X}")
}
