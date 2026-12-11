//! Data view (rows of a table), model view (diagram, relationships, measures) and the measure editor.

use crate::core::{call, rgb, J};
use crate::win;
use adw::prelude::*;
use gtk::pango;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};

const PAGE: usize = 200;

fn clear(b: &gtk::Box) {
    while let Some(c) = b.first_child() {
        b.remove(&c);
    }
}

// ---------------------------------------------------------------- data

pub struct DataView {
    pub root: gtk::Box,
    grid_box: gtk::Box,
    status: gtk::Label,
    prev: gtk::Button,
    next: gtk::Button,
    table: RefCell<String>,
    offset: Cell<usize>,
}

impl DataView {
    pub fn new() -> DataView {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let grid_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.append(&gtk::ScrolledWindow::builder().child(&grid_box).vexpand(true).build());
        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        bar.set_margin_top(6);
        bar.set_margin_bottom(6);
        bar.set_margin_start(12);
        bar.set_margin_end(12);
        let status = gtk::Label::builder().hexpand(true).xalign(0.0).build();
        status.add_css_class("dim-label");
        let prev = gtk::Button::builder().icon_name("go-previous-symbolic").tooltip_text("Previous rows").build();
        let next = gtk::Button::builder().icon_name("go-next-symbolic").tooltip_text("Next rows").build();
        prev.connect_clicked(|_| {
            let d = &win().data;
            d.offset.set(d.offset.get().saturating_sub(PAGE));
            d.load();
        });
        next.connect_clicked(|_| {
            let d = &win().data;
            d.offset.set(d.offset.get() + PAGE);
            d.load();
        });
        let remove = gtk::Button::builder().label("Remove table").build();
        remove.add_css_class("destructive-action");
        remove.connect_clicked(|_| {
            let w = win();
            let t = w.data.table.borrow().clone();
            let d = adw::AlertDialog::new(Some(&format!("Remove table “{t}”?")), Some("Visuals that use it show a message until you pick other fields. You can undo this."));
            d.add_responses(&[("cancel", "Cancel"), ("remove", "Remove")]);
            d.set_response_appearance("remove", adw::ResponseAppearance::Destructive);
            d.set_close_response("cancel");
            d.connect_response(Some("remove"), move |_, _| {
                win().run("table_remove", json!({ "table": t }));
            });
            d.present(Some(&w.window));
        });
        bar.append(&status);
        bar.append(&remove);
        bar.append(&prev);
        bar.append(&next);
        root.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        root.append(&bar);
        DataView { root, grid_box, status, prev, next, table: RefCell::default(), offset: Cell::new(0) }
    }

    pub fn show(&self, table: &str) {
        if *self.table.borrow() != table {
            *self.table.borrow_mut() = table.to_string();
            self.offset.set(0);
        }
        self.load();
    }

    fn load(&self) {
        clear(&self.grid_box);
        let t = self.table.borrow().clone();
        let Ok(d) = call("table_rows", json!({ "table": t, "offset": self.offset.get(), "limit": PAGE })) else { return };
        let total = d.n("total") as usize;
        let off = d.n("offset") as usize;
        let cols = d.a("columns");
        let rows = d.a("rows");
        let grid = gtk::Grid::builder().column_spacing(0).row_spacing(0).margin_start(12).margin_end(12).margin_top(6).build();
        grid.add_css_class("data-grid");
        for (i, c) in cols.iter().enumerate() {
            let l = gtk::Label::builder().label(format!("{}  {}", if c.b("numeric") { "#" } else { "Aa" }, c.s("name"))).xalign(if c.b("numeric") { 1.0 } else { 0.0 }).margin_start(10).margin_end(10).margin_top(6).margin_bottom(6).build();
            l.add_css_class("heading");
            grid.attach(&l, i as i32, 0, 1, 1);
        }
        for (r, row) in rows.iter().enumerate() {
            for (i, c) in cols.iter().enumerate() {
                let l = gtk::Label::builder().label(row[i].as_str().unwrap_or("")).xalign(if c.b("numeric") { 1.0 } else { 0.0 }).margin_start(10).margin_end(10).margin_top(3).margin_bottom(3).ellipsize(pango::EllipsizeMode::End).max_width_chars(40).selectable(true).build();
                if c.b("numeric") {
                    l.add_css_class("numeric");
                }
                grid.attach(&l, i as i32, r as i32 + 1, 1, 1);
            }
        }
        self.grid_box.append(&grid);
        let end = (off + rows.len()).min(total);
        self.status.set_label(&format!("{t}: rows {}–{end} of {total}, {} columns", if total == 0 { 0 } else { off + 1 }, cols.len()));
        self.prev.set_sensitive(off > 0);
        self.next.set_sensitive(end < total);
    }
}

