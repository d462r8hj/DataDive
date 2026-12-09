//! The window furniture: ribbon, navigation, page tabs, field list, format pane, data and model views.

use crate::app::*;
use crate::charts;
use crate::engine::{self, Agg, Engine};
use crate::model::*;
use eframe::egui::{self, epaint, Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Shape, Stroke, Vec2};

#[derive(Clone, Copy, PartialEq)]
pub enum RIcon {
    New,
    Open,
    Save,
    SaveAs,
    Data,
    Sample,
    Refresh,
    Undo,
    Redo,
    Delete,
    Page,
    Duplicate,
    Measure,
    Relation,
    Theme,
    Palette,
    Import,
    Export,
    Report,
    Vis(VisualKind),
}

fn draw_ricon(p: &egui::Painter, r: Rect, icon: RIcon, col: Color32) {
    let (x, y, w, h) = (r.left(), r.top(), r.width(), r.height());
    let pt = |fx: f32, fy: f32| Pos2::new(x + fx * w, y + fy * h);
    let st = Stroke::new((w / 11.0).max(1.4), col);
    let box_ = |a: Pos2, b: Pos2| Rect::from_min_max(a, b);
    match icon {
        RIcon::Vis(k) => charts::draw_icon(p, r, k, col),
        RIcon::Report => charts::draw_icon(p, r, VisualKind::ColumnChart, col),
        RIcon::New | RIcon::Page => {
            p.rect_stroke(box_(pt(0.2, 0.05), pt(0.8, 0.95)), 2.0, st, egui::StrokeKind::Inside);
            if icon == RIcon::New {
                p.line_segment([pt(0.5, 0.35), pt(0.5, 0.75)], st);
                p.line_segment([pt(0.3, 0.55), pt(0.7, 0.55)], st);
            } else {
                for fy in [0.3, 0.5, 0.7] {
                    p.line_segment([pt(0.32, fy), pt(0.68, fy)], st);
                }
            }
        }
        RIcon::Open => {
            p.add(Shape::closed_line(vec![pt(0.05, 0.2), pt(0.38, 0.2), pt(0.48, 0.32), pt(0.95, 0.32), pt(0.95, 0.85), pt(0.05, 0.85)], st));
        }
        RIcon::Save | RIcon::SaveAs => {
            p.rect_stroke(box_(pt(0.12, 0.1), pt(0.88, 0.9)), 3.0, st, egui::StrokeKind::Inside);
            p.rect_stroke(box_(pt(0.3, 0.1), pt(0.68, 0.38)), 1.0, st, egui::StrokeKind::Inside);
            p.rect_filled(box_(pt(0.28, 0.58), pt(0.72, 0.9)), 1.0, dim(col, 120));
        }
        RIcon::Data => {
            for i in 0..3 {
                let fy = 0.12 + i as f32 * 0.3;
                p.rect_stroke(box_(pt(0.1, fy), pt(0.9, fy + 0.2)), 4.0, st, egui::StrokeKind::Inside);
            }
        }
        RIcon::Sample => {
            let c = r.center();
            let rad = w * 0.42;
            p.add(Shape::convex_polygon(
                vec![c + Vec2::new(0.0, -rad), c + Vec2::new(rad * 0.28, -rad * 0.28), c + Vec2::new(rad, 0.0), c + Vec2::new(rad * 0.28, rad * 0.28), c + Vec2::new(0.0, rad), c + Vec2::new(-rad * 0.28, rad * 0.28), c + Vec2::new(-rad, 0.0), c + Vec2::new(-rad * 0.28, -rad * 0.28)],
                col,
                Stroke::NONE,
            ));
        }
        RIcon::Refresh | RIcon::Undo | RIcon::Redo => {
            let c = r.center();
            let rad = w * 0.36;
            let (a0, a1) = match icon {
                RIcon::Refresh => (0.3f32, 5.6f32),
                RIcon::Undo => (-2.9, 1.2),
                _ => (1.94, 6.04),
            };
            let pts: Vec<Pos2> = (0..=18).map(|i| {
                let a = a0 + (a1 - a0) * i as f32 / 18.0;
                c + Vec2::new(a.cos(), a.sin()) * rad
            }).collect();
            let tip = *pts.last().unwrap();
            let prev = pts[pts.len() - 3];
            p.add(Shape::line(pts, st));
            let dir = (tip - prev).normalized();
            let nrm = Vec2::new(-dir.y, dir.x);
            p.add(Shape::convex_polygon(vec![tip + dir * w * 0.16, tip + nrm * w * 0.14, tip - nrm * w * 0.14], col, Stroke::NONE));
        }
        RIcon::Delete => {
            p.rect_stroke(box_(pt(0.25, 0.3), pt(0.75, 0.92)), 2.0, st, egui::StrokeKind::Inside);
            p.line_segment([pt(0.15, 0.25), pt(0.85, 0.25)], st);
            p.line_segment([pt(0.4, 0.12), pt(0.6, 0.12)], st);
        }
        RIcon::Duplicate => {
            p.rect_stroke(box_(pt(0.1, 0.1), pt(0.6, 0.65)), 2.0, st, egui::StrokeKind::Inside);
            p.rect_filled(box_(pt(0.4, 0.35), pt(0.9, 0.9)), 2.0, dim(col, 140));
        }
        RIcon::Measure => {
            p.text(r.center(), Align2::CENTER_CENTER, "fx", FontId::proportional(h * 0.7), col);
        }
        RIcon::Relation => {
            p.rect_stroke(box_(pt(0.05, 0.1), pt(0.4, 0.45)), 2.0, st, egui::StrokeKind::Inside);
            p.rect_stroke(box_(pt(0.6, 0.55), pt(0.95, 0.9)), 2.0, st, egui::StrokeKind::Inside);
            p.add(Shape::line(vec![pt(0.4, 0.28), pt(0.78, 0.28), pt(0.78, 0.55)], st));
        }
        RIcon::Theme => {
            let c = r.center();
            let rad = w * 0.38;
            p.circle_stroke(c, rad, st);
            let pts: Vec<Pos2> = (0..=12).map(|i| {
                let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * i as f32 / 12.0;
                c + Vec2::new(a.cos(), a.sin()) * rad
            }).collect();
            p.add(Shape::convex_polygon(pts, col, Stroke::NONE));
        }
        RIcon::Palette => {
            for (i, cc) in [(0.3, 0.35), (0.7, 0.35), (0.5, 0.7)].iter().enumerate() {
                p.circle_filled(pt(cc.0, cc.1), w * 0.2, charts::palette(0)[i]);
            }
        }
        RIcon::Import | RIcon::Export => {
            p.add(Shape::line(vec![pt(0.1, 0.65), pt(0.1, 0.9), pt(0.9, 0.9), pt(0.9, 0.65)], st));
            let (a, b) = if icon == RIcon::Import { (0.1, 0.65) } else { (0.65, 0.1) };
            p.line_segment([pt(0.5, a), pt(0.5, b)], st);
            let tip = if icon == RIcon::Import { 0.65 } else { 0.1 };
            let dy = if icon == RIcon::Import { -0.18 } else { 0.18 };
            p.add(Shape::line(vec![pt(0.32, tip + dy), pt(0.5, tip), pt(0.68, tip + dy)], st));
        }
    }
}

