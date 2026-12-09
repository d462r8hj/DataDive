//! Application state, the frame loop and the report canvas.

use crate::charts::{self, Ctx};
use crate::engine::*;
use crate::model::*;
use eframe::egui::{self, Align2, Color32, CursorIcon, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum View {
    Report,
    Data,
    Model,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RibbonTab {
    Home,
    Insert,
    Modeling,
    View,
}

#[derive(Default, Clone)]
pub struct Args {
    pub screenshot: Option<PathBuf>,
    pub page: usize,
    pub view: Option<String>,
    pub open: Option<PathBuf>,
    pub select: Option<usize>,
}

pub struct Cross {
    pub visual: u32,
    pub field: FieldRef,
    pub value: String,
}

pub struct MeasureDlg {
    pub editing: Option<usize>,
    pub name: String,
    pub formula: String,
    pub fmt: NumFmt,
}

pub struct App {
    pub p: Project,
    pub path: Option<PathBuf>,
    pub view: View,
    pub tab: RibbonTab,
    pub page: usize,
    pub selected: Option<u32>,
    pub cache: HashMap<u32, VisualData>,
    pub dirty: bool,
    pub cross: Option<Cross>,
    pub scroll: HashMap<u32, f32>,
    pub undo: Vec<String>,
    pub redo: Vec<String>,
    pub committed: String,
    pub status: String,
    pub dark_ui: bool,
    applied_dark: Option<bool>,
    pub measure_dlg: Option<MeasureDlg>,
    pub data_table: usize,
    pub field_search: String,
    pub rel_form: [String; 4],
    pub rename: Option<(usize, String)>,
    pub modified: bool,
    pub clipboard: Option<Visual>,
    args: Args,
    frames: u32,
    shot: Arc<Mutex<Option<Arc<egui::ColorImage>>>>,
    shot_sent: bool,
}

pub struct UiColors {
    pub bg: Color32,
    pub panel: Color32,
    pub ribbon: Color32,
    pub text: Color32,
    pub sub: Color32,
    pub line: Color32,
    pub accent: Color32,
    pub hover: Color32,
}

pub fn ui_colors(dark: bool) -> UiColors {
    let accent = Color32::from_rgb(0x1F, 0xB5, 0xA3);
    if dark {
        UiColors {
            bg: Color32::from_rgb(0x12, 0x15, 0x1C),
            panel: Color32::from_rgb(0x1A, 0x1E, 0x28),
            ribbon: Color32::from_rgb(0x21, 0x26, 0x33),
            text: Color32::from_rgb(0xE4, 0xE8, 0xF0),
            sub: Color32::from_rgb(0x8E, 0x97, 0xAB),
            line: Color32::from_rgb(0x32, 0x39, 0x4A),
            accent,
            hover: Color32::from_rgb(0x2D, 0x34, 0x45),
        }
    } else {
        UiColors {
            bg: Color32::from_rgb(0xE9, 0xEC, 0xF1),
            panel: Color32::from_rgb(0xFA, 0xFB, 0xFC),
            ribbon: Color32::from_rgb(0xF1, 0xF3, 0xF7),
            text: Color32::from_rgb(0x1F, 0x24, 0x30),
            sub: Color32::from_rgb(0x6B, 0x73, 0x86),
            line: Color32::from_rgb(0xD5, 0xD9, 0xE2),
            accent: Color32::from_rgb(0x11, 0x9A, 0x8A),
            hover: Color32::from_rgb(0xE0, 0xE4, 0xEC),
        }
    }
}

pub fn quote(t: &str) -> String {
    if t.chars().all(|c| c.is_alphanumeric() || c == '_') { t.to_string() } else { format!("'{t}'") }
}

pub fn value_from_column(f: &FieldRef, numeric: bool) -> ValueField {
    if numeric {
        ValueField { formula: format!("SUM({}[{}])", quote(&f.table), f.column), label: format!("Sum of {}", f.column), fmt: NumFmt::Auto }
    } else {
        ValueField {
            formula: format!("DISTINCTCOUNT({}[{}])", quote(&f.table), f.column),
            label: format!("Count of {}", f.column),
            fmt: NumFmt::Auto,
        }
    }
}

pub fn value_from_measure(m: &Measure) -> ValueField {
    ValueField { formula: format!("[{}]", m.name), label: m.name.clone(), fmt: m.fmt }
}

pub fn auto_title(v: &Visual) -> String {
    if !v.title.is_empty() {
        return v.title.clone();
    }
    match v.kind {
        VisualKind::Card | VisualKind::TextBox | VisualKind::Table => String::new(),
        VisualKind::Slicer => v.category.as_ref().map(|c| c.column.clone()).unwrap_or_default(),
        _ => {
            let vals: Vec<&str> = v.values.iter().map(|x| x.label.as_str()).collect();
            let vals = vals.join(" and ");
            match &v.category {
                Some(c) if !vals.is_empty() => format!("{vals} by {}", c.column),
                _ => vals,
            }
        }
    }
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, args: Args) -> Self {
        let mut p = crate::data::sample_project();
        let mut status = "Welcome to DataDive - sample data is loaded. Use Get data to bring in your own tables.".to_string();
        let mut path = None;
        if let Some(f) = &args.open {
            match std::fs::read_to_string(f).ok().and_then(|s| serde_json::from_str::<Project>(&s).ok()) {
                Some(pr) => {
                    p = pr;
                    path = Some(f.clone());
                    status = format!("Opened {}", f.display());
                }
                None => status = "Could not open that file".into(),
            }
        }
        let committed = p.design_json();
        let view = match args.view.as_deref() {
            Some("data") => View::Data,
            Some("model") => View::Model,
            _ => View::Report,
        };
        let page = args.page.min(p.pages.len().saturating_sub(1));
        let mut app = App {
            p,
            path,
            view,
            tab: RibbonTab::Home,
            page,
            selected: None,
            cache: HashMap::new(),
            dirty: true,
            cross: None,
            scroll: HashMap::new(),
            undo: vec![],
            redo: vec![],
            committed,
            status,
            dark_ui: true,
            applied_dark: None,
            measure_dlg: None,
            data_table: 0,
            field_search: String::new(),
            rel_form: Default::default(),
            rename: None,
            modified: false,
            clipboard: None,
            args,
            frames: 0,
            shot: Arc::new(Mutex::new(None)),
            shot_sent: false,
        };
        if let Some(i) = app.args.select {
            app.selected = app.p.pages.get(app.page).and_then(|pg| pg.visuals.get(i)).map(|v| v.id);
        }
        let _ = cc;
        app
    }

    pub fn cur_page(&self) -> &Page {
        &self.p.pages[self.page.min(self.p.pages.len() - 1)]
    }

    pub fn sel_visual(&self) -> Option<&Visual> {
        let id = self.selected?;
        self.cur_page().visuals.iter().find(|v| v.id == id)
    }

    pub fn sel_visual_mut(&mut self) -> Option<&mut Visual> {
        let id = self.selected?;
        let pg = self.page.min(self.p.pages.len() - 1);
        self.p.pages[pg].visuals.iter_mut().find(|v| v.id == id)
    }

    pub fn apply_style(&mut self, ctx: &egui::Context) {
        if self.applied_dark == Some(self.dark_ui) {
            return;
        }
        self.applied_dark = Some(self.dark_ui);
        let c = ui_colors(self.dark_ui);
        let mut v = if self.dark_ui { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.panel_fill = c.panel;
        v.window_fill = c.panel;
        v.extreme_bg_color = c.bg;
        v.faint_bg_color = c.hover;
        v.override_text_color = Some(c.text);
        v.window_stroke = Stroke::new(1.0, c.line);
        v.selection.bg_fill = c.accent.linear_multiply(0.45);
        v.selection.stroke = Stroke::new(1.0, c.accent);
        v.hyperlink_color = c.accent;
        let r = egui::CornerRadius::same(5);
        v.widgets.noninteractive.corner_radius = r;
        v.widgets.inactive.corner_radius = r;
        v.widgets.hovered.corner_radius = r;
        v.widgets.active.corner_radius = r;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, c.line);
        v.widgets.inactive.bg_fill = c.hover;
        v.widgets.inactive.weak_bg_fill = c.hover;
        v.widgets.hovered.weak_bg_fill = c.line;
        v.widgets.hovered.bg_fill = c.line;
        ctx.set_visuals(v);
        ctx.global_style_mut(|s| {
            use egui::TextStyle::*;
            s.text_styles.insert(Body, FontId::proportional(13.5));
            s.text_styles.insert(Button, FontId::proportional(13.5));
            s.text_styles.insert(Small, FontId::proportional(11.0));
            s.text_styles.insert(Heading, FontId::proportional(17.0));
            s.spacing.item_spacing = Vec2::new(8.0, 6.0);
        });
    }

    // ------------------------------------------------------------ actions

    pub fn recompute(&mut self) {
        self.dirty = false;
        let pg = self.page.min(self.p.pages.len() - 1);
        let mut out = HashMap::new();
        {
            let eng = Engine::new(&self.p);
            let page = &self.p.pages[pg];
            for v in &page.visuals {
                let filters = self.filters_for(page, v);
                out.insert(v.id, eng.compute(v, &filters));
            }
        }
        self.cache = out;
    }

    fn filters_for(&self, page: &Page, v: &Visual) -> Vec<Filter> {
        let mut f = vec![];
        if v.kind == VisualKind::Slicer {
            return f;
        }
        for s in &page.visuals {
            if s.kind == VisualKind::Slicer && s.id != v.id && !s.slicer_sel.is_empty() {
                if let Some(c) = &s.category {
                    f.push(Filter { field: c.clone(), values: s.slicer_sel.iter().cloned().collect() });
                }
            }
        }
        if let Some(c) = &self.cross {
            if c.visual != v.id {
                f.push(Filter { field: c.field.clone(), values: std::iter::once(c.value.clone()).collect() });
            }
        }
        f
    }

    pub fn do_undo(&mut self) {
        if let Some(prev) = self.undo.pop() {
            self.redo.push(self.committed.clone());
            self.p.restore_design(&prev);
            self.committed = prev;
            self.after_restore();
        }
    }

    pub fn do_redo(&mut self) {
        if let Some(next) = self.redo.pop() {
            self.undo.push(self.committed.clone());
            self.p.restore_design(&next);
            self.committed = next;
            self.after_restore();
        }
    }

    fn after_restore(&mut self) {
        self.page = self.page.min(self.p.pages.len() - 1);
        self.selected = None;
        self.cross = None;
        self.dirty = true;
        self.modified = true;
    }

    fn commit_changes(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        let now = self.p.design_json();
        if now != self.committed {
            self.undo.push(std::mem::replace(&mut self.committed, now));
            if self.undo.len() > 100 {
                self.undo.remove(0);
            }
            self.redo.clear();
            self.dirty = true;
            self.modified = true;
        }
    }

    pub fn add_visual(&mut self, kind: VisualKind) -> u32 {
        let id = self.p.new_id();
        let n = self.cur_page().visuals.len() as f32;
        let (w, h) = kind.default_size();
        let x = (40.0 + (n * 28.0) % 300.0).min(PAGE_W - w);
        let y = (90.0 + (n * 28.0) % 240.0).min(PAGE_H - h);
        let v = Visual::new(id, kind, x, y);
        let pg = self.page;
        self.p.pages[pg].visuals.push(v);
        self.selected = Some(id);
        self.dirty = true;
        id
    }

    pub fn delete_selected(&mut self) {
        if let Some(id) = self.selected.take() {
            let pg = self.page;
            self.p.pages[pg].visuals.retain(|v| v.id != id);
            if self.cross.as_ref().map(|c| c.visual == id).unwrap_or(false) {
                self.cross = None;
            }
        }
    }

    pub fn duplicate_selected(&mut self) {
        if let Some(mut v) = self.sel_visual().cloned() {
            v.id = self.p.new_id();
            v.x = (v.x + 24.0).min(PAGE_W - v.w);
            v.y = (v.y + 24.0).min(PAGE_H - v.h);
            self.selected = Some(v.id);
            let pg = self.page;
            self.p.pages[pg].visuals.push(v);
        }
    }

    pub fn is_field_used(&self, v: &Visual, f: &FieldRef) -> bool {
        v.category.as_ref() == Some(f) || v.columns.contains(f) || {
            let sum = format!("[{}]", f.column);
            let q = format!("({}[{}])", quote(&f.table), f.column);
            v.values.iter().any(|x| x.formula.contains(&q) && !sum.is_empty())
        }
    }

    /// Click on a column in the field list: add it to (or take it from) the selected visual.
    pub fn toggle_column(&mut self, f: FieldRef) {
        let numeric = self.p.table(&f.table).and_then(|t| t.col(&f.column)).map(|c| c.is_num()).unwrap_or(false);
        if self.sel_visual().is_none() {
            self.add_visual(VisualKind::ColumnChart);
        }
        let used = self.sel_visual().map(|v| self.is_field_used(v, &f)).unwrap_or(false);
        let vf = value_from_column(&f, numeric);
        let Some(v) = self.sel_visual_mut() else { return };
        match v.kind {
            VisualKind::TextBox => {}
            VisualKind::Slicer => v.category = if used { None } else { Some(f) },
            VisualKind::Card => {
                v.values = if used { vec![] } else { vec![vf] };
            }
            VisualKind::Table => {
                if numeric {
                    if let Some(i) = v.values.iter().position(|x| x.formula == vf.formula) {
                        v.values.remove(i);
                    } else {
                        v.values.push(vf);
                    }
                } else if let Some(i) = v.columns.iter().position(|c| *c == f) {
                    v.columns.remove(i);
                } else {
                    v.columns.push(f);
                }
            }
            _ => {
                if numeric {
                    if let Some(i) = v.values.iter().position(|x| x.formula == vf.formula) {
                        v.values.remove(i);
                    } else {
                        v.values.push(vf);
                    }
                } else if used {
                    v.category = None;
                } else {
                    v.category = Some(f);
                }
            }
        }
    }

    pub fn toggle_measure(&mut self, m: &Measure) {
        if self.sel_visual().is_none() {
            self.add_visual(VisualKind::Card);
        }
        let vf = value_from_measure(m);
        let Some(v) = self.sel_visual_mut() else { return };
        match v.kind {
            VisualKind::Card => {
                v.values = if v.values.first().map(|x| x.formula == vf.formula).unwrap_or(false) { vec![] } else { vec![vf] };
            }
            VisualKind::TextBox | VisualKind::Slicer => {}
            _ => {
                if let Some(i) = v.values.iter().position(|x| x.formula == vf.formula) {
                    v.values.remove(i);
                } else {
                    v.values.push(vf);
                }
            }
        }
    }

    pub fn auto_relationships(&mut self, new_table: &str) {
        let Some(nt) = self.p.table(new_table).cloned() else { return };
        let mut add: Vec<Relationship> = vec![];
        for other in self.p.tables.iter().filter(|t| t.name != new_table) {
            for nc in &nt.columns {
                let Some(oc) = other.col(&nc.name) else { continue };
                if nc.is_num() != oc.is_num() {
                    continue;
                }
                let uniq = |c: &Column| {
                    let s: std::collections::HashSet<String> = (0..c.len()).map(|r| c.key(r)).collect();
                    s.len() == c.len() && c.len() > 0
                };
                let (nu, ou) = (uniq(nc), uniq(oc));
                let exists = self.p.relationships.iter().any(|r| {
                    (r.from_table == other.name && r.to_table == nt.name) || (r.from_table == nt.name && r.to_table == other.name)
                });
                if exists || add.iter().any(|r| r.from_table == other.name || r.to_table == other.name) {
                    continue;
                }
                if nu && !ou {
                    add.push(Relationship { from_table: other.name.clone(), from_col: oc.name.clone(), to_table: nt.name.clone(), to_col: nc.name.clone() });
                } else if ou && !nu {
                    add.push(Relationship { from_table: nt.name.clone(), from_col: nc.name.clone(), to_table: other.name.clone(), to_col: oc.name.clone() });
                }
            }
        }
        self.p.relationships.extend(add);
    }

    pub fn save(&mut self, as_new: bool) {
        let target = if as_new || self.path.is_none() {
            rfd::FileDialog::new()
                .set_file_name(format!("{}.dive", self.p.name))
                .add_filter("DataDive project", &["dive"])
                .save_file()
        } else {
            self.path.clone()
        };
        let Some(path) = target else { return };
        match serde_json::to_vec(&self.p).map_err(|e| e.to_string()).and_then(|b| std::fs::write(&path, b).map_err(|e| e.to_string())) {
            Ok(()) => {
                self.status = format!("Saved {}", path.display());
                if let Some(n) = path.file_stem() {
                    self.p.name = n.to_string_lossy().to_string();
                }
                self.path = Some(path);
                self.modified = false;
            }
            Err(e) => self.status = format!("Could not save: {e}"),
        }
    }

    pub fn open_project(&mut self) {
        let Some(path) = rfd::FileDialog::new().add_filter("DataDive project", &["dive"]).pick_file() else { return };
        match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|s| serde_json::from_str::<Project>(&s).map_err(|e| e.to_string())) {
            Ok(p) => {
                self.p = p;
                self.committed = self.p.design_json();
                self.undo.clear();
                self.redo.clear();
                self.page = 0;
                self.selected = None;
                self.cross = None;
                self.data_table = 0;
                self.dirty = true;
                self.modified = false;
                self.status = format!("Opened {}", path.display());
                self.path = Some(path);
            }
            Err(e) => self.status = format!("Could not open the file: {e}"),
        }
    }

    pub fn new_project(&mut self) {
        self.p = Project::empty();
        self.committed = self.p.design_json();
        self.undo.clear();
        self.redo.clear();
        self.page = 0;
        self.selected = None;
        self.cross = None;
        self.path = None;
        self.dirty = true;
        self.status = "New empty project - use Get data to add tables".into();
    }

    pub fn load_sample(&mut self) {
        self.p = crate::data::sample_project();
        self.committed = self.p.design_json();
        self.undo.clear();
        self.redo.clear();
        self.page = 0;
        self.selected = None;
        self.cross = None;
        self.path = None;
        self.dirty = true;
        self.status = "Sample data loaded".into();
    }

    pub fn get_data(&mut self) {
        let Some(files) = rfd::FileDialog::new().add_filter("Data files", &["csv", "tsv", "txt"]).pick_files() else { return };
        let mut added = vec![];
        for f in files {
            match crate::data::load_csv(&f) {
                Ok(mut t) => {
                    let base = t.name.clone();
                    let mut i = 2;
                    while self.p.table(&t.name).is_some() {
                        t.name = format!("{base} {i}");
                        i += 1;
                    }
                    let n = self.p.tables.len() as f32;
                    t.pos = (60.0 + 230.0 * (n % 3.0), 60.0 + 200.0 * (n / 3.0).floor());
                    let name = t.name.clone();
                    self.p.tables.push(t);
                    self.auto_relationships(&name);
                    added.push(name);
                }
                Err(e) => {
                    self.status = format!("{}: {e}", f.display());
                    return;
                }
            }
        }
        if !added.is_empty() {
            self.status = format!("Loaded: {}", added.join(", "));
            self.view = View::Data;
            self.data_table = self.p.tables.len() - 1;
            self.dirty = true;
            self.modified = true;
        }
    }

    pub fn import_layout(&mut self) {
        let Some(path) = rfd::FileDialog::new().add_filter("Report files", &["pbix"]).pick_file() else { return };
        let mut next = self.p.next_id;
        match crate::pbix::import(&path, &mut next) {
            Ok(imp) => {
                self.p.next_id = next;
                let n = imp.pages.len();
                let first = self.p.pages.len();
                for mut pg in imp.pages {
                    let mut name = pg.name.clone();
                    let mut i = 2;
                    while self.p.pages.iter().any(|p| p.name == name) {
                        name = format!("{} ({i})", pg.name);
                        i += 1;
                    }
                    pg.name = name;
                    self.p.pages.push(pg);
                }
                self.page = first;
                self.view = View::Report;
                self.selected = None;
                self.dirty = true;
                self.status = format!(
                    "Imported {} pages with {} visuals ({} helper pages/decorations skipped). The data inside that file is not read - pick fields for each visual from your own tables.",
                    n, imp.visuals, imp.skipped
                );
            }
            Err(e) => self.status = e,
        }
    }

    pub fn export_png_request(&mut self, ctx: &egui::Context) {
        let Some(path) = rfd::FileDialog::new().add_filter("PNG image", &["png"]).set_file_name("report.png").save_file() else { return };
        self.args.screenshot = Some(path);
        self.frames = 0;
        self.shot_sent = false;
        ctx.request_repaint();
    }

    // ------------------------------------------------------------ report canvas

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        use egui::{Key, Modifiers};
        let typing = ctx.egui_wants_keyboard_input();
        let (ctrl, shift) = ctx.input(|i| (i.modifiers.command, i.modifiers.shift));
        if ctx.input(|i| i.key_pressed(Key::S) && i.modifiers.command) {
            self.save(shift);
        }
        if ctx.input(|i| i.key_pressed(Key::O) && i.modifiers.command) {
            self.open_project();
        }
        if typing {
            return;
        }
        if ctrl && ctx.input(|i| i.key_pressed(Key::Z)) {
            if shift { self.do_redo() } else { self.do_undo() }
        }
        if ctrl && ctx.input(|i| i.key_pressed(Key::Y)) {
            self.do_redo();
        }
        if self.view == View::Report {
            if ctx.input(|i| i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace)) {
                self.delete_selected();
            }
            if ctrl && ctx.input(|i| i.key_pressed(Key::D)) {
                self.duplicate_selected();
            }
            if ctrl && ctx.input(|i| i.key_pressed(Key::C)) {
                self.clipboard = self.sel_visual().cloned();
            }
            if ctrl && ctx.input(|i| i.key_pressed(Key::V)) {
                if let Some(mut v) = self.clipboard.clone() {
                    v.id = self.p.new_id();
                    v.x = (v.x + 24.0).min(PAGE_W - v.w);
                    v.y = (v.y + 24.0).min(PAGE_H - v.h);
                    self.selected = Some(v.id);
                    let pg = self.page;
                    self.p.pages[pg].visuals.push(v);
                }
            }
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.selected = None;
                if self.cross.take().is_some() {
                    self.dirty = true;
                }
            }
            let step = if ctx.input(|i| i.modifiers.matches_exact(Modifiers::SHIFT)) { 10.0 } else { 1.0 };
            let (dx, dy) = ctx.input(|i| {
                (
                    (i.key_pressed(Key::ArrowRight) as i32 - i.key_pressed(Key::ArrowLeft) as i32) as f32,
                    (i.key_pressed(Key::ArrowDown) as i32 - i.key_pressed(Key::ArrowUp) as i32) as f32,
                )
            });
            if dx != 0.0 || dy != 0.0 {
                if let Some(v) = self.sel_visual_mut() {
                    v.x += dx * step;
                    v.y += dy * step;
                }
            }
        }
    }

    pub fn report_canvas(&mut self, ui: &mut egui::Ui) {
        let c = ui_colors(self.dark_ui);
        let avail = ui.available_rect_before_wrap();
        let bg_resp = ui.allocate_rect(avail, Sense::click());
        let painter = ui.painter_at(avail);
        painter.rect_filled(avail, 0.0, c.bg);
        let margin = 28.0;
        let s = ((avail.width() - margin * 2.0) / PAGE_W).min((avail.height() - margin * 2.0) / PAGE_H).max(0.2);
        let page_rect = Rect::from_center_size(avail.center(), Vec2::new(PAGE_W, PAGE_H) * s);
        let th = charts::page_theme(self.p.dark_page);
        painter.rect_filled(page_rect.translate(Vec2::new(0.0, 3.0)).expand(1.0), 6.0, Color32::from_black_alpha(60));
        painter.rect_filled(page_rect, 4.0, th.bg);
        let pal = charts::palette(self.p.palette);
        let pg = self.page.min(self.p.pages.len() - 1);
        let pointer = ui.input(|i| i.pointer.hover_pos());
        let page_painter = ui.painter_at(page_rect);

        // which visual is under the pointer (topmost)
        let rect_of = |v: &Visual| Rect::from_min_size(page_rect.min + Vec2::new(v.x, v.y) * s, Vec2::new(v.w, v.h) * s);
        let top_under = pointer.and_then(|pp| self.p.pages[pg].visuals.iter().rev().find(|v| rect_of(v).contains(pp)).map(|v| v.id));
        let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);

        enum Act {
            Delete(u32),
            Duplicate(u32),
            Front(u32),
            Back(u32),
        }
        let mut act: Option<Act> = None;
        let mut new_cross: Option<Option<Cross>> = None;
        let mut new_sel: Option<Option<u32>> = None;
        let mut slicer_toggle: Option<(u32, String)> = None;

        let n = self.p.pages[pg].visuals.len();
        for i in 0..n {
            let v = self.p.pages[pg].visuals[i].clone();
            let r = rect_of(&v);
            let selected = self.selected == Some(v.id);
            if v.kind != VisualKind::TextBox {
                page_painter.rect_filled(r, 6.0 * s.min(1.0), th.card);
                page_painter.rect_stroke(r, 6.0 * s.min(1.0), Stroke::new(1.0, th.card_border), egui::StrokeKind::Inside);
            }
            let title = auto_title(&v);
            let head = if v.show_title && !title.is_empty() && v.kind != VisualKind::TextBox { 26.0 * s } else { 0.0 };
            if head > 0.0 {
                let t = fit_title(&page_painter, &title, 12.0 * s, r.width() - 20.0 * s);
                page_painter.text(
                    Pos2::new(r.left() + 10.0 * s, r.top() + 14.0 * s),
                    Align2::LEFT_CENTER,
                    t,
                    FontId::proportional((12.0 * s).max(7.0)),
                    th.text,
                );
            }
            let content = Rect::from_min_max(
                Pos2::new(r.left() + 8.0 * s, r.top() + head.max(6.0 * s)),
                Pos2::new(r.right() - 8.0 * s, r.bottom() - 6.0 * s),
            );
            let data = self.cache.get(&v.id).cloned().unwrap_or_default();
            let hover = if top_under == Some(v.id) { pointer } else { None };
            let selected_idx = self.cross.as_ref().filter(|c| c.visual == v.id).and_then(|c| {
                data.keys.iter().position(|k| k.first().map(|x| *x == c.value).unwrap_or(false))
            });
            let scroll = self.scroll.get(&v.id).copied().unwrap_or(0.0);
            let out = if content.width() > 10.0 && content.height() > 10.0 {
                let cp = page_painter.with_clip_rect(content.intersect(page_rect));
                let cx = Ctx {
                    painter: &cp,
                    rect: content,
                    s,
                    v: &v,
                    d: &data,
                    th: &th,
                    pal,
                    cur: &self.p.currency,
                    hover,
                    selected: selected_idx,
                    scroll,
                };
                charts::draw_visual(&cx)
            } else {
                charts::DrawOut { hover_idx: None, tooltip: None, max_scroll: 0.0 }
            };
            if hover.is_some() && out.max_scroll > 0.0 && scroll_y != 0.0 {
                let e = self.scroll.entry(v.id).or_default();
                *e = (*e - scroll_y).clamp(0.0, out.max_scroll);
            }

            // interaction
            let resp = ui.interact(r, egui::Id::new(("visual", v.id)), Sense::click_and_drag());
            if resp.drag_started() || resp.clicked() {
                new_sel = Some(Some(v.id));
            }
            if resp.dragged() {
                let d = resp.drag_delta() / s;
                let vm = &mut self.p.pages[pg].visuals[i];
                vm.x = (vm.x + d.x).clamp(-vm.w + 40.0, PAGE_W - 40.0);
                vm.y = (vm.y + d.y).clamp(0.0, PAGE_H - 24.0);
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            }
            if resp.clicked() {
                if let Some(idx) = out.hover_idx {
                    match v.kind {
                        VisualKind::Slicer => {
                            if let Some(ch) = data.choices.get(idx) {
                                slicer_toggle = Some((v.id, ch.clone()));
                            }
                        }
                        VisualKind::Table | VisualKind::Card | VisualKind::TextBox => {}
                        _ => {
                            if let (Some(cat), Some(key)) = (&v.category, data.keys.get(idx)) {
                                let val = key.first().cloned().unwrap_or_default();
                                let same = self.cross.as_ref().map(|c| c.visual == v.id && c.value == val).unwrap_or(false);
                                new_cross = Some(if same { None } else { Some(Cross { visual: v.id, field: cat.clone(), value: val }) });
                            }
                        }
                    }
                } else if matches!(v.kind, VisualKind::ColumnChart | VisualKind::BarChart | VisualKind::LineChart | VisualKind::AreaChart | VisualKind::Donut) {
                    if self.cross.as_ref().map(|c| c.visual == v.id).unwrap_or(false) {
                        new_cross = Some(None);
                    }
                }
            }
            if let Some(t) = &out.tooltip {
                resp.clone().on_hover_text(t.clone());
            }
            resp.context_menu(|ui| {
                if ui.button("Duplicate").clicked() {
                    act = Some(Act::Duplicate(v.id));
                    ui.close();
                }
                if ui.button("Bring to front").clicked() {
                    act = Some(Act::Front(v.id));
                    ui.close();
                }
                if ui.button("Send to back").clicked() {
                    act = Some(Act::Back(v.id));
                    ui.close();
                }
                if ui.button("Delete").clicked() {
                    act = Some(Act::Delete(v.id));
                    ui.close();
                }
            });
            if selected {
                painter.rect_stroke(r.expand(1.0), 4.0, Stroke::new(1.6, c.accent), egui::StrokeKind::Outside);
            } else if resp.hovered() {
                painter.rect_stroke(r, 5.0, Stroke::new(1.0, c.accent.linear_multiply(0.6)), egui::StrokeKind::Outside);
            }
        }

        // resize handles of the selected visual
        if let Some(id) = self.selected {
            if let Some(i) = self.p.pages[pg].visuals.iter().position(|v| v.id == id) {
                let r = rect_of(&self.p.pages[pg].visuals[i]);
                let hs = [(0.0, 0.0, CursorIcon::ResizeNwSe), (0.5, 0.0, CursorIcon::ResizeVertical), (1.0, 0.0, CursorIcon::ResizeNeSw), (0.0, 0.5, CursorIcon::ResizeHorizontal), (1.0, 0.5, CursorIcon::ResizeHorizontal), (0.0, 1.0, CursorIcon::ResizeNeSw), (0.5, 1.0, CursorIcon::ResizeVertical), (1.0, 1.0, CursorIcon::ResizeNwSe)];
                for (k, (hx, hy, cur)) in hs.iter().enumerate() {
                    let pos = Pos2::new(r.left() + r.width() * hx, r.top() + r.height() * hy);
                    let hr = Rect::from_center_size(pos, Vec2::splat(11.0));
                    let resp = ui.interact(hr, egui::Id::new(("handle", id, k)), Sense::drag());
                    painter.rect_filled(Rect::from_center_size(pos, Vec2::splat(8.0)), 2.0, Color32::WHITE);
                    painter.rect_stroke(Rect::from_center_size(pos, Vec2::splat(8.0)), 2.0, Stroke::new(1.5, c.accent), egui::StrokeKind::Inside);
                    if resp.hovered() || resp.dragged() {
                        ui.ctx().set_cursor_icon(*cur);
                    }
                    if resp.dragged() {
                        let d = resp.drag_delta() / s;
                        let v = &mut self.p.pages[pg].visuals[i];
                        let (minw, minh) = (60.0, 36.0);
                        if *hx == 0.0 {
                            let nw = (v.w - d.x).max(minw);
                            v.x += v.w - nw;
                            v.w = nw;
                        } else if *hx == 1.0 {
                            v.w = (v.w + d.x).max(minw);
                        }
                        if *hy == 0.0 {
                            let nh = (v.h - d.y).max(minh);
                            v.y += v.h - nh;
                            v.h = nh;
                        } else if *hy == 1.0 {
                            v.h = (v.h + d.y).max(minh);
                        }
                    }
                }
            }
        }

        if bg_resp.clicked() {
            new_sel = Some(None);
            if self.cross.is_some() {
                new_cross = Some(None);
            }
        }
        if let Some(sel) = new_sel {
            self.selected = sel;
        }
        if let Some(cr) = new_cross {
            self.cross = cr;
            self.dirty = true;
        }
        if let Some((id, val)) = slicer_toggle {
            if let Some(v) = self.p.pages[pg].visuals.iter_mut().find(|v| v.id == id) {
                if let Some(i) = v.slicer_sel.iter().position(|x| *x == val) {
                    v.slicer_sel.remove(i);
                } else {
                    v.slicer_sel.push(val);
                }
            }
        }
        match act {
            Some(Act::Delete(id)) => {
                self.selected = Some(id);
                self.delete_selected();
            }
            Some(Act::Duplicate(id)) => {
                self.selected = Some(id);
                self.duplicate_selected();
            }
            Some(Act::Front(id)) => {
                let vs = &mut self.p.pages[pg].visuals;
                if let Some(i) = vs.iter().position(|v| v.id == id) {
                    let v = vs.remove(i);
                    vs.push(v);
                }
            }
            Some(Act::Back(id)) => {
                let vs = &mut self.p.pages[pg].visuals;
                if let Some(i) = vs.iter().position(|v| v.id == id) {
                    let v = vs.remove(i);
                    vs.insert(0, v);
                }
            }
            None => {}
        }
        // hint when the page is empty
        if self.p.pages[pg].visuals.is_empty() {
            painter.text(
                page_rect.center(),
                Align2::CENTER_CENTER,
                "Empty page\nPick a visual type on the right, then tick fields to fill it",
                FontId::proportional(15.0),
                th.sub,
            );
        }
    }

    fn screenshot_step(&mut self, ctx: &egui::Context) {
        let Some(path) = self.args.screenshot.clone() else { return };
        self.frames += 1;
        ctx.request_repaint();
        if self.frames == 100 && !self.shot_sent {
            self.shot_sent = true;
            let slot = self.shot.clone();
            ctx.request_screenshot(move |img| {
                if let Ok(mut g) = slot.lock() {
                    *g = Some(img);
                }
            });
        }
        let img = self.shot.lock().ok().and_then(|mut g| g.take());
        if let Some(img) = img {
            let [w, h] = img.resolution();
            let Some(mut buf) = image::RgbaImage::from_raw(w as u32, h as u32, img.as_raw().to_vec()) else { return };
            for px in buf.pixels_mut() {
                px.0[3] = 255;
            }
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            match buf.save(&path) {
                Ok(()) => self.status = format!("Saved picture to {}", path.display()),
                Err(e) => eprintln!("could not save screenshot: {e}"),
            }
            if self.args.screenshot_is_cli() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                self.args.screenshot = None;
            }
        }
        if self.frames > 600 && self.args.screenshot_is_cli() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl Args {
    fn screenshot_is_cli(&self) -> bool {
        std::env::args().any(|a| a == "--screenshot")
    }
}