// ---------------------------------------------------------------- model

pub struct ModelView {
    pub root: gtk::Paned,
    diagram: gtk::DrawingArea,
    side: gtk::Box,
    /// (table, dx, dy) while dragging a box
    drag: RefCell<Option<(String, f64, f64)>>,
    scale: Cell<f64>,
}

const BOX_W: f64 = 180.0;
const ROW_H: f64 = 18.0;
const HEAD_H: f64 = 26.0;

impl ModelView {
    pub fn new() -> ModelView {
        let diagram = gtk::DrawingArea::builder().hexpand(true).vexpand(true).build();
        diagram.update_property(&[gtk::accessible::Property::Label("Model diagram: drag tables to arrange them")]);
        let side = gtk::Box::new(gtk::Orientation::Vertical, 18);
        side.set_margin_top(12);
        side.set_margin_bottom(18);
        side.set_margin_start(12);
        side.set_margin_end(12);
        let root = gtk::Paned::new(gtk::Orientation::Horizontal);
        root.set_start_child(Some(&diagram));
        root.set_end_child(Some(&gtk::ScrolledWindow::builder().child(&side).hscrollbar_policy(gtk::PolicyType::Never).width_request(380).build()));
        root.set_resize_end_child(false);
        root.set_shrink_end_child(false);
        ModelView { root, diagram, side, drag: RefCell::default(), scale: Cell::new(1.0) }
    }

    pub fn connect(&self) {
        self.diagram.set_draw_func(|_, cr, w, h| win().model.draw(cr, w as f64, h as f64));
        let g = gtk::GestureDrag::new();
        g.connect_drag_begin(|_, x, y| {
            let m = &win().model;
            let k = m.scale.get();
            let (px, py) = ((x - 20.0) / k, (y - 20.0) / k);
            let hit = win().state.borrow().info.a("tables").iter().rev().find(|t| {
                let (tx, ty) = (t["pos"][0].as_f64().unwrap_or(0.0), t["pos"][1].as_f64().unwrap_or(0.0));
                px >= tx && px <= tx + BOX_W && py >= ty && py <= ty + box_h(t)
            }).map(|t| t.s("name"));
            *m.drag.borrow_mut() = hit.map(|n| (n, 0.0, 0.0));
        });
        g.connect_drag_update(|_, dx, dy| {
            let m = &win().model;
            let k = m.scale.get();
            if let Some(d) = m.drag.borrow_mut().as_mut() {
                d.1 = dx / k;
                d.2 = dy / k;
            }
            m.diagram.queue_draw();
        });
        g.connect_drag_end(|_, _, _| {
            let w = win();
            let d = w.model.drag.take();
            if let Some((name, dx, dy)) = d {
                if dx.abs() + dy.abs() > 1.0 {
                    let t = w.state.borrow().info.a("tables").into_iter().find(|t| t.s("name") == name);
                    if let Some(t) = t {
                        w.run("table_move", json!({ "table": name, "x": t["pos"][0].as_f64().unwrap_or(0.0) + dx, "y": t["pos"][1].as_f64().unwrap_or(0.0) + dy }));
                    }
                }
            }
        });
        self.diagram.add_controller(g);
    }

    fn positions(&self) -> Vec<(Value, f64, f64)> {
        let drag = self.drag.borrow().clone();
        win().state.borrow().info.a("tables").into_iter().map(|t| {
            let (mut x, mut y) = (t["pos"][0].as_f64().unwrap_or(0.0), t["pos"][1].as_f64().unwrap_or(0.0));
            if let Some((n, dx, dy)) = &drag {
                if *n == t.s("name") {
                    x += dx;
                    y += dy;
                }
            }
            (t, x, y)
        }).collect()
    }