fn dim(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

fn rbtn(ui: &mut egui::Ui, c: &UiColors, icon: RIcon, label: &str, enabled: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(60.0, 60.0), Sense::click());
    if resp.hovered() && enabled {
        ui.painter().rect_filled(rect, 6.0, c.hover);
    }
    let col = if enabled { c.text } else { dim(c.sub, 120) };
    draw_ricon(ui.painter(), Rect::from_center_size(Pos2::new(rect.center().x, rect.top() + 21.0), Vec2::splat(24.0)), icon, col);
    ui.painter().text(Pos2::new(rect.center().x, rect.bottom() - 11.0), Align2::CENTER_CENTER, label, FontId::proportional(11.5), col);
    enabled && resp.clicked()
}

fn group(ui: &mut egui::Ui, c: &UiColors, caption: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            add(ui);
        });
        ui.label(RichText::new(caption).small().color(c.sub));
    });
    let (r, _) = ui.allocate_exact_size(Vec2::new(1.0, 66.0), Sense::hover());
    ui.painter().line_segment([r.center_top(), r.center_bottom()], Stroke::new(1.0, c.line));
}

fn simple_agg(formula: &str) -> Option<(Agg, String, String)> {
    match engine::parse(formula).ok()? {
        engine::Expr::Agg { agg, table, col: Some(c) } if agg != Agg::CountRows => Some((agg, table, c)),
        _ => None,
    }
}

fn agg_label(a: Agg) -> &'static str {
    match a {
        Agg::Sum => "Sum of",
        Agg::Avg => "Average of",
        Agg::Min => "Min of",
        Agg::Max => "Max of",
        Agg::Count => "Count of",
        Agg::DistinctCount => "Distinct count of",
        Agg::CountRows => "Rows of",
    }
}

enum Pick {
    Col(FieldRef, bool),
    Meas(Measure),
}

#[derive(Clone, Copy, PartialEq)]
enum PickKind {
    ColumnsOnly,
    Any,
}

fn field_combo(ui: &mut egui::Ui, id: &str, text: &str, p: &Project, kind: PickKind) -> Option<Pick> {
    let mut out = None;
    egui::ComboBox::from_id_salt(id).selected_text(text).width(ui.available_width() - 8.0).show_ui(ui, |ui| {
        for t in &p.tables {
            ui.label(RichText::new(&t.name).strong());
            for col in &t.columns {
                if ui.selectable_label(false, format!("   {}", col.name)).clicked() {
                    out = Some(Pick::Col(FieldRef::new(&t.name, &col.name), col.is_num()));
                }
            }
        }
        if kind == PickKind::Any && !p.measures.is_empty() {
            ui.label(RichText::new("Measures").strong());
            for m in &p.measures {
                if ui.selectable_label(false, format!("   {}", m.name)).clicked() {
                    out = Some(Pick::Meas(m.clone()));
                }
            }
        }
    });
    out
}

impl App {
    // ------------------------------------------------------------ top: title row + ribbon

