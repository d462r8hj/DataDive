//! The report page: one drawing area paints the page and its visuals with Cairo and Pango;
//! clicks select, cross-filter and toggle slicer values; drags move and resize visuals.

use crate::core::{rgb, J};
use crate::win;
use gtk::prelude::*;
use gtk::{cairo, pango};
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::f64::consts::PI;

const PAGE_W: f64 = 1280.0;
const PAGE_H: f64 = 720.0;

#[derive(Clone)]
enum Target {
    Category(usize),
    Choice(String),
}

#[derive(Clone)]
struct Hit {
    id: u64,
    rect: (f64, f64, f64, f64),
    target: Option<Target>,
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Move,
    Resize,
}

pub struct Canvas {
    pub area: gtk::DrawingArea,
    hits: RefCell<Vec<Hit>>,
    /// (visual, mode, dx, dy) while dragging, in page units
    drag: Cell<Option<(u64, Mode, f64, f64)>>,
    origin: Cell<(f64, f64, f64)>,
    start: Cell<(f64, f64)>,
}

impl Canvas {
    pub fn new() -> Canvas {
        let area = gtk::DrawingArea::builder().hexpand(true).vexpand(true).focusable(true).build();
        area.update_property(&[gtk::accessible::Property::Label("Report page")]);
        Canvas { area, hits: RefCell::default(), drag: Cell::new(None), origin: Cell::new((0.0, 0.0, 1.0)), start: Cell::new((0.0, 0.0)) }
    }

    /// Connect drawing and gestures (once the window exists).
    pub fn connect(&self) {
        self.area.set_draw_func(|_, cr, w, h| {
            let c = &win().canvas;
            c.draw(cr, w as f64, h as f64);
        });
        let drag = gtk::GestureDrag::new();
        drag.connect_drag_begin(|_, x, y| win().canvas.begin(x, y));
        drag.connect_drag_update(|_, dx, dy| win().canvas.update(dx, dy));
        drag.connect_drag_end(|_, dx, dy| win().canvas.end(dx, dy));
        self.area.add_controller(drag);
        let right = gtk::GestureClick::builder().button(3).build();
        right.connect_pressed(|_, _, x, y| win().canvas.context_menu(x, y));
        self.area.add_controller(right);
    }

    fn to_page(&self, x: f64, y: f64) -> (f64, f64) {
        let (ox, oy, s) = self.origin.get();
        ((x - ox) / s, (y - oy) / s)
    }

    fn visual_at(&self, px: f64, py: f64) -> Option<Value> {
        let w = win();
        let st = w.state.borrow();
        st.page["visuals"].as_array()?.iter().rev().find(|r| {
            let v = &r["visual"];
            px >= v.n("x") && px <= v.n("x") + v.n("w") && py >= v.n("y") && py <= v.n("y") + v.n("h")
        }).cloned()
    }

    fn begin(&self, x: f64, y: f64) {
        self.area.grab_focus();
        self.start.set((x, y));
        let (px, py) = self.to_page(x, y);
        let w = win();
        let selected = w.state.borrow().selected;
        // resize handle of the selected visual
        if let Some(sel) = selected {
            if let Some(r) = w.visual(sel) {
                let v = &r["visual"];
                let (hx, hy) = (v.n("x") + v.n("w"), v.n("y") + v.n("h"));
                let tol = 8.0 / self.origin.get().2;
                if (px - hx).abs() < tol && (py - hy).abs() < tol {
                    self.drag.set(Some((sel, Mode::Resize, 0.0, 0.0)));
                    return;
                }
            }
        }
        match self.visual_at(px, py) {
            Some(r) => self.drag.set(Some((r["visual"]["id"].as_u64().unwrap_or(0), Mode::Move, 0.0, 0.0))),
            None => self.drag.set(None),
        }
    }

    fn update(&self, dx: f64, dy: f64) {
        if let Some((id, mode, _, _)) = self.drag.get() {
            let s = self.origin.get().2;
            if dx.abs() + dy.abs() > 3.0 {
                self.drag.set(Some((id, mode, dx / s, dy / s)));
                self.area.queue_draw();
            }
        }
    }