    fn draw(&self, cr: &gtk::cairo::Context, w: f64, h: f64) {
        let dark = adw::StyleManager::default().is_dark();
        let (bg, card, border, text, sub, accent) = if dark {
            ("#1E1E22", "#2A2A30", "#3A3A42", "#EDEDF0", "#A0A0AA", "#2DD4BF")
        } else {
            ("#EEF0F3", "#FFFFFF", "#D5D8DD", "#1F2328", "#6B7280", "#0F766E")
        };
        let set = |c: &str| {
            let (r, g, b) = rgb(c);
            cr.set_source_rgb(r, g, b);
        };
        set(bg);
        cr.paint().ok();
        let pos = self.positions();
        let (mut mw, mut mh) = (1.0f64, 1.0f64);
        for (t, x, y) in &pos {
            mw = mw.max(x + BOX_W);
            mh = mh.max(y + box_h(t));
        }
        let k = ((w - 40.0) / mw).min((h - 40.0) / mh).min(1.0).max(0.3);
        self.scale.set(k);
        cr.translate(20.0, 20.0);
        cr.scale(k, k);
        let find = |name: &str| pos.iter().find(|(t, _, _)| t.s("name") == name).cloned();
        let col_y = |t: &Value, y: f64, c: &str| -> f64 {
            let i = t.a("columns").iter().position(|x| x.s("name") == c).unwrap_or(0);
            y + HEAD_H + 4.0 + i as f64 * ROW_H + ROW_H / 2.0
        };
        set(accent);
        cr.set_line_width(1.6);
        for r in win().state.borrow().info.a("relationships") {
            if let (Some((ft, fx, fy)), Some((tt, tx, ty))) = (find(&r.s("from_table")), find(&r.s("to_table"))) {
                let (ax, ay) = if tx > fx { (fx + BOX_W, col_y(&ft, fy, &r.s("from_col"))) } else { (fx, col_y(&ft, fy, &r.s("from_col"))) };
                let (bx, by) = if tx > fx { (tx, col_y(&tt, ty, &r.s("to_col"))) } else { (tx + BOX_W, col_y(&tt, ty, &r.s("to_col"))) };
                let mid = (ax + bx) / 2.0;
                cr.move_to(ax, ay);
                cr.curve_to(mid, ay, mid, by, bx, by);
                cr.stroke().ok();
            }
        }
        for (t, x, y) in &pos {
            let hgt = box_h(t);
            set(card);
            cr.rectangle(*x, *y, BOX_W, hgt);
            cr.fill_preserve().ok();
            set(border);
            cr.set_line_width(1.0);
            cr.stroke().ok();
            let (r, g, b) = rgb(accent);
            cr.set_source_rgba(r, g, b, 0.15);
            cr.rectangle(*x, *y, BOX_W, HEAD_H);
            cr.fill().ok();
            set(text);
            label(cr, &t.s("name"), 13.0, true, x + 10.0, y + HEAD_H / 2.0, BOX_W - 20.0);
            for (i, c) in t.a("columns").iter().enumerate() {
                let cy = y + HEAD_H + 4.0 + i as f64 * ROW_H + ROW_H / 2.0;
                set(sub);
                label(cr, if c.b("numeric") { "#" } else { "Aa" }, 10.0, false, x + 10.0, cy, 20.0);
                set(text);
                label(cr, &c.s("name"), 11.5, false, x + 32.0, cy, BOX_W - 40.0);
            }
        }
    }

