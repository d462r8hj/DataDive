//! Drawing of the report visuals with plain egui painting (no chart library),
//! plus number formatting, palettes and the little visual-type icons.

use crate::engine::VisualData;
use crate::model::*;
use eframe::egui::{self, epaint, Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, Vec2};

pub struct PageTheme {
    pub bg: Color32,
    pub card: Color32,
    pub card_border: Color32,
    pub text: Color32,
    pub sub: Color32,
    pub grid: Color32,
}

pub fn page_theme(dark: bool) -> PageTheme {
    if dark {
        PageTheme {
            bg: Color32::from_rgb(24, 28, 38),
            card: Color32::from_rgb(34, 39, 52),
            card_border: Color32::from_rgb(50, 57, 74),
            text: Color32::from_rgb(232, 236, 244),
            sub: Color32::from_rgb(150, 159, 178),
            grid: Color32::from_rgb(52, 59, 77),
        }
    } else {
        PageTheme {
            bg: Color32::from_rgb(240, 242, 246),
            card: Color32::WHITE,
            card_border: Color32::from_rgb(223, 227, 235),
            text: Color32::from_rgb(31, 36, 48),
            sub: Color32::from_rgb(110, 118, 135),
            grid: Color32::from_rgb(229, 232, 239),
        }
    }
}

pub const PALETTE_NAMES: [&str; 4] = ["Dive", "Sunset", "Forest", "Slate"];

pub fn palette(i: usize) -> [Color32; 8] {
    let h = |v: u32| Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
    match i % 4 {
        0 => [0x1FB5A3, 0x4C7CF3, 0xF5A524, 0xE5586E, 0x8B6CEF, 0x4FC36B, 0xF27D42, 0x5BC0EB].map(h),
        1 => [0xE76F51, 0xF4A261, 0xE9C46A, 0x2A9D8F, 0x457B9D, 0xD62828, 0x9B5DE5, 0xF15BB5].map(h),
        2 => [0x2D6A4F, 0x52B788, 0x95D5B2, 0xB08968, 0x6A994E, 0xA7C957, 0x386641, 0xBC4749].map(h),
        _ => [0x3B82F6, 0x64748B, 0x94A3B8, 0x1D4ED8, 0x475569, 0x93C5FD, 0x0EA5E9, 0xCBD5E1].map(h),
    }
}

// ------------------------------------------------------------------ number formats