    fn end(&self, dx: f64, dy: f64) {
        let w = win();
        let drag = self.drag.take();
        if dx.abs() + dy.abs() <= 3.0 {
            let (x, y) = self.start.get();
            self.click(x, y);
            return;
        }
        if let Some((id, mode, ddx, ddy)) = drag {
            if let Some(r) = w.visual(id) {
                let v = &r["visual"];
                w.state.borrow_mut().selected = Some(id);
                match mode {
                    Mode::Move => w.on_page("visual_move", json!({ "id": id, "x": v.n("x") + ddx, "y": v.n("y") + ddy })),
                    Mode::Resize => w.on_page("visual_move", json!({ "id": id, "w": v.n("w") + ddx, "h": v.n("h") + ddy })),
                };
            }
        }
    }

    fn click(&self, x: f64, y: f64) {
        let w = win();
        let (px, py) = self.to_page(x, y);
        let hit = self.hits.borrow().iter().rev().find(|h| {
            let (hx, hy, hw, hh) = h.rect;
            h.target.is_some() && x >= hx && x <= hx + hw && y >= hy && y <= hy + hh
        }).cloned();
        match self.visual_at(px, py) {
            None => {
                w.state.borrow_mut().selected = None;
                w.refresh();
            }
            Some(r) => {
                let id = r["visual"]["id"].as_u64().unwrap_or(0);
                w.state.borrow_mut().selected = Some(id);
                match hit.filter(|h| h.id == id).and_then(|h| h.target) {
                    Some(Target::Category(i)) => {
                        w.on_page("cross", json!({ "id": id, "index": i }));
                    }
                    Some(Target::Choice(c)) => {
                        w.on_page("slicer_toggle", json!({ "id": id, "value": c }));
                    }
                    None => w.refresh(),
                }
            }
        }
    }