    pub fn refresh(&self) {
        self.diagram.queue_draw();
        clear(&self.side);
        let w = win();
        let info = w.state.borrow().info.clone();
        // relationships
        let g = adw::PreferencesGroup::builder().title("Relationships").build();
        let rels = info.a("relationships");
        if rels.is_empty() {
            g.add(&adw::ActionRow::builder().title("No relationships yet").build());
        }
        for (i, r) in rels.iter().enumerate() {
            let row = adw::ActionRow::builder().title(format!("{}[{}]", r.s("from_table"), r.s("from_col"))).subtitle(format!("→ {}[{}]", r.s("to_table"), r.s("to_col"))).build();
            let del = gtk::Button::builder().icon_name("user-trash-symbolic").tooltip_text("Remove relationship").valign(gtk::Align::Center).build();
            del.add_css_class("flat");
            del.connect_clicked(move |_| {
                win().run("relationship_remove", json!({ "index": i }));
            });
            row.add_suffix(&del);
            g.add(&row);
        }
        self.side.append(&g);
        // new relationship
        let cols: Vec<String> = info.a("tables").iter().flat_map(|t| t.a("columns").into_iter().map(move |c| format!("{}[{}]", t.s("name"), c.s("name")))).collect();
        let refs: Vec<&str> = cols.iter().map(|s| s.as_str()).collect();
        let g = adw::PreferencesGroup::builder().title("New relationship").build();
        let many = adw::ComboRow::builder().title("Many side").model(&gtk::StringList::new(&refs)).enable_search(true).build();
        let one = adw::ComboRow::builder().title("One side").model(&gtk::StringList::new(&refs)).enable_search(true).build();
        if cols.len() > 1 {
            one.set_selected(1);
        }
        let add = gtk::Button::builder().label("Add relationship").halign(gtk::Align::Start).margin_top(6).build();
        let (m2, o2, cols2) = (many.clone(), one.clone(), cols.clone());
        add.connect_clicked(move |_| {
            let split = |s: &str| -> (String, String) {
                let (t, c) = s.split_once('[').unwrap_or((s, ""));
                (t.to_string(), c.trim_end_matches(']').to_string())
            };
            let (Some(a), Some(b)) = (cols2.get(m2.selected() as usize), cols2.get(o2.selected() as usize)) else { return };
            let ((ft, fc), (tt, tc)) = (split(a), split(b));
            win().run("relationship_add", json!({ "from_table": ft, "from_col": fc, "to_table": tt, "to_col": tc }));
        });
        g.add(&many);
        g.add(&one);
        g.add(&add);
        let hint = gtk::Label::builder().label("Each row of the many side (e.g. Sales) points to one row of the one side (e.g. Products). Columns with the same name are linked automatically when you get data.").wrap(true).max_width_chars(40).xalign(0.0).margin_top(6).build();
        hint.add_css_class("dim-label");
        hint.add_css_class("caption");
        g.add(&hint);
        self.side.append(&g);
        // measures
        let g = adw::PreferencesGroup::builder().title("Measures").build();
        for (i, m) in info.a("measures").iter().enumerate() {
            let row = adw::ActionRow::builder().title(m.s("name")).subtitle(m.s("formula")).activatable(true).build();
            row.connect_activated(move |_| measure_dialog(Some(i)));
            let del = gtk::Button::builder().icon_name("user-trash-symbolic").tooltip_text("Delete measure").valign(gtk::Align::Center).build();
            del.add_css_class("flat");
            del.connect_clicked(move |_| {
                win().run("measure_remove", json!({ "index": i }));
            });
            row.add_suffix(&del);
            row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
            g.add(&row);
        }
        let new = gtk::Button::builder().label("New measure …").halign(gtk::Align::Start).margin_top(6).build();
        new.connect_clicked(|_| measure_dialog(None));
        g.add(&new);
        self.side.append(&g);
    }
}

fn box_h(t: &Value) -> f64 {
    HEAD_H + 8.0 + t.a("columns").len() as f64 * ROW_H
}

fn label(cr: &gtk::cairo::Context, t: &str, size: f64, bold: bool, x: f64, y: f64, max_w: f64) {
    let layout = pangocairo::functions::create_layout(cr);
    let mut fd = pango::FontDescription::from_string(if bold { "Sans Bold" } else { "Sans" });
    fd.set_absolute_size(size * pango::SCALE as f64);
    layout.set_font_description(Some(&fd));
    layout.set_width((max_w * pango::SCALE as f64) as i32);
    layout.set_ellipsize(pango::EllipsizeMode::End);
    layout.set_text(t);
    let h = layout.pixel_extents().1.height() as f64;
    cr.move_to(x, y - h / 2.0);
    pangocairo::functions::show_layout(cr, &layout);
}

// ---------------------------------------------------------------- measure editor

const FUNCTIONS: &[(&str, &str)] = &[
    ("SUM(Table[Column])", "Adds up a column"),
    ("AVERAGE(Table[Column])", "Mean of a column"),
    ("MIN / MAX(Table[Column])", "Smallest / largest value"),
    ("COUNT(Table[Column])", "Number of values"),
    ("DISTINCTCOUNT(Table[Column])", "Number of different values"),
    ("COUNTROWS(Table)", "Number of rows"),
    ("DIVIDE(a, b)", "a / b, empty when b is 0"),
    ("[Measure]", "Use another measure"),
    ("+ − × ÷ ( )", "Arithmetic"),
];