    pub fn ui_top(&mut self, ui: &mut egui::Ui) {
        let c = ui_colors(self.dark_ui);
        egui::Panel::top("top").frame(egui::Frame::new().fill(c.ribbon).inner_margin(egui::Margin::symmetric(10, 6))).show(ui, |ui| {
            ui.horizontal(|ui| {
                // logo: three rising wave bars
                let (r, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                let pal = charts::palette(0);
                for (i, hh) in [0.5f32, 0.85, 0.65].iter().enumerate() {
                    let x = r.left() + 1.0 + i as f32 * 7.0;
                    ui.painter().rect_filled(Rect::from_min_max(Pos2::new(x, r.bottom() - r.height() * hh), Pos2::new(x + 5.0, r.bottom())), 2.0, pal[i]);
                }
                ui.label(RichText::new("DataDive").strong().size(16.0));
                ui.add_space(10.0);
                for (t, l) in [(RibbonTab::Home, "Home"), (RibbonTab::Insert, "Insert"), (RibbonTab::Modeling, "Modeling"), (RibbonTab::View, "View")] {
                    let sel = self.tab == t;
                    let text = RichText::new(l).color(if sel { c.accent } else { c.text }).strong();
                    let resp = ui.add(egui::Button::new(text).fill(if sel { c.hover } else { Color32::TRANSPARENT }).stroke(Stroke::NONE));
                    if resp.clicked() {
                        self.tab = t;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let name = format!("{}{}", self.p.name, if self.modified { " *" } else { "" });
                    ui.label(RichText::new(name).color(c.sub));
                });
            });
            ui.add_space(2.0);
            ui.separator();
            ui.horizontal(|ui| {
                ui.set_min_height(76.0);
                match self.tab {
                    RibbonTab::Home => self.ribbon_home(ui, &c),
                    RibbonTab::Insert => self.ribbon_insert(ui, &c),
                    RibbonTab::Modeling => self.ribbon_modeling(ui, &c),
                    RibbonTab::View => self.ribbon_view(ui, &c),
                }
            });
        });
    }

    fn ribbon_home(&mut self, ui: &mut egui::Ui, c: &UiColors) {
        group(ui, c, "File", |ui| {
            if rbtn(ui, c, RIcon::New, "New", true) {
                self.new_project();
            }
            if rbtn(ui, c, RIcon::Open, "Open", true) {
                self.open_project();
            }
            if rbtn(ui, c, RIcon::Save, "Save", true) {
                self.save(false);
            }
            if rbtn(ui, c, RIcon::SaveAs, "Save as", true) {
                self.save(true);
            }
        });
        group(ui, c, "Data", |ui| {
            if rbtn(ui, c, RIcon::Data, "Get data", true) {
                self.get_data();
            }
            if rbtn(ui, c, RIcon::Sample, "Sample", true) {
                self.load_sample();
            }
            if rbtn(ui, c, RIcon::Import, "Import layout", true) {
                self.import_layout();
            }
            if rbtn(ui, c, RIcon::Refresh, "Refresh", true) {
                self.dirty = true;
            }
        });
        group(ui, c, "Edit", |ui| {
            if rbtn(ui, c, RIcon::Undo, "Undo", !self.undo.is_empty()) {
                self.do_undo();
            }
            if rbtn(ui, c, RIcon::Redo, "Redo", !self.redo.is_empty()) {
                self.do_redo();
            }
            if rbtn(ui, c, RIcon::Duplicate, "Duplicate", self.selected.is_some()) {
                self.duplicate_selected();
            }
            if rbtn(ui, c, RIcon::Delete, "Delete", self.selected.is_some()) {
                self.delete_selected();
            }
        });
        group(ui, c, "Pages", |ui| {
            if rbtn(ui, c, RIcon::Page, "New page", true) {
                self.add_page();
            }
            if rbtn(ui, c, RIcon::Export, "Export PNG", self.view == View::Report) {
                let ctx = ui.ctx().clone();
                self.export_png_request(&ctx);
            }
        });
    }

    fn ribbon_insert(&mut self, ui: &mut egui::Ui, c: &UiColors) {
        group(ui, c, "Visuals", |ui| {
            for k in VisualKind::ALL {
                let label = match k {
                    VisualKind::ColumnChart => "Column",
                    VisualKind::BarChart => "Bar",
                    VisualKind::LineChart => "Line",
                    VisualKind::AreaChart => "Area",
                    VisualKind::Donut => "Donut",
                    VisualKind::Card => "Card",
                    VisualKind::Table => "Table",
                    VisualKind::Slicer => "Slicer",
                    VisualKind::TextBox => "Text box",
                };
                if rbtn(ui, c, RIcon::Vis(k), label, true) {
                    self.view = View::Report;
                    self.add_visual(k);
                }
            }
        });
        group(ui, c, "Page", |ui| {
            if rbtn(ui, c, RIcon::Page, "New page", true) {
                self.add_page();
            }
        });
    }

    fn ribbon_modeling(&mut self, ui: &mut egui::Ui, c: &UiColors) {
        group(ui, c, "Calculations", |ui| {
            if rbtn(ui, c, RIcon::Measure, "New measure", true) {
                self.measure_dlg = Some(MeasureDlg { editing: None, name: "New measure".into(), formula: String::new(), fmt: NumFmt::Auto });
            }
        });
        group(ui, c, "Relationships", |ui| {
            if rbtn(ui, c, RIcon::Relation, "Manage", true) {
                self.view = View::Model;
            }
        });
        group(ui, c, "Format", |ui| {
            ui.vertical(|ui| {
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.label("Currency symbol");
                    ui.add(egui::TextEdit::singleline(&mut self.p.currency).desired_width(36.0));
                });
            });
        });
    }

    fn ribbon_view(&mut self, ui: &mut egui::Ui, c: &UiColors) {
        group(ui, c, "Theme", |ui| {
            if rbtn(ui, c, RIcon::Theme, if self.dark_ui { "Light app" } else { "Dark app" }, true) {
                self.dark_ui = !self.dark_ui;
            }
            if rbtn(ui, c, RIcon::Report, if self.p.dark_page { "Light page" } else { "Dark page" }, true) {
                self.p.dark_page = !self.p.dark_page;
            }
        });
        group(ui, c, "Colors", |ui| {
            for (i, n) in charts::PALETTE_NAMES.iter().enumerate() {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(60.0, 60.0), Sense::click());
                if resp.hovered() || self.p.palette == i {
                    ui.painter().rect_filled(rect, 6.0, c.hover);
                }
                let pal = charts::palette(i);
                for k in 0..4 {
                    ui.painter().circle_filled(Pos2::new(rect.left() + 14.0 + k as f32 * 10.0, rect.top() + 20.0), 4.5, pal[k]);
                }
                ui.painter().text(Pos2::new(rect.center().x, rect.bottom() - 11.0), Align2::CENTER_CENTER, *n, FontId::proportional(11.5), c.text);
                if resp.clicked() {
                    self.p.palette = i;
                }
            }
        });
        group(ui, c, "Views", |ui| {
            for (v, ic, l) in [(View::Report, RIcon::Report, "Report"), (View::Data, RIcon::Data, "Data"), (View::Model, RIcon::Relation, "Model")] {
                if rbtn(ui, c, ic, l, true) {
                    self.view = v;
                }
            }
        });
    }

    pub fn add_page(&mut self) {
        let n = self.p.pages.len() + 1;
        self.p.pages.push(Page { name: format!("Page {n}"), visuals: vec![] });
        self.page = self.p.pages.len() - 1;
        self.selected = None;
        self.cross = None;
        self.dirty = true;
        self.view = View::Report;
    }

    // ------------------------------------------------------------ navigation + bottom bar

    pub fn ui_nav(&mut self, ui: &mut egui::Ui) {
        let c = ui_colors(self.dark_ui);
        egui::Panel::left("nav").exact_size(60.0).resizable(false).frame(egui::Frame::new().fill(c.ribbon).inner_margin(egui::Margin::symmetric(0, 8))).show(ui, |ui| {
            ui.vertical_centered(|ui| {
                for (v, ic, l) in [(View::Report, RIcon::Report, "Report"), (View::Data, RIcon::Data, "Data"), (View::Model, RIcon::Relation, "Model")] {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(54.0, 56.0), Sense::click());
                    let sel = self.view == v;
                    if sel {
                        ui.painter().rect_filled(rect, 6.0, c.hover);
                        ui.painter().rect_filled(Rect::from_min_size(rect.left_top() + Vec2::new(-3.0, 8.0), Vec2::new(3.0, 40.0)), 1.5, c.accent);
                    } else if resp.hovered() {
                        ui.painter().rect_filled(rect, 6.0, c.hover);
                    }
                    let col = if sel { c.accent } else { c.sub };
                    draw_ricon(ui.painter(), Rect::from_center_size(Pos2::new(rect.center().x, rect.top() + 20.0), Vec2::splat(24.0)), ic, col);
                    ui.painter().text(Pos2::new(rect.center().x, rect.bottom() - 10.0), Align2::CENTER_CENTER, l, FontId::proportional(11.0), col);
                    if resp.clicked() {
                        self.view = v;
                    }
                }
            });
        });
    }

    pub fn ui_bottom(&mut self, ui: &mut egui::Ui) {
        let c = ui_colors(self.dark_ui);
        egui::Panel::bottom("bottom").frame(egui::Frame::new().fill(c.ribbon).inner_margin(egui::Margin::symmetric(10, 5))).show(ui, |ui| {
            ui.horizontal(|ui| {
                let mut goto: Option<usize> = None;
                let mut del: Option<usize> = None;
                let mut dup: Option<usize> = None;
                let mut rename_done: Option<(usize, String)> = None;
                for i in 0..self.p.pages.len() {
                    if let Some((ri, buf)) = &mut self.rename {
                        if *ri == i {
                            let r = ui.add(egui::TextEdit::singleline(buf).desired_width(110.0));
                            r.request_focus();
                            if r.lost_focus() {
                                rename_done = Some((i, buf.clone()));
                            }
                            continue;
                        }
                    }
                    let name = self.p.pages[i].name.clone();
                    let resp = ui.selectable_label(i == self.page, name.clone());
                    if resp.clicked() {
                        goto = Some(i);
                    }
                    if resp.double_clicked() {
                        self.rename = Some((i, name));
                    }
                    resp.context_menu(|ui| {
                        if ui.button("Rename").clicked() {
                            self.rename = Some((i, self.p.pages[i].name.clone()));
                            ui.close();
                        }
                        if ui.button("Duplicate").clicked() {
                            dup = Some(i);
                            ui.close();
                        }
                        if ui.add_enabled(self.p.pages.len() > 1, egui::Button::new("Delete")).clicked() {
                            del = Some(i);
                            ui.close();
                        }
                    });
                }
                if ui.button("+").on_hover_text("New page").clicked() {
                    self.add_page();
                }
                if let Some((i, n)) = rename_done {
                    if !n.trim().is_empty() {
                        self.p.pages[i].name = n.trim().to_string();
                    }
                    self.rename = None;
                }
                if let Some(i) = dup {
                    let mut pg = self.p.pages[i].clone();
                    pg.name = format!("{} copy", pg.name);
                    for v in &mut pg.visuals {
                        v.id = self.p.new_id();
                    }
                    self.p.pages.insert(i + 1, pg);
                    goto = Some(i + 1);
                }
                if let Some(i) = del {
                    self.p.pages.remove(i);
                    self.page = self.page.min(self.p.pages.len() - 1);
                    self.selected = None;
                    self.dirty = true;
                }
                if let Some(i) = goto {
                    self.page = i;
                    self.selected = None;
                    self.cross = None;
                    self.dirty = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(cr) = &self.cross {
                        let t = format!("Filter: {} = {}   (click to clear)", cr.field.column, cr.value);
                        if ui.small_button(t).clicked() {
                            self.cross = None;
                            self.dirty = true;
                        }
                    }
                    ui.add(egui::Label::new(RichText::new(&self.status).small().color(c.sub)).truncate());
                });
            });
        });
    }

    // ------------------------------------------------------------ visualizations / format pane

    pub fn ui_viz_pane(&mut self, ui: &mut egui::Ui) {
        let c = ui_colors(self.dark_ui);
        egui::Panel::right("viz").default_size(256.0).size_range(220.0..=360.0).frame(egui::Frame::new().fill(c.panel).inner_margin(egui::Margin::same(10))).show(ui, |ui| {
            ui.label(RichText::new("Visualizations").strong().size(14.0));
            ui.add_space(4.0);
            let cur_kind = self.sel_visual().map(|v| v.kind);
            let mut chosen: Option<VisualKind> = None;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(4.0);
                for k in VisualKind::ALL {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(38.0, 34.0), Sense::click());
                    let sel = cur_kind == Some(k);
                    if sel {
                        ui.painter().rect_filled(rect, 5.0, c.accent.linear_multiply(0.35));
                        ui.painter().rect_stroke(rect, 5.0, Stroke::new(1.0, c.accent), egui::StrokeKind::Inside);
                    } else if resp.hovered() {
                        ui.painter().rect_filled(rect, 5.0, c.hover);
                    }
                    charts::draw_icon(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(20.0)), k, if sel { c.accent } else { c.text });
                    if resp.on_hover_text(k.label()).clicked() {
                        chosen = Some(k);
                    }
                }
            });
            if let Some(k) = chosen {
                if let Some(v) = self.sel_visual_mut() {
                    v.kind = k;
                    if matches!(k, VisualKind::TextBox) && v.text.is_empty() {
                        v.text = "Text".into();
                    }
                } else {
                    self.add_visual(k);
                }
            }
            ui.add_space(6.0);
            ui.separator();
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match self.sel_visual().cloned() {
                Some(v) => self.visual_settings(ui, v, &c),
                None => self.page_settings(ui),
            });
        });
    }

    fn page_settings(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.label(RichText::new("Page").strong());
        let pg = self.page;
        ui.horizontal(|ui| {
            ui.label("Name");
            ui.text_edit_singleline(&mut self.p.pages[pg].name);
        });
        ui.checkbox(&mut self.p.dark_page, "Dark page");
        ui.horizontal(|ui| {
            ui.label("Colors");
            egui::ComboBox::from_id_salt("pal").selected_text(charts::PALETTE_NAMES[self.p.palette % 4]).show_ui(ui, |ui| {
                for (i, n) in charts::PALETTE_NAMES.iter().enumerate() {
                    ui.selectable_value(&mut self.p.palette, i, *n);
                }
            });
        });
        ui.add_space(8.0);
        ui.label(RichText::new("Select a visual on the page to change its fields and format, or pick a visual type above to add one.").small());
    }

    fn visual_settings(&mut self, ui: &mut egui::Ui, mut v: Visual, c: &UiColors) {
        let orig = v.clone();
        let p = self.p.clone_lite();
        ui.add_space(6.0);
        ui.label(RichText::new(v.kind.label()).strong());
        ui.add_space(2.0);
        match v.kind {
            VisualKind::TextBox => {
                ui.label("Text");
                ui.add(egui::TextEdit::multiline(&mut v.text).desired_rows(4).desired_width(f32::INFINITY));
            }
            VisualKind::Slicer => {
                ui.label("Field");
                let t = v.category.as_ref().map(|f| f.label()).unwrap_or_else(|| "Choose field".into());
                if let Some(Pick::Col(f, _)) = field_combo(ui, "slc", &t, &p, PickKind::ColumnsOnly) {
                    v.category = Some(f);
                    v.slicer_sel.clear();
                }
                if !v.slicer_sel.is_empty() && ui.small_button("Clear selection").clicked() {
                    v.slicer_sel.clear();
                }
            }
            VisualKind::Card => {
                ui.label("Value");
                self.value_wells(ui, &mut v, &p, true);
            }
            VisualKind::Table => {
                ui.label("Columns");
                let mut rm = None;
                for (i, f) in v.columns.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.add(egui::Label::new(f.label()).truncate());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("x").clicked() {
                                rm = Some(i);
                            }
                        });
                    });
                }
                if let Some(i) = rm {
                    v.columns.remove(i);
                }
                if let Some(Pick::Col(f, _)) = field_combo(ui, "tcol", "+ Add column", &p, PickKind::ColumnsOnly) {
                    if !v.columns.contains(&f) {
                        v.columns.push(f);
                    }
                }
                ui.add_space(6.0);
                ui.label("Values");
                self.value_wells(ui, &mut v, &p, false);
            }
            _ => {
                ui.label("Category");
                let t = v.category.as_ref().map(|f| f.label()).unwrap_or_else(|| "Choose field".into());
                if let Some(Pick::Col(f, _)) = field_combo(ui, "cat", &t, &p, PickKind::ColumnsOnly) {
                    v.category = Some(f);
                }
                ui.add_space(6.0);
                ui.label("Values");
                self.value_wells(ui, &mut v, &p, false);
            }
        }
        if !v.note.is_empty() {
            ui.add_space(6.0);
            ui.label(RichText::new(format!("Imported layout: {}", v.note)).small().color(c.sub));
        }
        ui.add_space(8.0);
        egui::CollapsingHeader::new(RichText::new("Format").strong()).default_open(true).show(ui, |ui| {
            if v.kind != VisualKind::TextBox {
                ui.checkbox(&mut v.show_title, "Title");
                if v.show_title {
                    let hint = auto_title(&Visual { title: String::new(), ..v.clone() });
                    ui.add(egui::TextEdit::singleline(&mut v.title).hint_text(hint).desired_width(f32::INFINITY));
                }
            }
            if matches!(v.kind, VisualKind::ColumnChart | VisualKind::BarChart | VisualKind::LineChart | VisualKind::AreaChart) {
                ui.checkbox(&mut v.labels, "Data labels");
            }
            if matches!(v.kind, VisualKind::ColumnChart | VisualKind::BarChart | VisualKind::LineChart | VisualKind::AreaChart | VisualKind::Donut | VisualKind::Table) {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut v.sort_by_value, "Sort by first value");
                    if v.sort_by_value {
                        ui.selectable_value(&mut v.sort_desc, true, "High-Low");
                        ui.selectable_value(&mut v.sort_desc, false, "Low-High");
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Show top");
                    ui.add(egui::DragValue::new(&mut v.top_n).range(0..=500).speed(0.2));
                    ui.label(RichText::new(if v.top_n == 0 { "(all)" } else { "" }).small());
                });
            }
            if !v.values.is_empty() {
                ui.label("Number format");
                for vf in &mut v.values {
                    ui.horizontal(|ui| {
                        ui.add(egui::Label::new(RichText::new(&vf.label).small()).truncate());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            egui::ComboBox::from_id_salt(("fmt", &vf.label)).selected_text(vf.fmt.label()).width(110.0).show_ui(ui, |ui| {
                                for f in NumFmt::ALL {
                                    ui.selectable_value(&mut vf.fmt, f, f.label());
                                }
                            });
                        });
                    });
                }
            }
            if !matches!(v.kind, VisualKind::TextBox | VisualKind::Table) {
                ui.horizontal(|ui| {
                    ui.label("Color");
                    let pal = charts::palette(self.p.palette);
                    for i in 0..8 {
                        let (r, resp) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
                        ui.painter().rect_filled(r, 3.0, pal[i]);
                        if v.color_offset % 8 == i {
                            ui.painter().rect_stroke(r.expand(1.5), 3.0, Stroke::new(1.5, c.text), egui::StrokeKind::Outside);
                        }
                        if resp.clicked() {
                            v.color_offset = i;
                        }
                    }
                });
            }
        });
        egui::CollapsingHeader::new(RichText::new("Position").strong()).default_open(false).show(ui, |ui| {
            egui::Grid::new("pos").num_columns(4).show(ui, |ui| {
                ui.label("X");
                ui.add(egui::DragValue::new(&mut v.x).speed(1.0));
                ui.label("Y");
                ui.add(egui::DragValue::new(&mut v.y).speed(1.0));
                ui.end_row();
                ui.label("W");
                ui.add(egui::DragValue::new(&mut v.w).speed(1.0).range(40.0..=PAGE_W));
                ui.label("H");
                ui.add(egui::DragValue::new(&mut v.h).speed(1.0).range(24.0..=PAGE_H));
                ui.end_row();
            });
        });
        if v != orig {
            if let Some(slot) = self.sel_visual_mut() {
                *slot = v;
            }
        }
    }

    fn value_wells(&mut self, ui: &mut egui::Ui, v: &mut Visual, p: &Project, single: bool) {
        let mut rm = None;
        for (i, vf) in v.values.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                if let Some((agg, table, col)) = simple_agg(&vf.formula) {
                    let mut na = agg;
                    egui::ComboBox::from_id_salt(("agg", i, &vf.formula)).selected_text(agg_label(agg).trim_end_matches(" of")).width(78.0).show_ui(ui, |ui| {
                        let numeric = p.table(&table).and_then(|t| t.col(&col)).map(|c| c.is_num()).unwrap_or(false);
                        let opts: &[Agg] = if numeric { &[Agg::Sum, Agg::Avg, Agg::Min, Agg::Max, Agg::Count, Agg::DistinctCount] } else { &[Agg::Count, Agg::DistinctCount] };
                        for a in opts {
                            ui.selectable_value(&mut na, *a, agg_label(*a).trim_end_matches(" of"));
                        }
                    });
                    if na != agg {
                        vf.formula = format!("{}({}[{}])", na.name(), quote(&table), col);
                        vf.label = format!("{} {}", agg_label(na), col);
                    }
                    ui.add(egui::Label::new(RichText::new(&col).small()).truncate());
                } else {
                    ui.add(egui::Label::new(&vf.label).truncate());
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("x").clicked() {
                        rm = Some(i);
                    }
                });
            });
        }
        if let Some(i) = rm {
            v.values.remove(i);
        }
        if !single || v.values.is_empty() {
            let text = if single { "Choose value" } else { "+ Add value" };
            match field_combo(ui, "addval", text, p, PickKind::Any) {
                Some(Pick::Col(f, num)) => {
                    let vf = value_from_column(&f, num);
                    if single {
                        v.values = vec![vf];
                    } else if !v.values.iter().any(|x| x.formula == vf.formula) {
                        v.values.push(vf);
                    }
                }
                Some(Pick::Meas(m)) => {
                    let vf = value_from_measure(&m);
                    if single {
                        v.values = vec![vf];
                    } else if !v.values.iter().any(|x| x.formula == vf.formula) {
                        v.values.push(vf);
                    }
                }
                None => {}
            }
        }
    }

    // ------------------------------------------------------------ field list

    pub fn ui_fields_pane(&mut self, ui: &mut egui::Ui) {
        let c = ui_colors(self.dark_ui);
        egui::Panel::right("fields").default_size(214.0).size_range(170.0..=320.0).frame(egui::Frame::new().fill(c.panel).inner_margin(egui::Margin::same(10)).stroke(Stroke::new(1.0, c.line))).show(ui, |ui| {
            ui.label(RichText::new("Fields").strong().size(14.0));
            ui.add(egui::TextEdit::singleline(&mut self.field_search).hint_text("Search").desired_width(f32::INFINITY));
            ui.add_space(4.0);
            let q = self.field_search.to_lowercase();
            let sel = self.sel_visual().cloned();
            let mut toggle_col: Option<FieldRef> = None;
            let mut toggle_meas: Option<Measure> = None;
            let mut edit_meas: Option<usize> = None;
            let mut del_meas: Option<usize> = None;
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                for t in &self.p.tables {
                    let cols: Vec<&Column> = t.columns.iter().filter(|c| q.is_empty() || c.name.to_lowercase().contains(&q) || t.name.to_lowercase().contains(&q)).collect();
                    if cols.is_empty() {
                        continue;
                    }
                    egui::CollapsingHeader::new(RichText::new(format!("{}  ({})", t.name, t.nrows())).strong()).id_salt(("tbl", &t.name)).default_open(true).show(ui, |ui| {
                        for col in cols {
                            let f = FieldRef::new(&t.name, &col.name);
                            let mut used = sel.as_ref().map(|v| self.is_field_used(v, &f)).unwrap_or(false);
                            let label = if col.is_num() { format!("# {}", col.name) } else { col.name.clone() };
                            if ui.checkbox(&mut used, label).changed() {
                                toggle_col = Some(f);
                            }
                        }
                    });
                }
                let ms: Vec<(usize, &Measure)> = self.p.measures.iter().enumerate().filter(|(_, m)| q.is_empty() || m.name.to_lowercase().contains(&q)).collect();
                egui::CollapsingHeader::new(RichText::new("Measures").strong()).default_open(true).show(ui, |ui| {
                    for (i, m) in ms {
                        let mut used = sel.as_ref().map(|v| v.values.iter().any(|x| x.formula == format!("[{}]", m.name))).unwrap_or(false);
                        let r = ui.checkbox(&mut used, format!("fx {}", m.name));
                        if r.changed() {
                            toggle_meas = Some(m.clone());
                        }
                        r.clone().on_hover_text(&m.formula);
                        r.context_menu(|ui| {
                            if ui.button("Edit").clicked() {
                                edit_meas = Some(i);
                                ui.close();
                            }
                            if ui.button("Delete").clicked() {
                                del_meas = Some(i);
                                ui.close();
                            }
                        });
                    }
                    if ui.small_button("+ New measure").clicked() {
                        self.measure_dlg = Some(MeasureDlg { editing: None, name: "New measure".into(), formula: String::new(), fmt: NumFmt::Auto });
                    }
                });
            });
            if let Some(f) = toggle_col {
                self.toggle_column(f);
            }
            if let Some(m) = toggle_meas {
                self.toggle_measure(&m);
            }
            if let Some(i) = edit_meas {
                let m = self.p.measures[i].clone();
                self.measure_dlg = Some(MeasureDlg { editing: Some(i), name: m.name, formula: m.formula, fmt: m.fmt });
            }
            if let Some(i) = del_meas {
                self.p.measures.remove(i);
            }
        });
    }

    pub fn ui_measure_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut dlg) = self.measure_dlg.take() else { return };
        let mut keep = true;
        let mut save = false;
        let c = ui_colors(self.dark_ui);
        egui::Window::new(if dlg.editing.is_some() { "Edit measure" } else { "New measure" }).collapsible(false).resizable(true).default_width(440.0).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Name");
                ui.add(egui::TextEdit::singleline(&mut dlg.name).desired_width(f32::INFINITY));
            });
            ui.label("Formula");
            ui.add(egui::TextEdit::multiline(&mut dlg.formula).desired_rows(4).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace).hint_text("SUM(Sales[Revenue]) - SUM(Sales[Cost])"));
            ui.horizontal(|ui| {
                ui.label("Format");
                egui::ComboBox::from_id_salt("mfmt").selected_text(dlg.fmt.label()).show_ui(ui, |ui| {
                    for f in NumFmt::ALL {
                        ui.selectable_value(&mut dlg.fmt, f, f.label());
                    }
                });
            });
            // Preview with the measure applied to a copy of the project (so [Name] works for edits too).
            let mut valid = false;
            if !dlg.formula.trim().is_empty() {
                let mut tmp = self.p.clone_lite();
                tmp.measures.retain(|m| Some(m.name.as_str()) != dlg.editing.and_then(|i| self.p.measures.get(i)).map(|m| m.name.as_str()));
                match Engine::new(&tmp).eval_total(&dlg.formula) {
                    Ok(v) => {
                        valid = true;
                        let t = v.map(|x| charts::fmt_num(x, dlg.fmt, &self.p.currency)).unwrap_or_else(|| "(blank)".into());
                        ui.label(RichText::new(format!("Result for all data: {t}")).color(c.accent));
                    }
                    Err(e) => {
                        ui.label(RichText::new(e).color(Color32::from_rgb(0xE5, 0x58, 0x6E)));
                    }
                }
            }
            ui.label(RichText::new("Functions: SUM, AVG, MIN, MAX, COUNT, DISTINCTCOUNT (Table[Column]), COUNTROWS(Table), DIVIDE(a, b). Use [Other measure], + - * / and brackets.").small().color(c.sub));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let name_ok = !dlg.name.trim().is_empty()
                    && !self.p.measures.iter().enumerate().any(|(i, m)| m.name == dlg.name.trim() && Some(i) != dlg.editing);
                if ui.add_enabled(valid && name_ok, egui::Button::new("Save")).clicked() {
                    save = true;
                }
                if ui.button("Cancel").clicked() {
                    keep = false;
                }
                if !name_ok {
                    ui.label(RichText::new("Pick a unique name").small());
                }
            });
        });
        if save {
            let m = Measure { name: dlg.name.trim().to_string(), formula: dlg.formula.trim().to_string(), fmt: dlg.fmt };
            match dlg.editing {
                Some(i) if i < self.p.measures.len() => {
                    let old = self.p.measures[i].name.clone();
                    if old != m.name {
                        // keep references working after a rename
                        for ms in &mut self.p.measures {
                            ms.formula = ms.formula.replace(&format!("[{old}]"), &format!("[{}]", m.name));
                        }
                        for pg in &mut self.p.pages {
                            for v in &mut pg.visuals {
                                for vf in &mut v.values {
                                    if vf.formula.contains(&format!("[{old}]")) {
                                        vf.formula = vf.formula.replace(&format!("[{old}]"), &format!("[{}]", m.name));
                                        if vf.label == old {
                                            vf.label = m.name.clone();
                                        }
                                    }
                                }
                            }
                        }
                    }
                    self.p.measures[i] = m;
                }
                _ => self.p.measures.push(m),
            }
            self.dirty = true;
        } else if keep {
            self.measure_dlg = Some(dlg);
        }
    }

    // ------------------------------------------------------------ data view

    pub fn ui_data_view(&mut self, ui: &mut egui::Ui) {
        let c = ui_colors(self.dark_ui);
        if self.p.tables.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new("No tables yet. Use Home > Get data to load a CSV file, or Sample for demo data.").color(c.sub));
            });
            return;
        }
        self.data_table = self.data_table.min(self.p.tables.len() - 1);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            for (i, t) in self.p.tables.iter().enumerate() {
                if ui.selectable_label(self.data_table == i, &t.name).clicked() {
                    self.data_table = i;
                }
            }
        });
        ui.add_space(4.0);
        let t = &self.p.tables[self.data_table];
        let row_h = 22.0;
        let widths: Vec<f32> = t
            .columns
            .iter()
            .map(|col| {
                let mut w = col.name.chars().count();
                for r in 0..col.len().min(60) {
                    w = w.max(col.key(r).chars().count());
                }
                (w as f32 * 7.4 + 22.0).clamp(70.0, 240.0)
            })
            .collect();
        let total_w: f32 = widths.iter().sum();
        let nrows = t.nrows();
        ui.label(RichText::new(format!("   {} rows, {} columns", nrows, t.columns.len())).small().color(c.sub));
        let cur = self.p.currency.clone();
        let _ = cur;
        egui::ScrollArea::both().auto_shrink(false).show_rows(ui, row_h, nrows + 1, |ui, range| {
            for ri in range {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(total_w.max(ui.available_width()), row_h), Sense::hover());
                let p = ui.painter_at(rect);
                if ri == 0 {
                    p.rect_filled(rect, 0.0, c.hover);
                } else if ri % 2 == 0 {
                    p.rect_filled(rect, 0.0, c.ribbon.linear_multiply(0.6));
                }
                let mut x = rect.left();
                for (ci, col) in t.columns.iter().enumerate() {
                    let w = widths[ci];
                    let clip = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(w, row_h));
                    let cp = p.with_clip_rect(clip);
                    if ri == 0 {
                        cp.text(Pos2::new(x + 8.0, rect.center().y), Align2::LEFT_CENTER, &col.name, FontId::proportional(12.5), c.text);
                    } else {
                        let s = col.key(ri - 1);
                        if col.is_num() {
                            cp.text(Pos2::new(x + w - 8.0, rect.center().y), Align2::RIGHT_CENTER, s, FontId::proportional(12.5), c.text);
                        } else {
                            cp.text(Pos2::new(x + 8.0, rect.center().y), Align2::LEFT_CENTER, s, FontId::proportional(12.5), c.text);
                        }
                    }
                    x += w;
                }
            }
        });
    }

    // ------------------------------------------------------------ model view

    pub fn ui_model_view(&mut self, ui: &mut egui::Ui) {
        let c = ui_colors(self.dark_ui);
        let mut remove_rel: Option<usize> = None;
        let mut add_rel: Option<Relationship> = None;
        egui::Panel::right("rels").default_size(270.0).frame(egui::Frame::new().fill(c.panel).inner_margin(egui::Margin::same(10)).stroke(Stroke::new(1.0, c.line))).show(ui, |ui| {
            ui.label(RichText::new("Relationships").strong().size(14.0));
            ui.label(RichText::new("A relationship links a column of one table (many) to a unique column of another (one), so that filters and groups work across tables.").small().color(c.sub));
            ui.add_space(4.0);
            for (i, r) in self.p.relationships.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.add(egui::Label::new(format!("{}[{}]  ->  {}[{}]", r.from_table, r.from_col, r.to_table, r.to_col)).truncate());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("x").clicked() {
                            remove_rel = Some(i);
                        }
                    });
                });
            }
            if self.p.relationships.is_empty() {
                ui.label(RichText::new("None yet").small());
            }
            ui.add_space(8.0);
            ui.separator();
            ui.label(RichText::new("New relationship").strong());
            let tnames: Vec<String> = self.p.tables.iter().map(|t| t.name.clone()).collect();
            for (pair, caption) in [(0usize, "From (many)"), (2usize, "To (one)")] {
                ui.label(caption);
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt(("relt", pair)).selected_text(if self.rel_form[pair].is_empty() { "Table" } else { &self.rel_form[pair] }).width(100.0).show_ui(ui, |ui| {
                        for n in &tnames {
                            if ui.selectable_label(self.rel_form[pair] == *n, n).clicked() {
                                self.rel_form[pair] = n.clone();
                                self.rel_form[pair + 1].clear();
                            }
                        }
                    });
                    let cols: Vec<String> = self.p.table(&self.rel_form[pair]).map(|t| t.columns.iter().map(|c| c.name.clone()).collect()).unwrap_or_default();
                    egui::ComboBox::from_id_salt(("relc", pair)).selected_text(if self.rel_form[pair + 1].is_empty() { "Column" } else { &self.rel_form[pair + 1] }).width(100.0).show_ui(ui, |ui| {
                        for n in &cols {
                            if ui.selectable_label(self.rel_form[pair + 1] == *n, n).clicked() {
                                self.rel_form[pair + 1] = n.clone();
                            }
                        }
                    });
                });
            }
            let ready = self.rel_form.iter().all(|s| !s.is_empty()) && self.rel_form[0] != self.rel_form[2];
            if ui.add_enabled(ready, egui::Button::new("Add relationship")).clicked() {
                add_rel = Some(Relationship { from_table: self.rel_form[0].clone(), from_col: self.rel_form[1].clone(), to_table: self.rel_form[2].clone(), to_col: self.rel_form[3].clone() });
            }
            ui.add_space(10.0);
            ui.separator();
            ui.label(RichText::new("Measures").strong());
            for m in &self.p.measures {
                ui.label(RichText::new(format!("fx {}  =  {}", m.name, m.formula)).small());
            }
        });
        if let Some(i) = remove_rel {
            self.p.relationships.remove(i);
            self.dirty = true;
        }
        if let Some(r) = add_rel {
            self.p.relationships.push(r);
            self.rel_form = Default::default();
            self.dirty = true;
        }

        let avail = ui.available_rect_before_wrap();
        ui.allocate_rect(avail, Sense::hover());
        let painter = ui.painter_at(avail);
        painter.rect_filled(avail, 0.0, c.bg);
        // dotted grid
        let mut gx = avail.left() + 10.0;
        while gx < avail.right() {
            let mut gy = avail.top() + 10.0;
            while gy < avail.bottom() {
                painter.circle_filled(Pos2::new(gx, gy), 0.8, c.line);
                gy += 24.0;
            }
            gx += 24.0;
        }
        let card_w = 210.0;
        let head_h = 30.0;
        let row_h = 20.0;
        let rect_of = |t: &Table| {
            let rows = t.columns.len().min(12) + usize::from(t.columns.len() > 12);
            Rect::from_min_size(avail.min + Vec2::new(t.pos.0, t.pos.1), Vec2::new(card_w, head_h + rows as f32 * row_h + 8.0))
        };
        // relationship lines under the cards
        for r in &self.p.relationships {
            let (Some(a), Some(b)) = (self.p.table(&r.from_table), self.p.table(&r.to_table)) else { continue };
            let (ra, rb) = (rect_of(a), rect_of(b));
            let left_to_right = ra.center().x < rb.center().x;
            let ya = |t: &Table, col: &str| {
                let i = t.columns.iter().position(|c| c.name == col).unwrap_or(0).min(11);
                head_h + i as f32 * row_h + row_h / 2.0
            };
            let (pa, pb) = if left_to_right {
                (Pos2::new(ra.right(), ra.top() + ya(a, &r.from_col)), Pos2::new(rb.left(), rb.top() + ya(b, &r.to_col)))
            } else {
                (Pos2::new(ra.left(), ra.top() + ya(a, &r.from_col)), Pos2::new(rb.right(), rb.top() + ya(b, &r.to_col)))
            };
            let dir = if left_to_right { 1.0 } else { -1.0 };
            let mid = (pa.x + pb.x) / 2.0;
            let (m1, m2) = (Pos2::new(mid, pa.y), Pos2::new(mid, pb.y));
            let st = Stroke::new(1.6, c.accent);
            painter.add(Shape::line(vec![pa, Pos2::new(pa.x + 14.0 * dir, pa.y), m1, m2, Pos2::new(pb.x - 14.0 * dir, pb.y), pb], st));
            painter.text(Pos2::new(pa.x + 8.0 * dir, pa.y - 9.0), Align2::CENTER_CENTER, "*", FontId::proportional(13.0), c.accent);
            painter.text(Pos2::new(pb.x - 8.0 * dir, pb.y - 9.0), Align2::CENTER_CENTER, "1", FontId::proportional(12.0), c.accent);
        }
        let n = self.p.tables.len();
        for i in 0..n {
            let r = rect_of(&self.p.tables[i]);
            let head = Rect::from_min_size(r.min, Vec2::new(card_w, head_h));
            let resp = ui.interact(head, egui::Id::new(("tblbox", i)), Sense::drag());
            if resp.dragged() {
                let d = resp.drag_delta();
                let t = &mut self.p.tables[i];
                t.pos.0 = (t.pos.0 + d.x).max(0.0);
                t.pos.1 = (t.pos.1 + d.y).max(0.0);
            }
            let t = &self.p.tables[i];
            painter.rect_filled(r.translate(Vec2::new(0.0, 2.0)), 8.0, Color32::from_black_alpha(50));
            painter.rect_filled(r, 8.0, c.panel);
            painter.rect_stroke(r, 8.0, Stroke::new(1.0, c.line), egui::StrokeKind::Inside);
            painter.rect_filled(head, egui::CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 }, c.ribbon.linear_multiply(if self.dark_ui { 1.3 } else { 0.97 }));
            painter.text(head.left_center() + Vec2::new(10.0, 0.0), Align2::LEFT_CENTER, &t.name, FontId::proportional(13.5), c.text);
            for (ci, col) in t.columns.iter().take(12).enumerate() {
                let y = r.top() + head_h + ci as f32 * row_h + row_h / 2.0;
                let col_c = if col.is_num() { c.accent } else { c.sub };
                painter.text(Pos2::new(r.left() + 10.0, y), Align2::LEFT_CENTER, if col.is_num() { "#" } else { "a" }, FontId::proportional(11.0), col_c);
                painter.text(Pos2::new(r.left() + 26.0, y), Align2::LEFT_CENTER, &col.name, FontId::proportional(12.0), c.text);
            }
            if t.columns.len() > 12 {
                painter.text(Pos2::new(r.left() + 10.0, r.bottom() - 14.0), Align2::LEFT_CENTER, format!("+ {} more", t.columns.len() - 12), FontId::proportional(11.0), c.sub);
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
        }
    }
}

pub trait CloneLite {
    fn clone_lite(&self) -> Project;
}

impl CloneLite for Project {
    /// A copy that shares nothing mutable with the original (used for previews while editing).
    fn clone_lite(&self) -> Project {
        self.clone()
    }
}

#[allow(dead_code)]
fn _unused(_: &epaint::Mesh) {}