fn group(s: String) -> String {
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

fn trim_zeros(s: String) -> String {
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

fn axis_fmt(v: f64, fmt: NumFmt, cur: &str) -> String {
    match fmt {
        NumFmt::Percent => format!("{}%", trim_zeros(format!("{:.1}", v * 100.0))),
        NumFmt::Currency => format!("{cur}{}", compact(v)),
        _ => compact(v),
    }
}

fn nice_ticks(lo: f64, hi: f64, target: usize) -> (f64, f64, f64) {
    let range = (hi - lo).max(1e-9);
    let raw = range / target as f64;
    let mag = 10f64.powf(raw.log10().floor());
    let norm = raw / mag;
    let step = if norm <= 1.0 { 1.0 } else if norm <= 2.0 { 2.0 } else if norm <= 5.0 { 5.0 } else { 10.0 } * mag;
    ((lo / step).floor() * step, (hi / step).ceil() * step, step)
}

// ------------------------------------------------------------------ helpers

pub struct DrawOut {
    /// Category (or choice) under the pointer.
    pub hover_idx: Option<usize>,
    pub tooltip: Option<String>,
    /// Table / slicer: how far the content can be scrolled.
    pub max_scroll: f32,
}

impl DrawOut {
    fn none() -> Self {
        DrawOut { hover_idx: None, tooltip: None, max_scroll: 0.0 }
    }
}

fn fnt(size: f32) -> FontId {
    FontId::proportional(size.max(7.0))
}

fn tw(p: &Painter, s: &str, size: f32) -> f32 {
    p.layout_no_wrap(s.to_string(), fnt(size), Color32::WHITE).size().x
}

fn fit_text(p: &Painter, s: &str, size: f32, max_w: f32) -> String {
    if tw(p, s, size) <= max_w {
        return s.to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    let mut n = chars.len();
    while n > 1 {
        n -= 1;
        let t: String = chars[..n].iter().collect::<String>() + "…";
        if tw(p, &t, size) <= max_w {
            return t;
        }
    }
    "…".into()
}

fn dim(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

pub struct Ctx<'a> {
    pub painter: &'a Painter,
    pub rect: Rect,
    pub s: f32,
    pub v: &'a Visual,
    pub d: &'a VisualData,
    pub th: &'a PageTheme,
    pub pal: [Color32; 8],
    pub cur: &'a str,
    pub hover: Option<Pos2>,
    /// Index of the cross-filter selection in this visual's categories.
    pub selected: Option<usize>,
    pub scroll: f32,
}

pub fn draw_placeholder(p: &Painter, rect: Rect, s: f32, th: &PageTheme, kind: VisualKind, msg: &str) {
    let c = rect.center();
    let icon_rect = Rect::from_center_size(Pos2::new(c.x, c.y - 10.0 * s), Vec2::splat(30.0 * s));
    draw_icon(p, icon_rect, kind, dim(th.sub, 150));
    let size = 11.0 * s;
    let w = (rect.width() - 16.0 * s).max(20.0);
    let galley = p.layout(msg.to_string(), fnt(size), th.sub, w);
    let pos = Pos2::new(c.x - galley.size().x / 2.0, c.y + 14.0 * s);
    p.galley(pos, galley, th.sub);
}

pub fn draw_visual(cx: &Ctx) -> DrawOut {
    let v = cx.v;
    if v.kind == VisualKind::TextBox {
        return draw_text(cx);
    }
    if let Some(e) = &cx.d.error {
        let msg = if v.note.is_empty() { e.clone() } else { format!("{e}\n{}", v.note) };
        draw_placeholder(cx.painter, cx.rect, cx.s, cx.th, v.kind, &msg);
        return DrawOut::none();
    }
    match v.kind {
        VisualKind::ColumnChart => axis_chart(cx, false, false, false),
        VisualKind::BarChart => axis_chart(cx, true, false, false),
        VisualKind::LineChart => axis_chart(cx, false, true, false),
        VisualKind::AreaChart => axis_chart(cx, false, true, true),
        VisualKind::Donut => donut(cx),
        VisualKind::Card => card(cx),
        VisualKind::Table => table(cx),
        VisualKind::Slicer => slicer(cx),
        VisualKind::TextBox => unreachable!(),
    }
}

fn draw_text(cx: &Ctx) -> DrawOut {
    let size = (cx.v.h * 0.42).clamp(12.0, 34.0) * cx.s;
    let w = cx.rect.width() - 8.0 * cx.s;
    let g = cx.painter.layout(cx.v.text.clone(), fnt(size), cx.th.text, w.max(10.0));
    cx.painter.galley(Pos2::new(cx.rect.left() + 4.0 * cx.s, cx.rect.top() + 4.0 * cx.s), g, cx.th.text);
    DrawOut::none()
}

fn card(cx: &Ctx) -> DrawOut {
    let Some(s0) = cx.d.series.first() else { return DrawOut::none() };
    let val = s0.values.first().copied().flatten();
    let txt = val.map(|x| fmt_num(x, s0.fmt, cx.cur)).unwrap_or_else(|| "(blank)".into());
    let mut size = (cx.rect.height() * 0.42).min(cx.rect.width() * 0.2).max(14.0);
    while size > 12.0 && tw(cx.painter, &txt, size) > cx.rect.width() - 12.0 * cx.s {
        size -= 1.0;
    }
    let c = cx.rect.center();
    cx.painter.text(Pos2::new(c.x, c.y - 6.0 * cx.s), Align2::CENTER_CENTER, txt, fnt(size), cx.th.text);
    let label = fit_text(cx.painter, &s0.name, 11.0 * cx.s, cx.rect.width() - 8.0 * cx.s);
    cx.painter.text(
        Pos2::new(c.x, cx.rect.bottom() - 12.0 * cx.s),
        Align2::CENTER_CENTER,
        label,
        fnt(11.0 * cx.s),
        cx.th.sub,
    );
    DrawOut::none()
}

fn table(cx: &Ctx) -> DrawOut {
    let (p, s, d, th) = (cx.painter, cx.s, cx.d, cx.th);
    let ncol = d.headers.len().max(1);
    let row_h = 24.0 * s;
    let head_h = 28.0 * s;
    // Column widths: by content, scaled to fit.
    let fs = 11.0 * s;
    let mut widths: Vec<f32> = d
        .headers
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let mut w = tw(p, h, fs) + 16.0 * s;
            for r in d.rows.iter().take(40) {
                if let Some(c) = r.get(i) {
                    w = w.max(tw(p, c, fs) + 16.0 * s);
                }
            }
            w.min(220.0 * s)
        })
        .collect();
    let total: f32 = widths.iter().sum();
    let avail = cx.rect.width();
    if total > 0.0 {
        let k = avail / total;
        if k < 1.0 {
            widths.iter_mut().for_each(|w| *w *= k);
        } else {
            let extra = (avail - total) / ncol as f32;
            widths.iter_mut().for_each(|w| *w += extra);
        }
    }
    let body_h = (cx.rect.height() - head_h).max(0.0);
    let content_h = d.rows.len() as f32 * row_h;
    let max_scroll = (content_h - body_h).max(0.0);
    let scroll = cx.scroll.clamp(0.0, max_scroll);
    let bp = p.with_clip_rect(Rect::from_min_max(
        Pos2::new(cx.rect.left(), cx.rect.top() + head_h),
        cx.rect.max,
    ));
    for (ri, row) in d.rows.iter().enumerate() {
        let y = cx.rect.top() + head_h + ri as f32 * row_h - scroll;
        if y + row_h < cx.rect.top() + head_h || y > cx.rect.bottom() {
            continue;
        }
        if ri % 2 == 1 {
            bp.rect_filled(
                Rect::from_min_size(Pos2::new(cx.rect.left(), y), Vec2::new(avail, row_h)),
                0.0,
                dim(th.grid, 90),
            );
        }
        let mut x = cx.rect.left();
        for (ci, cell) in row.iter().enumerate() {
            let w = widths.get(ci).copied().unwrap_or(60.0 * s);
            let right = d.numeric_cols.get(ci).copied().unwrap_or(false);
            let t = fit_text(p, cell, fs, w - 12.0 * s);
            if right {
                bp.text(Pos2::new(x + w - 8.0 * s, y + row_h / 2.0), Align2::RIGHT_CENTER, t, fnt(fs), th.text);
            } else {
                bp.text(Pos2::new(x + 8.0 * s, y + row_h / 2.0), Align2::LEFT_CENTER, t, fnt(fs), th.text);
            }
            x += w;
        }
    }
    // header
    p.rect_filled(Rect::from_min_size(cx.rect.min, Vec2::new(avail, head_h)), 0.0, dim(th.grid, 160));
    let mut x = cx.rect.left();
    for (ci, h) in d.headers.iter().enumerate() {
        let w = widths[ci];
        let right = d.numeric_cols.get(ci).copied().unwrap_or(false);
        let t = fit_text(p, h, fs, w - 12.0 * s);
        if right {
            p.text(Pos2::new(x + w - 8.0 * s, cx.rect.top() + head_h / 2.0), Align2::RIGHT_CENTER, t, fnt(fs), th.text);
        } else {
            p.text(Pos2::new(x + 8.0 * s, cx.rect.top() + head_h / 2.0), Align2::LEFT_CENTER, t, fnt(fs), th.text);
        }
        x += w;
    }
    if max_scroll > 0.0 {
        let tr = body_h * (body_h / content_h);
        let ty = cx.rect.top() + head_h + (body_h - tr) * (scroll / max_scroll);
        p.rect_filled(
            Rect::from_min_size(Pos2::new(cx.rect.right() - 4.0 * s, ty), Vec2::new(3.0 * s, tr)),
            2.0,
            dim(th.sub, 140),
        );
    }
    let mut out = DrawOut::none();
    out.max_scroll = max_scroll;
    if d.total_rows > d.rows.len() {
        out.tooltip = None;
    }
    out
}

fn slicer(cx: &Ctx) -> DrawOut {
    let (p, s, d, th) = (cx.painter, cx.s, cx.d, cx.th);
    let row_h = 24.0 * s;
    let content_h = d.choices.len() as f32 * row_h;
    let max_scroll = (content_h - cx.rect.height()).max(0.0);
    let scroll = cx.scroll.clamp(0.0, max_scroll);
    let mut out = DrawOut::none();
    out.max_scroll = max_scroll;
    let any_sel = !cx.v.slicer_sel.is_empty();
    for (i, c) in d.choices.iter().enumerate() {
        let y = cx.rect.top() + i as f32 * row_h - scroll;
        if y + row_h < cx.rect.top() || y > cx.rect.bottom() {
            continue;
        }
        let r = Rect::from_min_size(Pos2::new(cx.rect.left(), y), Vec2::new(cx.rect.width(), row_h));
        let sel = cx.v.slicer_sel.contains(c);
        let hov = cx.hover.map(|h| r.contains(h) && cx.rect.contains(h)).unwrap_or(false);
        if hov {
            out.hover_idx = Some(i);
            p.rect_filled(r, 3.0, dim(th.grid, 160));
        }
        let b = Rect::from_center_size(Pos2::new(r.left() + 12.0 * s, r.center().y), Vec2::splat(13.0 * s));
        if sel {
            p.rect_filled(b, 2.0, cx.pal[cx.v.color_offset % 8]);
            let pts = vec![
                Pos2::new(b.left() + 3.0 * s, b.center().y),
                Pos2::new(b.center().x - 0.5 * s, b.bottom() - 3.5 * s),
                Pos2::new(b.right() - 2.5 * s, b.top() + 3.5 * s),
            ];
            p.add(Shape::line(pts, Stroke::new(1.6 * s, Color32::WHITE)));
        } else {
            p.rect_stroke(b, 2.0, Stroke::new(1.0, th.sub), egui::StrokeKind::Inside);
        }
        let col = if any_sel && !sel { th.sub } else { th.text };
        let t = fit_text(p, c, 11.5 * s, r.width() - 34.0 * s);
        p.text(Pos2::new(r.left() + 25.0 * s, r.center().y), Align2::LEFT_CENTER, t, fnt(11.5 * s), col);
    }
    out
}

fn donut(cx: &Ctx) -> DrawOut {
    let (p, s, d, th) = (cx.painter, cx.s, cx.d, cx.th);
    let mut out = DrawOut::none();
    let Some(ser) = d.series.first() else { return out };
    let vals: Vec<f64> = ser.values.iter().map(|v| v.unwrap_or(0.0).max(0.0)).collect();
    let total: f64 = vals.iter().sum();
    if total <= 0.0 || vals.is_empty() {
        draw_placeholder(p, cx.rect, s, th, VisualKind::Donut, "No positive values to show");
        return out;
    }
    let legend_w = (cx.rect.width() * 0.42).min(150.0 * s);
    let ring_area = Rect::from_min_max(cx.rect.min, Pos2::new(cx.rect.right() - legend_w, cx.rect.bottom()));
    let r_out = (ring_area.width().min(ring_area.height()) / 2.0 - 6.0 * s).max(10.0);
    let r_in = r_out * 0.6;
    let c = ring_area.center();
    let mut ang = -std::f32::consts::FRAC_PI_2;
    let hover_ang = cx.hover.and_then(|h| {
        let dv = h - c;
        let dist = dv.length();
        if dist >= r_in && dist <= r_out {
            let mut a = dv.y.atan2(dv.x) + std::f32::consts::FRAC_PI_2;
            if a < 0.0 {
                a += std::f32::consts::TAU;
            }
            Some(a)
        } else {
            None
        }
    });
    let mut acc = 0.0f32;
    for (i, v) in vals.iter().enumerate() {
        let sweep = (*v / total) as f32 * std::f32::consts::TAU;
        if sweep <= 0.0 {
            continue;
        }
        if let Some(h) = hover_ang {
            if h >= acc && h < acc + sweep {
                out.hover_idx = Some(i);
            }
        }
        acc += sweep;
        let _ = ang;
        ang += 0.0;
    }
    ang = -std::f32::consts::FRAC_PI_2;
    for (i, v) in vals.iter().enumerate() {
        let sweep = (*v / total) as f32 * std::f32::consts::TAU;
        if sweep <= 0.0 {
            continue;
        }
        let mut col = cx.pal[(i + cx.v.color_offset) % 8];
        let active = out.hover_idx == Some(i) || cx.selected == Some(i);
        if (cx.selected.is_some() && cx.selected != Some(i)) && !active {
            col = dim(col, 90);
        }
        let ro = if out.hover_idx == Some(i) { r_out + 3.0 * s } else { r_out };
        let steps = ((sweep / 0.06).ceil() as usize).max(2);
        let mut mesh = epaint::Mesh::default();
        for k in 0..=steps {
            let a = ang + sweep * k as f32 / steps as f32;
            let (sn, cs) = a.sin_cos();
            mesh.colored_vertex(c + Vec2::new(cs, sn) * ro, col);
            mesh.colored_vertex(c + Vec2::new(cs, sn) * r_in, col);
        }
        for k in 0..steps as u32 {
            let b = k * 2;
            mesh.add_triangle(b, b + 1, b + 2);
            mesh.add_triangle(b + 1, b + 3, b + 2);
        }
        p.add(Shape::mesh(mesh));
        // thin separator
        let (sn, cs) = ang.sin_cos();
        p.line_segment([c + Vec2::new(cs, sn) * r_in, c + Vec2::new(cs, sn) * ro], Stroke::new(1.2, th.card));
        ang += sweep;
    }
    let ctext = fmt_num(total, ser.fmt, cx.cur);
    let mut csize = (r_in * 0.42).clamp(9.0, 22.0 * s);
    while csize > 8.0 && tw(p, &ctext, csize) > r_in * 1.7 {
        csize -= 1.0;
    }
    p.text(c, Align2::CENTER_CENTER, ctext, fnt(csize), th.text);
    // legend
    let row = 18.0 * s;
    let n = vals.len();
    let max_rows = ((cx.rect.height() - 8.0 * s) / row).floor().max(1.0) as usize;
    let shown = n.min(max_rows);
    let top = cx.rect.center().y - shown as f32 * row / 2.0;
    for i in 0..shown {
        let y = top + i as f32 * row + row / 2.0;
        let x = cx.rect.right() - legend_w + 4.0 * s;
        let col = cx.pal[(i + cx.v.color_offset) % 8];
        p.circle_filled(Pos2::new(x + 4.0 * s, y), 4.0 * s, col);
        let pct = vals[i] / total * 100.0;
        let label = format!("{}  {:.0}%", d.labels.get(i).cloned().unwrap_or_default(), pct);
        let t = fit_text(p, &label, 10.5 * s, legend_w - 16.0 * s);
        p.text(Pos2::new(x + 12.0 * s, y), Align2::LEFT_CENTER, t, fnt(10.5 * s), th.text);
        if let Some(h) = cx.hover {
            let r = Rect::from_min_size(Pos2::new(x - 2.0 * s, y - row / 2.0), Vec2::new(legend_w, row));
            if r.contains(h) {
                out.hover_idx = Some(i);
            }
        }
    }
    if let Some(i) = out.hover_idx {
        out.tooltip = Some(format!(
            "{}\n{}: {} ({:.1}%)",
            d.labels.get(i).cloned().unwrap_or_default(),
            ser.name,
            fmt_num(vals[i], ser.fmt, cx.cur),
            vals[i] / total * 100.0
        ));
    }
    out
}

/// Column, bar, line and area charts.
fn axis_chart(cx: &Ctx, horizontal: bool, line: bool, area: bool) -> DrawOut {
    let (p, s, d, th) = (cx.painter, cx.s, cx.d, cx.th);
    let mut out = DrawOut::none();
    let n = d.labels.len();
    if n == 0 || d.series.is_empty() {
        draw_placeholder(p, cx.rect, s, th, cx.v.kind, "No data for the current filters");
        return out;
    }
    let fs = 10.0 * s;
    let fmt0 = d.series[0].fmt;
    let (mut lo, mut hi) = (0.0f64, f64::MIN);
    for ser in &d.series {
        for v in ser.values.iter().flatten() {
            lo = lo.min(*v);
            hi = hi.max(*v);
        }
    }
    if hi == f64::MIN || hi <= lo {
        hi = lo + 1.0;
    }
    let (tlo, thi, step) = nice_ticks(lo, hi, if horizontal { 4 } else { 5 });
    let mut ticks = vec![];
    let mut t = tlo;
    while t <= thi + step * 0.001 {
        ticks.push(t);
        t += step;
    }
    let multi = d.series.len() > 1;
    let legend_h = if multi { 18.0 * s } else { 0.0 };
    let pad = 6.0 * s;

    let val_label_w = ticks.iter().map(|t| tw(p, &axis_fmt(*t, fmt0, cx.cur), fs)).fold(0.0, f32::max);
    let cat_label_w = d.labels.iter().map(|l| tw(p, l, fs)).fold(0.0, f32::max);
    let (left, bottom) = if horizontal {
        (cat_label_w.min(cx.rect.width() * 0.32) + 10.0 * s, 18.0 * s)
    } else {
        (val_label_w + 10.0 * s, 20.0 * s)
    };
    let plot = Rect::from_min_max(
        Pos2::new(cx.rect.left() + left, cx.rect.top() + legend_h + pad),
        Pos2::new(cx.rect.right() - pad - 4.0 * s, cx.rect.bottom() - bottom),
    );
    if plot.width() < 20.0 || plot.height() < 20.0 {
        return out;
    }
    // legend
    if multi {
        let mut x = cx.rect.left() + 4.0 * s;
        for (i, ser) in d.series.iter().enumerate() {
            let col = cx.pal[(i + cx.v.color_offset) % 8];
            p.circle_filled(Pos2::new(x + 4.0 * s, cx.rect.top() + 8.0 * s), 4.0 * s, col);
            let name = fit_text(p, &ser.name, fs, 140.0 * s);
            let w = tw(p, &name, fs);
            p.text(Pos2::new(x + 12.0 * s, cx.rect.top() + 8.0 * s), Align2::LEFT_CENTER, name, fnt(fs), th.sub);
            x += w + 28.0 * s;
        }
    }
    let span = (thi - tlo).max(1e-9);
    let vpos = |v: f64| -> f32 {
        let f = ((v - tlo) / span) as f32;
        if horizontal { plot.left() + f * plot.width() } else { plot.bottom() - f * plot.height() }
    };
    // grid + value axis labels
    for t in &ticks {
        let a = vpos(*t);
        let label = axis_fmt(*t, fmt0, cx.cur);
        if horizontal {
            p.line_segment([Pos2::new(a, plot.top()), Pos2::new(a, plot.bottom())], Stroke::new(1.0, th.grid));
            p.text(Pos2::new(a, plot.bottom() + 3.0 * s), Align2::CENTER_TOP, label, fnt(fs), th.sub);
        } else {
            p.line_segment([Pos2::new(plot.left(), a), Pos2::new(plot.right(), a)], Stroke::new(1.0, th.grid));
            p.text(Pos2::new(plot.left() - 5.0 * s, a), Align2::RIGHT_CENTER, label, fnt(fs), th.sub);
        }
    }
    let zero = vpos(0.0);
    let slot = if horizontal { plot.height() / n as f32 } else { plot.width() / n as f32 };
    let center = |i: usize| -> f32 {
        if horizontal { plot.top() + slot * (i as f32 + 0.5) } else { plot.left() + slot * (i as f32 + 0.5) }
    };
    // category labels
    let label_every = {
        let need = if horizontal { fs * 1.6 } else { cat_label_w + 8.0 * s };
        if !horizontal && slot >= 38.0 * s {
            1
        } else {
            ((need / slot).ceil() as usize).max(1)
        }
    };
    for i in (0..n).step_by(label_every) {
        if horizontal {
            let t = fit_text(p, &d.labels[i], fs, left - 10.0 * s);
            p.text(Pos2::new(plot.left() - 5.0 * s, center(i)), Align2::RIGHT_CENTER, t, fnt(fs), th.sub);
        } else {
            let t = fit_text(p, &d.labels[i], fs, slot * label_every as f32 - 4.0 * s);
            p.text(Pos2::new(center(i), plot.bottom() + 4.0 * s), Align2::CENTER_TOP, t, fnt(fs), th.sub);
        }
    }
    // hover
    if let Some(h) = cx.hover {
        if plot.expand(2.0).contains(h) {
            let f = if horizontal { (h.y - plot.top()) / slot } else { (h.x - plot.left()) / slot };
            let i = f.floor() as isize;
            if i >= 0 && (i as usize) < n {
                out.hover_idx = Some(i as usize);
            }
        }
    }
    if let Some(i) = out.hover_idx {
        let r = if horizontal {
            Rect::from_min_max(Pos2::new(plot.left(), plot.top() + slot * i as f32), Pos2::new(plot.right(), plot.top() + slot * (i as f32 + 1.0)))
        } else {
            Rect::from_min_max(Pos2::new(plot.left() + slot * i as f32, plot.top()), Pos2::new(plot.left() + slot * (i as f32 + 1.0), plot.bottom()))
        };
        p.rect_filled(r, 0.0, dim(th.grid, 110));
    }
    let ns = d.series.len();
    let faded = |i: usize| cx.selected.is_some() && cx.selected != Some(i);
    if !line {
        let group_w = slot * 0.72;
        let bw = group_w / ns as f32;
        for (si, ser) in d.series.iter().enumerate() {
            let base = cx.pal[(si + cx.v.color_offset) % 8];
            for (i, v) in ser.values.iter().enumerate() {
                let Some(v) = v else { continue };
                let col = if faded(i) { dim(base, 70) } else { base };
                let off = -group_w / 2.0 + bw * si as f32;
                let a = vpos(*v);
                let r = if horizontal {
                    let (x0, x1) = (zero.min(a), zero.max(a));
                    Rect::from_min_max(Pos2::new(x0, center(i) + off + 0.5), Pos2::new(x1.max(x0 + 1.0), center(i) + off + bw - 0.5))
                } else {
                    let (y0, y1) = (zero.min(a), zero.max(a));
                    Rect::from_min_max(Pos2::new(center(i) + off + 0.5, y0), Pos2::new(center(i) + off + bw - 0.5, y1.max(y0 + 1.0)))
                };
                p.rect_filled(r, 2.0 * s.min(1.5), col);
                if cx.v.labels && ns == 1 {
                    let t = fmt_num(*v, ser.fmt, cx.cur);
                    if horizontal {
                        p.text(Pos2::new(r.right() + 3.0 * s, r.center().y), Align2::LEFT_CENTER, t, fnt(fs), th.text);
                    } else if bw > tw(p, &t, fs) * 0.9 {
                        p.text(Pos2::new(r.center().x, r.top() - 2.0 * s), Align2::CENTER_BOTTOM, t, fnt(fs), th.text);
                    }
                }
            }
        }
    } else {
        for (si, ser) in d.series.iter().enumerate() {
            let col = cx.pal[(si + cx.v.color_offset) % 8];
            let pts: Vec<Option<Pos2>> =
                ser.values.iter().enumerate().map(|(i, v)| v.map(|v| Pos2::new(center(i), vpos(v)))).collect();
            if area {
                let mut mesh = epaint::Mesh::default();
                let fill = dim(col, if ns > 1 { 70 } else { 110 });
                for w in pts.windows(2) {
                    if let [Some(a), Some(b)] = w {
                        let i = mesh.vertices.len() as u32;
                        mesh.colored_vertex(*a, fill);
                        mesh.colored_vertex(*b, fill);
                        mesh.colored_vertex(Pos2::new(b.x, zero), fill);
                        mesh.colored_vertex(Pos2::new(a.x, zero), fill);
                        mesh.add_triangle(i, i + 1, i + 2);
                        mesh.add_triangle(i, i + 2, i + 3);
                    }
                }
                p.add(Shape::mesh(mesh));
            }
            let mut run: Vec<Pos2> = vec![];
            for pt in pts.iter().chain(std::iter::once(&None)) {
                match pt {
                    Some(q) => run.push(*q),
                    None => {
                        if run.len() > 1 {
                            p.add(Shape::line(std::mem::take(&mut run), Stroke::new(2.0 * s.min(1.4), col)));
                        } else {
                            run.clear();
                        }
                    }
                }
            }
            for (i, pt) in pts.iter().enumerate() {
                if let Some(q) = pt {
                    let big = out.hover_idx == Some(i) || cx.selected == Some(i);
                    if n <= 36 || big {
                        p.circle_filled(*q, if big { 4.5 * s } else { 2.6 * s }, col);
                    }
                    if cx.v.labels && ns == 1 && n <= 14 {
                        let t = fmt_num(ser.values[i].unwrap_or(0.0), ser.fmt, cx.cur);
                        p.text(Pos2::new(q.x, q.y - 6.0 * s), Align2::CENTER_BOTTOM, t, fnt(fs), th.text);
                    }
                }
            }
        }
    }
    // zero line
    if horizontal {
        p.line_segment([Pos2::new(zero, plot.top()), Pos2::new(zero, plot.bottom())], Stroke::new(1.0, th.sub));
    } else {
        p.line_segment([Pos2::new(plot.left(), zero), Pos2::new(plot.right(), zero)], Stroke::new(1.0, th.sub));
    }
    if let Some(i) = out.hover_idx {
        let mut t = d.labels[i].clone();
        for ser in &d.series {
            let val = ser.values[i].map(|v| fmt_num(v, ser.fmt, cx.cur)).unwrap_or_else(|| "(blank)".into());
            t.push_str(&format!("\n{}: {}", ser.name, val));
        }
        out.tooltip = Some(t);
    }
    out
}

// ------------------------------------------------------------------ icons

pub fn draw_icon(p: &Painter, r: Rect, kind: VisualKind, col: Color32) {
    let (x, y, w, h) = (r.left(), r.top(), r.width(), r.height());
    let pt = |fx: f32, fy: f32| Pos2::new(x + fx * w, y + fy * h);
    let st = Stroke::new((w / 12.0).max(1.2), col);
    match kind {
        VisualKind::ColumnChart => {
            for (i, hh) in [0.45, 0.8, 0.6, 0.95].iter().enumerate() {
                let x0 = 0.08 + i as f32 * 0.23;
                p.rect_filled(Rect::from_min_max(pt(x0, 1.0 - hh), pt(x0 + 0.16, 0.95)), 1.0, col);
            }
        }
        VisualKind::BarChart => {
            for (i, ww) in [0.5, 0.9, 0.65, 0.35].iter().enumerate() {
                let y0 = 0.06 + i as f32 * 0.24;
                p.rect_filled(Rect::from_min_max(pt(0.06, y0), pt(0.06 + ww, y0 + 0.16)), 1.0, col);
            }
        }
        VisualKind::LineChart => {
            p.add(Shape::line(vec![pt(0.05, 0.8), pt(0.32, 0.45), pt(0.55, 0.65), pt(0.95, 0.15)], st));
        }
        VisualKind::AreaChart => {
            let mut mesh = epaint::Mesh::default();
            let c = dim(col, 150);
            for q in [pt(0.05, 0.9), pt(0.05, 0.6), pt(0.35, 0.3), pt(0.65, 0.55), pt(0.95, 0.2), pt(0.95, 0.9)] {
                mesh.colored_vertex(q, c);
            }
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            mesh.add_triangle(0, 3, 4);
            mesh.add_triangle(0, 4, 5);
            p.add(Shape::mesh(mesh));
        }
        VisualKind::Donut => {
            let c = r.center();
            let rad = w.min(h) * 0.38;
            p.circle_stroke(c, rad, Stroke::new(w * 0.2, dim(col, 110)));
            let arc: Vec<Pos2> = (0..=14)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2 + i as f32 / 14.0 * 2.3;
                    c + Vec2::new(a.cos(), a.sin()) * rad
                })
                .collect();
            p.add(Shape::line(arc, Stroke::new(w * 0.2, col)));
        }
        VisualKind::Card => {
            p.rect_stroke(Rect::from_min_max(pt(0.05, 0.2), pt(0.95, 0.8)), 2.0, st, egui::StrokeKind::Inside);
            p.rect_filled(Rect::from_min_max(pt(0.2, 0.42), pt(0.6, 0.58)), 1.0, col);
        }
        VisualKind::Table => {
            p.rect_stroke(Rect::from_min_max(pt(0.05, 0.1), pt(0.95, 0.9)), 1.5, st, egui::StrokeKind::Inside);
            for fy in [0.37, 0.63] {
                p.line_segment([pt(0.05, fy), pt(0.95, fy)], st);
            }
            p.line_segment([pt(0.4, 0.1), pt(0.4, 0.9)], st);
        }
        VisualKind::Slicer => {
            for i in 0..3 {
                let fy = 0.15 + i as f32 * 0.3;
                p.rect_stroke(Rect::from_min_max(pt(0.08, fy), pt(0.26, fy + 0.18)), 1.0, st, egui::StrokeKind::Inside);
                p.rect_filled(Rect::from_min_max(pt(0.38, fy + 0.04), pt(0.92, fy + 0.14)), 1.0, col);
            }
        }
        VisualKind::TextBox => {
            for (i, ww) in [0.9, 0.7, 0.8].iter().enumerate() {
                let fy = 0.2 + i as f32 * 0.25;
                p.rect_filled(Rect::from_min_max(pt(0.05, fy), pt(0.05 + ww, fy + 0.1)), 1.0, col);
            }
        }
    }
}