/// Edit a measure (index) or create one (None).
pub fn measure_dialog(index: Option<usize>) {
    let w = win();
    let st = w.state.borrow();
    let m = index.and_then(|i| st.info.a("measures").get(i).cloned()).unwrap_or(json!({ "name": "", "formula": "", "fmt": "Number" }));
    let formats = st.types.a("formats");
    drop(st);
    let flabels: Vec<String> = formats.iter().map(|f| f.s("label")).collect();
    let fvalues: Vec<String> = formats.iter().map(|f| f.s("value")).collect();
    let frefs: Vec<&str> = flabels.iter().map(|s| s.as_str()).collect();

    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_top(12);
    content.set_margin_bottom(18);
    content.set_margin_start(18);
    content.set_margin_end(18);
    let g = adw::PreferencesGroup::new();
    let name = adw::EntryRow::builder().title("Name").text(m.s("name")).build();
    let fmt = adw::ComboRow::builder().title("Format").model(&gtk::StringList::new(&frefs)).selected(fvalues.iter().position(|f| *f == m.s("fmt")).unwrap_or(0) as u32).build();
    g.add(&name);
    g.add(&fmt);
    content.append(&g);
    let fl = gtk::Label::builder().label("Formula").xalign(0.0).build();
    fl.add_css_class("heading");
    content.append(&fl);
    let formula = gtk::TextView::builder().monospace(true).wrap_mode(gtk::WrapMode::WordChar).top_margin(8).bottom_margin(8).left_margin(8).right_margin(8).build();
    formula.buffer().set_text(&m.s("formula"));
    formula.update_property(&[gtk::accessible::Property::Label("Formula")]);
    let frame = gtk::Frame::new(None);
    frame.set_child(Some(&gtk::ScrolledWindow::builder().child(&formula).min_content_height(110).build()));
    content.append(&frame);
    let result = gtk::Label::builder().xalign(0.0).wrap(true).build();
    result.add_css_class("dim-label");
    content.append(&result);
    let funcs = gtk::Expander::new(Some("Functions"));
    let fb = gtk::Grid::builder().column_spacing(16).row_spacing(4).margin_top(6).build();
    for (i, (f, d)) in FUNCTIONS.iter().enumerate() {
        let a = gtk::Label::builder().label(*f).xalign(0.0).selectable(true).build();
        a.add_css_class("monospace");
        let b = gtk::Label::builder().label(*d).xalign(0.0).build();
        b.add_css_class("dim-label");
        fb.attach(&a, 0, i as i32, 1, 1);
        fb.attach(&b, 1, i as i32, 1, 1);
    }
    funcs.set_child(Some(&fb));
    content.append(&funcs);

    let text = |tv: &gtk::TextView| {
        let b = tv.buffer();
        b.text(&b.start_iter(), &b.end_iter(), false).to_string()
    };
    let check = {
        let (formula, result, fmt, fvalues) = (formula.clone(), result.clone(), fmt.clone(), fvalues.clone());
        move || {
            let f = text(&formula);
            if f.trim().is_empty() {
                result.set_label("Type a formula, for example SUM(Sales[Revenue])");
                return;
            }
            let fv = fvalues.get(fmt.selected() as usize).cloned().unwrap_or_default();
            match call("measure_check", json!({ "formula": f, "fmt": fv })) {
                Ok(r) if r.b("ok") => result.set_label(&format!("✓ Result: {}", r.s("text"))),
                Ok(r) => result.set_label(&format!("⚠ {}", r.s("error"))),
                Err(e) => result.set_label(&format!("⚠ {e}")),
            }
        }
    };
    check();
    {
        let c = check.clone();
        formula.buffer().connect_changed(move |_| c());
        let c = check.clone();
        fmt.connect_selected_notify(move |_| c());
    }

    let view = adw::ToolbarView::new();
    let header = adw::HeaderBar::builder().show_end_title_buttons(false).show_start_title_buttons(false).build();
    let cancel = gtk::Button::with_label("Cancel");
    let save = gtk::Button::with_label("Save");
    save.add_css_class("suggested-action");
    header.pack_start(&cancel);
    header.pack_end(&save);
    let dlg = adw::Dialog::builder().title(if index.is_some() { "Edit measure" } else { "New measure" }).content_width(560).build();
    if let Some(i) = index {
        let del = gtk::Button::builder().icon_name("user-trash-symbolic").tooltip_text("Delete measure").build();
        header.pack_end(&del);
        let d = dlg.clone();
        del.connect_clicked(move |_| {
            win().run("measure_remove", json!({ "index": i }));
            d.close();
        });
    }
    view.add_top_bar(&header);
    view.set_content(Some(&gtk::ScrolledWindow::builder().child(&content).propagate_natural_height(true).build()));
    dlg.set_child(Some(&view));
    {
        let d = dlg.clone();
        cancel.connect_clicked(move |_| {
            d.close();
        });
    }
    {
        let (d, name, formula, fmt) = (dlg.clone(), name.clone(), formula.clone(), fmt.clone());
        save.connect_clicked(move |_| {
            let fv = fvalues.get(fmt.selected() as usize).cloned().unwrap_or_default();
            let mut a = json!({ "name": name.text().to_string(), "formula": text(&formula), "fmt": fv });
            if let Some(i) = index {
                a["index"] = json!(i);
            }
            if win().run("measure_save", a).is_some() {
                d.close();
            }
        });
    }
    dlg.present(Some(&w.window));
}