fn fit_title(p: &egui::Painter, s: &str, size: f32, max_w: f32) -> String {
    let w = |t: &str| p.layout_no_wrap(t.to_string(), FontId::proportional(size.max(7.0)), Color32::WHITE).size().x;
    if w(s) <= max_w {
        return s.to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    for n in (1..chars.len()).rev() {
        let t: String = chars[..n].iter().collect::<String>() + "…";
        if w(&t) <= max_w {
            return t;
        }
    }
    "…".into()
}

impl eframe::App for App {
    fn logic(&mut self, _ctx: &egui::Context, _frame: &mut eframe::Frame) {}

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.apply_style(&ctx);
        self.handle_shortcuts(&ctx);
        if self.dirty {
            self.recompute();
        }
        let title = format!("DataDive - {}{}", self.p.name, if self.modified { " *" } else { "" });
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));

        self.ui_top(ui);
        self.ui_bottom(ui);
        self.ui_nav(ui);
        if self.view == View::Report {
            self.ui_viz_pane(ui);
            self.ui_fields_pane(ui);
        }
        let c = ui_colors(self.dark_ui);
        egui::CentralPanel::default().frame(egui::Frame::new().fill(c.bg)).show(ui, |ui| match self.view {
            View::Report => self.report_canvas(ui),
            View::Data => self.ui_data_view(ui),
            View::Model => self.ui_model_view(ui),
        });
        self.ui_measure_dialog(&ctx);

        self.commit_changes(&ctx);
        if self.dirty {
            self.recompute();
        }
        self.screenshot_step(&ctx);
    }
}