    fn context_menu(&self, x: f64, y: f64) {
        let (px, py) = self.to_page(x, y);
        let Some(r) = self.visual_at(px, py) else { return };
        let id = r["visual"]["id"].as_u64().unwrap_or(0);
        let w = win();
        w.state.borrow_mut().selected = Some(id);
        w.refresh();
        let menu = gtk::gio::Menu::new();
        menu.append(Some("Duplicate"), Some("win.duplicate"));
        menu.append(Some("Copy"), Some("win.copy"));
        menu.append(Some("Bring to front"), Some("win.front"));
        menu.append(Some("Send to back"), Some("win.back"));
        menu.append(Some("Delete"), Some("win.delete"));
        let pop = gtk::PopoverMenu::from_model(Some(&menu));
        pop.set_parent(&self.area);
        pop.set_pointing_to(Some(&gtk::gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
        pop.set_has_arrow(false);
        pop.connect_closed(|p| {
            let p = p.clone();
            gtk::glib::idle_add_local_once(move || p.unparent());
        });
        pop.popup();
    }

    // ------------------------------------------------------------ drawing

    fn draw(&self, cr: &cairo::Context, w: f64, h: f64) {
        let win = win();
        let st = win.state.borrow();
        let page = &st.page;
        let s = ((w - 32.0) / PAGE_W).min((h - 32.0) / PAGE_H).max(0.2);
        let (ox, oy) = ((w - PAGE_W * s) / 2.0, (h - PAGE_H * s) / 2.0);
        self.origin.set((ox, oy, s));
        let th = &page["theme"];
        // page
        set(cr, &th.s("bg"));
        cr.rectangle(ox, oy, PAGE_W * s, PAGE_H * s);
        let _ = cr.fill();
        let mut hits = vec![];
        for r in page.a("visuals") {
            let v = &r["visual"];
            let id = v["id"].as_u64().unwrap_or(0);
            let (mut x, mut y, mut vw, mut vh) = (v.n("x"), v.n("y"), v.n("w"), v.n("h"));
            if let Some((did, mode, dx, dy)) = self.drag.get() {
                if did == id {
                    match mode {
                        Mode::Move => {
                            x += dx;
                            y += dy;
                        }
                        Mode::Resize => {
                            vw = (vw + dx).max(40.0);
                            vh = (vh + dy).max(24.0);
                        }
                    }
                }
            }
            let rect = (ox + x * s, oy + y * s, vw * s, vh * s);
            let _ = cr.save();
            draw_visual(cr, &r, th, rect, s, &mut hits, id);
            let _ = cr.restore();
            if st.selected == Some(id) {
                let accent = rgb("#0F766E");
                cr.set_source_rgb(accent.0, accent.1, accent.2);
                cr.set_line_width(2.0);
                round_rect(cr, rect.0, rect.1, rect.2, rect.3, 6.0 * s);
                let _ = cr.stroke();
                cr.rectangle(rect.0 + rect.2 - 5.0, rect.1 + rect.3 - 5.0, 10.0, 10.0);
                let _ = cr.fill();
            }
        }
        *self.hits.borrow_mut() = hits;
    }
}

fn set(cr: &cairo::Context, hex: &str) {
    let (r, g, b) = rgb(hex);
    cr.set_source_rgb(r, g, b);
}

fn set_a(cr: &cairo::Context, hex: &str, a: f64) {
    let (r, g, b) = rgb(hex);
    cr.set_source_rgba(r, g, b, a);
}

fn round_rect(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -PI / 2.0, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, PI / 2.0);
    cr.arc(x + r, y + h - r, r, PI / 2.0, PI);
    cr.arc(x + r, y + r, r, PI, 1.5 * PI);
    cr.close_path();
}

#[derive(Clone, Copy)]
enum Align {
    Left,
    Center,
    Right,
}

/// Text in one line (ellipsized to `max_w`), vertically centred on `y`. Returns the width.
fn text(cr: &cairo::Context, t: &str, size: f64, bold: bool, x: f64, y: f64, align: Align, max_w: f64) -> f64 {
    let layout = pangocairo::functions::create_layout(cr);
    let mut fd = pango::FontDescription::from_string(if bold { "Sans Bold" } else { "Sans" });
    fd.set_absolute_size(size.max(6.0) * pango::SCALE as f64);
    layout.set_font_description(Some(&fd));
    layout.set_text(t);
    if max_w > 0.0 {
        layout.set_width((max_w * pango::SCALE as f64) as i32);
        layout.set_ellipsize(pango::EllipsizeMode::End);
    }
    let (_, logical) = layout.pixel_extents();
    let tw = logical.width() as f64;
    let th = logical.height() as f64;
    let left = match align {
        Align::Left => x,
        Align::Center => x - tw / 2.0,
        Align::Right => x - tw,
    };
    cr.move_to(left, y - th / 2.0);
    pangocairo::functions::show_layout(cr, &layout);
    tw
}

fn text_width(cr: &cairo::Context, t: &str, size: f64) -> f64 {
    let layout = pangocairo::functions::create_layout(cr);
    let mut fd = pango::FontDescription::from_string("Sans");
    fd.set_absolute_size(size.max(6.0) * pango::SCALE as f64);
    layout.set_font_description(Some(&fd));
    layout.set_text(t);
    layout.pixel_extents().1.width() as f64
}

/// Wrapped text in a box (text boxes, placeholder messages).
fn paragraph(cr: &cairo::Context, t: &str, size: f64, x: f64, y: f64, w: f64, center: bool) {
    let layout = pangocairo::functions::create_layout(cr);
    let mut fd = pango::FontDescription::from_string("Sans");
    fd.set_absolute_size(size.max(6.0) * pango::SCALE as f64);
    layout.set_font_description(Some(&fd));
    layout.set_width((w.max(10.0) * pango::SCALE as f64) as i32);
    layout.set_wrap(pango::WrapMode::WordChar);
    if center {
        layout.set_alignment(pango::Alignment::Center);
    }
    layout.set_text(t);
    cr.move_to(x, y);
    pangocairo::functions::show_layout(cr, &layout);
}

fn draw_visual(cr: &cairo::Context, r: &Value, th: &Value, rect: (f64, f64, f64, f64), s: f64, hits: &mut Vec<Hit>, id: u64) {
    let v = &r["visual"];
    let kind = v.s("kind");
    let (x, y, w, h) = rect;
    hits.push(Hit { id, rect, target: None });
    if kind == "TextBox" {
        set(cr, &th.s("text"));
        paragraph(cr, &v.s("text"), (v.n("h") * 0.42).clamp(12.0, 34.0) * s, x + 4.0 * s, y + 4.0 * s, w - 8.0 * s, false);
        return;
    }
    set(cr, &th.s("card"));
    round_rect(cr, x, y, w, h, 6.0 * s);
    let _ = cr.fill_preserve();
    set(cr, &th.s("border"));
    cr.set_line_width(1.0);
    let _ = cr.stroke();
    let pad = 8.0 * s;
    let mut top = y + pad;
    if v.b("show_title") && !r.s("title").is_empty() {
        set(cr, &th.s("text"));
        text(cr, &r.s("title"), 12.0 * s, true, x + pad, top + 7.0 * s, Align::Left, w - 2.0 * pad);
        top += 18.0 * s;
    }
    let body = (x + pad, top, w - 2.0 * pad, (y + h - pad - top).max(0.0));
    cr.rectangle(body.0 - 2.0, body.1 - 2.0, body.2 + 4.0, body.3 + 4.0);
    cr.clip();
    let d = &r["data"];
    if !d["error"].is_null() {
        placeholder(cr, th, body, s, &d.s("error"));
        return;
    }
    match kind.as_str() {
        "Card" => card(cr, th, d, body, s),
        "Table" => table(cr, th, d, body, s),
        "Slicer" => slicer(cr, th, r, body, s, hits, id),
        "Donut" => donut(cr, th, r, body, s, hits, id),
        _ => axis_chart(cr, th, r, &kind, body, s, hits, id),
    }
}

fn placeholder(cr: &cairo::Context, th: &Value, (x, y, w, h): (f64, f64, f64, f64), s: f64, msg: &str) {
    set(cr, &th.s("sub"));
    paragraph(cr, msg, 11.0 * s, x + 4.0, y + h / 2.0 - 10.0 * s, w - 8.0, true);
}

fn card(cr: &cairo::Context, th: &Value, d: &Value, (x, y, w, h): (f64, f64, f64, f64), s: f64) {
    let c = &d["card"];
    let t = c.s("text");
    let mut size = (h * 0.42).min(w * 0.2).max(12.0);
    while size > 10.0 && text_width(cr, &t, size) > w - 8.0 {
        size -= 1.0;
    }
    set(cr, &th.s("text"));
    text(cr, &t, size, true, x + w / 2.0, y + h / 2.0 - 6.0 * s, Align::Center, 0.0);
    set(cr, &th.s("sub"));
    text(cr, &c.s("label"), 11.0 * s, false, x + w / 2.0, y + h - 7.0 * s, Align::Center, w - 8.0);
}

fn table(cr: &cairo::Context, th: &Value, d: &Value, (x, y, w, h): (f64, f64, f64, f64), s: f64) {
    let headers: Vec<String> = d.a("headers").iter().map(|v| v.as_str().unwrap_or("").to_string()).collect();
    let numeric: Vec<bool> = d.a("numeric_cols").iter().map(|v| v.as_bool().unwrap_or(false)).collect();
    let rows = d.a("rows");
    let n = headers.len().max(1);
    let fs = 11.0 * s;
    let mut widths: Vec<f64> = headers
        .iter()
        .enumerate()
        .map(|(i, hd)| {
            let mut m = text_width(cr, hd, fs) + 16.0 * s;
            for r in rows.iter().take(40) {
                m = m.max(text_width(cr, r[i].as_str().unwrap_or(""), fs) + 16.0 * s);
            }
            m.min(220.0 * s)
        })
        .collect();
    let total: f64 = widths.iter().sum();
    if total > 0.0 {
        if total > w {
            widths.iter_mut().for_each(|c| *c *= w / total);
        } else {
            let extra = (w - total) / n as f64;
            widths.iter_mut().for_each(|c| *c += extra);
        }
    }
    let (rh, hh) = (22.0 * s, 26.0 * s);
    set_a(cr, &th.s("grid"), 0.7);
    cr.rectangle(x, y, w, hh);
    let _ = cr.fill();
    let row = |cr: &cairo::Context, cells: Vec<String>, top: f64, height: f64, bold: bool| {
        let mut cx = x;
        for (i, c) in cells.iter().enumerate() {
            let cw = widths.get(i).copied().unwrap_or(60.0);
            if numeric.get(i).copied().unwrap_or(false) {
                text(cr, c, fs, bold, cx + cw - 6.0 * s, top + height / 2.0, Align::Right, cw - 10.0 * s);
            } else {
                text(cr, c, fs, bold, cx + 6.0 * s, top + height / 2.0, Align::Left, cw - 10.0 * s);
            }
            cx += cw;
        }
    };
    set(cr, &th.s("text"));
    row(cr, headers.clone(), y, hh, true);
    for (i, r) in rows.iter().enumerate() {
        let top = y + hh + i as f64 * rh;
        if top > y + h {
            break;
        }
        if i % 2 == 1 {
            set_a(cr, &th.s("grid"), 0.4);
            cr.rectangle(x, top, w, rh);
            let _ = cr.fill();
        }
        set(cr, &th.s("text"));
        row(cr, r.as_array().cloned().unwrap_or_default().iter().map(|c| c.as_str().unwrap_or("").to_string()).collect(), top, rh, false);
    }
}

fn slicer(cr: &cairo::Context, th: &Value, r: &Value, (x, y, w, h): (f64, f64, f64, f64), s: f64, hits: &mut Vec<Hit>, id: u64) {
    let sel: Vec<String> = r["visual"].a("slicer_sel").iter().filter_map(|v| v.as_str().map(String::from)).collect();
    let color = r["colors"][0].as_str().unwrap_or("#1FB5A3").to_string();
    let rh = 22.0 * s;
    for (i, c) in r["data"].a("choices").iter().enumerate() {
        let c = c.as_str().unwrap_or("").to_string();
        let top = y + i as f64 * rh;
        if top > y + h {
            break;
        }
        let on = sel.contains(&c);
        let b = 12.0 * s;
        let (bx, by) = (x + 2.0 * s, top + (rh - b) / 2.0);
        if on {
            set(cr, &color);
            round_rect(cr, bx, by, b, b, 2.0 * s);
            let _ = cr.fill();
            cr.set_source_rgb(1.0, 1.0, 1.0);
            cr.set_line_width(1.6 * s);
            cr.move_to(bx + 2.5 * s, by + b / 2.0);
            cr.line_to(bx + b / 2.0 - 0.5 * s, by + b - 3.0 * s);
            cr.line_to(bx + b - 2.0 * s, by + 3.0 * s);
            let _ = cr.stroke();
        } else {
            set(cr, &th.s("sub"));
            cr.set_line_width(1.0);
            round_rect(cr, bx + 0.5, by + 0.5, b - 1.0, b - 1.0, 2.0 * s);
            let _ = cr.stroke();
        }
        set(cr, if sel.is_empty() || on { &th["text"] } else { &th["sub"] }.as_str().unwrap_or("#000000"));
        text(cr, &c, 11.5 * s, false, x + 20.0 * s, top + rh / 2.0, Align::Left, w - 24.0 * s);
        hits.push(Hit { id, rect: (x, top, w, rh), target: Some(Target::Choice(c)) });
    }
}

fn donut(cr: &cairo::Context, th: &Value, r: &Value, (x, y, w, h): (f64, f64, f64, f64), s: f64, hits: &mut Vec<Hit>, id: u64) {
    let d = &r["data"];
    let labels: Vec<String> = d.a("labels").iter().map(|v| v.as_str().unwrap_or("").to_string()).collect();
    let s0 = d["series"][0].clone();
    let vals: Vec<f64> = s0.a("values").iter().map(|v| v.as_f64().unwrap_or(0.0).max(0.0)).collect();
    let total: f64 = vals.iter().sum();
    if total <= 0.0 {
        placeholder(cr, th, (x, y, w, h), s, "No positive values to show");
        return;
    }
    let colors: Vec<String> = r.a("colors").iter().map(|c| c.as_str().unwrap_or("#888888").to_string()).collect();
    let selected = r["selected"].as_u64().map(|i| i as usize);
    let legend_w = (w * 0.42).min(150.0 * s);
    let (cx, cy) = (x + (w - legend_w) / 2.0, y + h / 2.0);
    let ro = ((w - legend_w).min(h) / 2.0 - 4.0 * s).max(8.0);
    let ri = ro * 0.6;
    let mut a = -PI / 2.0;
    for (i, val) in vals.iter().enumerate() {
        let sweep = val / total * 2.0 * PI;
        set_a(cr, &colors[i % colors.len().max(1)], if selected.is_some() && selected != Some(i) { 0.35 } else { 1.0 });
        cr.arc(cx, cy, ro, a, a + sweep);
        cr.arc_negative(cx, cy, ri, a + sweep, a);
        cr.close_path();
        let _ = cr.fill();
        a += sweep;
    }
    set(cr, &th.s("text"));
    let tot = crate::core::call("format_number", json!({ "value": total, "fmt": s0["fmt"] })).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
    text(cr, &tot, 12.0 * s, true, cx, cy, Align::Center, ri * 1.8);
    let lx = x + w - legend_w + 6.0 * s;
    for (i, l) in labels.iter().enumerate().take(12) {
        let ly = y + 8.0 * s + i as f64 * 16.0 * s;
        set(cr, &colors[i % colors.len().max(1)]);
        cr.arc(lx + 4.0 * s, ly, 3.5 * s, 0.0, 2.0 * PI);
        let _ = cr.fill();
        set(cr, &th.s("sub"));
        let pct = format!("{:.0}%", vals.get(i).copied().unwrap_or(0.0) / total * 100.0);
        text(cr, &format!("{l}  {pct}"), 10.0 * s, false, lx + 11.0 * s, ly, Align::Left, legend_w - 18.0 * s);
        hits.push(Hit { id, rect: (lx, ly - 8.0 * s, legend_w - 6.0 * s, 16.0 * s), target: Some(Target::Category(i)) });
    }
}

#[allow(clippy::too_many_arguments)]
fn axis_chart(cr: &cairo::Context, th: &Value, r: &Value, kind: &str, (x, y, w, h): (f64, f64, f64, f64), s: f64, hits: &mut Vec<Hit>, id: u64) {
    let d = &r["data"];
    let labels: Vec<String> = d.a("labels").iter().map(|v| v.as_str().unwrap_or("").to_string()).collect();
    let series = d.a("series");
    if labels.is_empty() || series.is_empty() {
        placeholder(cr, th, (x, y, w, h), s, "No data for the current filters");
        return;
    }
    let horizontal = kind == "BarChart";
    let line = kind == "LineChart" || kind == "AreaChart";
    let colors: Vec<String> = r.a("colors").iter().map(|c| c.as_str().unwrap_or("#888888").to_string()).collect();
    let selected = r["selected"].as_u64().map(|i| i as usize);
    let show_labels = r["visual"].b("labels");
    let axis = &d["axis"];
    let (lo, hi) = (axis.n("min"), axis.n("max").max(axis.n("min") + 1e-9));
    let ticks: Vec<(f64, String)> = axis.a("ticks").iter().map(|t| (t.n("value"), t.s("label"))).collect();
    let fs = 9.5 * s;
    let n = labels.len();
    let multi = series.len() > 1;
    let legend_h = if multi { 16.0 * s } else { 0.0 };
    if multi {
        let mut lx = x;
        for (i, ser) in series.iter().enumerate() {
            set(cr, &colors[i % colors.len()]);
            cr.arc(lx + 4.0 * s, y + 7.0 * s, 3.5 * s, 0.0, 2.0 * PI);
            let _ = cr.fill();
            set(cr, &th.s("sub"));
            lx += text(cr, &ser.s("name"), fs, false, lx + 11.0 * s, y + 7.0 * s, Align::Left, 140.0 * s) + 26.0 * s;
        }
    }
    let val_w = ticks.iter().map(|t| text_width(cr, &t.1, fs)).fold(0.0, f64::max);
    let cat_w = labels.iter().map(|l| text_width(cr, l, fs)).fold(0.0, f64::max);
    let (left, bottom) = if horizontal { (cat_w.min(w * 0.32) + 8.0 * s, 16.0 * s) } else { (val_w + 8.0 * s, 18.0 * s) };
    let plot = (x + left, y + legend_h + 4.0 * s, (w - left - 4.0 * s).max(10.0), (h - legend_h - bottom - 4.0 * s).max(10.0));
    let vpos = |v: f64| -> f64 {
        let f = (v - lo) / (hi - lo);
        if horizontal { plot.0 + f * plot.2 } else { plot.1 + plot.3 - f * plot.3 }
    };
    // grid and value labels
    cr.set_line_width(1.0);
    for (t, l) in &ticks {
        let p = vpos(*t);
        set(cr, &th.s("grid"));
        if horizontal {
            cr.move_to(p.round() + 0.5, plot.1);
            cr.line_to(p.round() + 0.5, plot.1 + plot.3);
        } else {
            cr.move_to(plot.0, p.round() + 0.5);
            cr.line_to(plot.0 + plot.2, p.round() + 0.5);
        }
        let _ = cr.stroke();
        set(cr, &th.s("sub"));
        if horizontal {
            text(cr, l, fs, false, p, plot.1 + plot.3 + 8.0 * s, Align::Center, 0.0);
        } else {
            text(cr, l, fs, false, plot.0 - 4.0 * s, p, Align::Right, 0.0);
        }
    }
    let band = if horizontal { plot.3 / n as f64 } else { plot.2 / n as f64 };
    // category labels (as many as fit)
    let step = if horizontal {
        ((12.0 * s) / band).ceil().max(1.0) as usize
    } else {
        ((cat_w + 8.0 * s) / band).ceil().max(1.0) as usize
    };
    set(cr, &th.s("sub"));
    for (i, l) in labels.iter().enumerate() {
        let c = i as f64 * band + band / 2.0;
        if i % step == 0 {
            if horizontal {
                text(cr, l, fs, false, plot.0 - 4.0 * s, plot.1 + c, Align::Right, left - 8.0 * s);
            } else {
                text(cr, l, fs, false, plot.0 + c, plot.1 + plot.3 + 9.0 * s, Align::Center, band * step as f64);
            }
        }
        let rect = if horizontal { (plot.0, plot.1 + i as f64 * band, plot.2, band) } else { (plot.0 + i as f64 * band, plot.1, band, plot.3) };
        hits.push(Hit { id, rect, target: Some(Target::Category(i)) });
    }
    let zero = vpos(0.0f64.clamp(lo, hi));
    let ns = series.len() as f64;
    for (si, ser) in series.iter().enumerate() {
        let col = &colors[si % colors.len()];
        let vals: Vec<Option<f64>> = ser.a("values").iter().map(|v| v.as_f64()).collect();
        let texts: Vec<String> = ser.a("text").iter().map(|v| v.as_str().unwrap_or("").to_string()).collect();
        if line {
            let pts: Vec<(f64, f64)> = vals.iter().enumerate().filter_map(|(i, v)| v.map(|v| (plot.0 + i as f64 * band + band / 2.0, vpos(v)))).collect();
            if pts.is_empty() {
                continue;
            }
            if kind == "AreaChart" {
                set_a(cr, col, 0.25);
                cr.move_to(pts[0].0, zero);
                for p in &pts {
                    cr.line_to(p.0, p.1);
                }
                cr.line_to(pts[pts.len() - 1].0, zero);
                cr.close_path();
                let _ = cr.fill();
            }
            set(cr, col);
            cr.set_line_width(2.0 * s);
            cr.move_to(pts[0].0, pts[0].1);
            for p in &pts[1..] {
                cr.line_to(p.0, p.1);
            }
            let _ = cr.stroke();
            if let Some(sel) = selected {
                if let Some(Some(v)) = vals.get(sel) {
                    cr.arc(plot.0 + sel as f64 * band + band / 2.0, vpos(*v), 4.0 * s, 0.0, 2.0 * PI);
                    let _ = cr.fill();
                }
            }
            if show_labels {
                set(cr, &th.s("sub"));
                for (i, v) in vals.iter().enumerate() {
                    if let Some(v) = v {
                        text(cr, &texts[i], fs, false, plot.0 + i as f64 * band + band / 2.0, vpos(*v) - 8.0 * s, Align::Center, 0.0);
                    }
                }
            }
        } else {
            let inner = band * 0.7;
            let bw = inner / ns;
            for (i, v) in vals.iter().enumerate() {
                let Some(v) = v else { continue };
                let off = i as f64 * band + (band - inner) / 2.0 + si as f64 * bw;
                let p = vpos(*v);
                set_a(cr, col, if selected.is_some() && selected != Some(i) { 0.35 } else { 1.0 });
                if horizontal {
                    let (a, b) = (zero.min(p), zero.max(p));
                    cr.rectangle(a, plot.1 + off, (b - a).max(1.0), bw * 0.95);
                } else {
                    let (a, b) = (zero.min(p), zero.max(p));
                    cr.rectangle(plot.0 + off, a, bw * 0.95, (b - a).max(1.0));
                }
                let _ = cr.fill();
                if show_labels {
                    set(cr, &th.s("sub"));
                    if horizontal {
                        text(cr, &texts[i], fs, false, p + 4.0 * s, plot.1 + off + bw / 2.0, Align::Left, 0.0);
                    } else {
                        text(cr, &texts[i], fs, false, plot.0 + off + bw / 2.0, p - 7.0 * s, Align::Center, 0.0);
                    }
                }
            }
        }
    }
}
