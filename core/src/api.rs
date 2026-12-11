//! JSON interface for the native front ends: `call(r#"{"cmd":"page","index":0}"#)` →
//! `{"ok":true,"data":…}` or `{"ok":false,"error":"…"}`. One project per process; every change
//! is recorded for undo/redo. Commands: docs/core-api.md.

use crate::edit;
use crate::engine::{Engine, Filter, VisualData};
use crate::format::{self, axis_fmt, fmt_num, hex, nice_ticks};
use crate::model::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

struct Cross {
    page: usize,
    visual: u32,
    field: FieldRef,
    value: String,
}

struct Doc {
    p: Project,
    path: Option<PathBuf>,
    modified: bool,
    undo: Vec<String>,
    redo: Vec<String>,
    committed: String,
    cross: Option<Cross>,
}

impl Doc {
    fn with(p: Project, path: Option<PathBuf>) -> Doc {
        let committed = p.design_json();
        Doc { p, path, modified: false, undo: vec![], redo: vec![], committed, cross: None }
    }

    /// Record a change for undo (called after every changing command).
    fn commit(&mut self) {
        let now = self.p.design_json();
        if now != self.committed {
            self.undo.push(std::mem::replace(&mut self.committed, now));
            if self.undo.len() > 100 {
                self.undo.remove(0);
            }
            self.redo.clear();
            self.modified = true;
        }
    }

    fn page(&self, a: &Value) -> Result<usize, String> {
        let i = a["page"].as_u64().or_else(|| a["index"].as_u64()).unwrap_or(0) as usize;
        if i < self.p.pages.len() { Ok(i) } else { Err(format!("No page {i}")) }
    }

    fn visual_mut(&mut self, page: usize, id: u32) -> Result<&mut Visual, String> {
        self.p.pages[page].visuals.iter_mut().find(|v| v.id == id).ok_or_else(|| format!("No visual {id}"))
    }

    fn filters_for(&self, page: usize, v: &Visual) -> Vec<Filter> {
        let mut f = vec![];
        if v.kind == VisualKind::Slicer {
            return f;
        }
        for s in &self.p.pages[page].visuals {
            if s.kind == VisualKind::Slicer && s.id != v.id && !s.slicer_sel.is_empty() {
                if let Some(c) = &s.category {
                    f.push(Filter { field: c.clone(), values: s.slicer_sel.iter().cloned().collect() });
                }
            }
        }
        if let Some(c) = &self.cross {
            if c.page == page && c.visual != v.id {
                f.push(Filter { field: c.field.clone(), values: std::iter::once(c.value.clone()).collect() });
            }
        }
        f
    }

    fn render(&self, eng: &Engine, page: usize, v: &Visual) -> Value {
        let d = eng.compute(v, &self.filters_for(page, v));
        let pal = format::palette(self.p.palette);
        let colors: Vec<String> = (0..8).map(|i| hex(pal[(i + v.color_offset) % 8])).collect();
        let selected = self.cross.as_ref().filter(|c| c.page == page && c.visual == v.id).and_then(|c| d.labels.iter().position(|l| *l == c.value));
        json!({
            "visual": v,
            "title": edit::auto_title(v),
            "title_hint": edit::title_hint(v),
            "colors": colors,
            "selected": selected,
            "uses": self.uses(v),
            "data": self.data_json(v, &d),
        })
    }

    /// Fields and measures the visual uses (ticks in the field list).
    fn uses(&self, v: &Visual) -> Value {
        let mut fields = vec![];
        for t in &self.p.tables {
            for c in &t.columns {
                if edit::is_field_used(v, &FieldRef::new(&t.name, &c.name)) {
                    fields.push(json!([t.name, c.name]));
                }
            }
        }
        let measures: Vec<&str> = self.p.measures.iter().filter(|m| edit::is_measure_used(v, m)).map(|m| m.name.as_str()).collect();
        json!({ "fields": fields, "measures": measures })
    }

    fn data_json(&self, v: &Visual, d: &VisualData) -> Value {
        let cur = &self.p.currency;
        let series: Vec<Value> = d
            .series
            .iter()
            .map(|s| {
                json!({
                    "name": s.name,
                    "fmt": s.fmt,
                    "values": s.values,
                    "text": s.values.iter().map(|x| x.map(|x| fmt_num(x, s.fmt, cur)).unwrap_or_default()).collect::<Vec<_>>(),
                })
            })
            .collect();
        let mut out = json!({
            "labels": d.labels,
            "series": series,
            "headers": d.headers,
            "rows": d.rows,
            "numeric_cols": d.numeric_cols,
            "choices": d.choices,
            "error": d.error.as_ref().map(|e| if v.note.is_empty() { e.clone() } else { format!("{e}\n{}", v.note) }),
            "total_rows": d.total_rows,
        });
        if matches!(v.kind, VisualKind::ColumnChart | VisualKind::BarChart | VisualKind::LineChart | VisualKind::AreaChart) && !d.series.is_empty() {
            let (mut lo, mut hi) = (0.0f64, f64::MIN);
            for s in &d.series {
                for x in s.values.iter().flatten() {
                    lo = lo.min(*x);
                    hi = hi.max(*x);
                }
            }
            if hi == f64::MIN || hi <= lo {
                hi = lo + 1.0;
            }
            let horizontal = v.kind == VisualKind::BarChart;
            let (tlo, thi, step) = nice_ticks(lo, hi, if horizontal { 4 } else { 5 });
            let fmt0 = d.series[0].fmt;
            let mut ticks = vec![];
            let mut t = tlo;
            while t <= thi + step * 0.001 {
                ticks.push(json!({ "value": t, "label": axis_fmt(t, fmt0, cur) }));
                t += step;
            }
            out["axis"] = json!({ "min": tlo, "max": thi, "ticks": ticks });
        }
        if v.kind == VisualKind::Card {
            let s0 = d.series.first();
            out["card"] = json!({
                "text": s0.and_then(|s| s.values.first().copied().flatten().map(|x| fmt_num(x, s.fmt, cur))).unwrap_or_else(|| "(blank)".into()),
                "label": s0.map(|s| s.name.clone()).unwrap_or_default(),
            });
        }
        out
    }

    fn info(&self) -> Value {
        let p = &self.p;
        json!({
            "name": p.name,
            "path": self.path.as_ref().map(|x| x.to_string_lossy().to_string()),
            "modified": self.modified,
            "can_undo": !self.undo.is_empty(),
            "can_redo": !self.redo.is_empty(),
            "pages": p.pages.iter().map(|pg| json!({ "name": pg.name, "visuals": pg.visuals.len() })).collect::<Vec<_>>(),
            "tables": p.tables.iter().map(|t| json!({
                "name": t.name,
                "rows": t.nrows(),
                "pos": [t.pos.0, t.pos.1],
                "columns": t.columns.iter().map(|c| json!({ "name": c.name, "numeric": c.is_num() })).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "measures": p.measures,
            "relationships": p.relationships,
            "dark_page": p.dark_page,
            "palette": p.palette,
            "currency": p.currency,
            "cross": self.cross.as_ref().map(|c| json!({ "page": c.page, "visual": c.visual, "value": c.value })),
        })
    }
}

static DOC: Mutex<Option<Doc>> = Mutex::new(None);

fn s<'a>(a: &'a Value, k: &str) -> &'a str {
    a[k].as_str().unwrap_or("")
}

fn id(a: &Value) -> Result<u32, String> {
    a["id"].as_u64().map(|x| x as u32).ok_or_else(|| "id missing".to_string())
}

fn fmt_of(a: &Value) -> NumFmt {
    serde_json::from_value(a["fmt"].clone()).unwrap_or_default()
}

const AGGS: [&str; 6] = ["SUM", "AVG", "MIN", "MAX", "COUNT", "DISTINCTCOUNT"];

/// Fixed lists the front ends show (visual kinds, number formats, palettes, page size).
fn types() -> Value {
    json!({
        "kinds": VisualKind::ALL.iter().map(|k| {
            let (w, h) = k.default_size();
            json!({ "value": k, "label": k.label(), "w": w, "h": h })
        }).collect::<Vec<_>>(),
        "formats": NumFmt::ALL.iter().map(|f| json!({ "value": f, "label": f.label() })).collect::<Vec<_>>(),
        "palettes": format::PALETTE_NAMES.iter().enumerate().map(|(i, n)| json!({
            "name": n, "colors": format::palette(i).iter().map(|c| hex(*c)).collect::<Vec<_>>()
        })).collect::<Vec<_>>(),
        "page_size": [PAGE_W, PAGE_H],
        "aggregations": AGGS.iter().map(|a| {
            let agg = edit::agg_from_name(a).unwrap();
            json!({ "value": a, "label": edit::agg_label(agg).trim_end_matches(" of") })
        }).collect::<Vec<_>>(),
    })
}

fn theme(dark: bool) -> Value {
    let [bg, card, border, text, sub, grid] = format::page_theme(dark).map(hex);
    json!({ "bg": bg, "card": card, "border": border, "text": text, "sub": sub, "grid": grid })
}

fn run(cmd: &str, a: &Value) -> Result<Value, String> {
    let mut guard = DOC.lock().map_err(|_| "core lock poisoned".to_string())?;
    let doc = guard.get_or_insert_with(|| Doc::with(crate::data::sample_project(), None));
    let out = match cmd {
        "version" => return Ok(json!({ "version": env!("CARGO_PKG_VERSION") })),
        "types" => return Ok(types()),
        "info" => return Ok(doc.info()),
        "theme" => return Ok(theme(a["dark"].as_bool().unwrap_or(doc.p.dark_page))),
        "format_number" => return Ok(json!(fmt_num(a["value"].as_f64().unwrap_or(f64::NAN), fmt_of(a), &doc.p.currency))),

        // ---------------------------------------------------------------- files
        "new" => {
            *doc = Doc::with(Project::empty(), None);
            return Ok(doc.info());
        }
        "sample" => {
            *doc = Doc::with(crate::data::sample_project(), None);
            return Ok(doc.info());
        }
        "open" => {
            let path = PathBuf::from(s(a, "path"));
            let text = std::fs::read_to_string(&path).map_err(|e| format!("Could not open the file: {e}"))?;
            let p: Project = serde_json::from_str(&text).map_err(|e| format!("Could not open the file: {e}"))?;
            *doc = Doc::with(p, Some(path));
            return Ok(doc.info());
        }
        "save" => {
            let path = match s(a, "path") {
                "" => doc.path.clone().ok_or("No file name yet")?,
                p => PathBuf::from(p),
            };
            if let Some(n) = path.file_stem() {
                doc.p.name = n.to_string_lossy().to_string();
            }
            let bytes = serde_json::to_vec(&doc.p).map_err(|e| e.to_string())?;
            std::fs::write(&path, bytes).map_err(|e| format!("Could not save: {e}"))?;
            doc.committed = doc.p.design_json();
            doc.path = Some(path);
            doc.modified = false;
            return Ok(doc.info());
        }
        "import_csv" => {
            let mut added = vec![];
            for p in a["paths"].as_array().cloned().unwrap_or_default() {
                let p = p.as_str().unwrap_or("");
                let name = edit::add_csv(&mut doc.p, Path::new(p)).map_err(|e| format!("{p}: {e}"))?;
                added.push(name);
            }
            doc.modified |= !added.is_empty();
            doc.commit();
            json!({ "added": added })
        }
        "import_pbix" => {
            let (first, message) = edit::import_layout(&mut doc.p, Path::new(s(a, "path")))?;
            json!({ "first": first, "message": message })
        }
        "undo" | "redo" => {
            let (from, to) = if cmd == "undo" { (&mut doc.undo, &mut doc.redo) } else { (&mut doc.redo, &mut doc.undo) };
            if let Some(state) = from.pop() {
                to.push(std::mem::replace(&mut doc.committed, state.clone()));
                doc.p.restore_design(&state);
                doc.cross = None;
                doc.modified = true;
            }
            return Ok(doc.info());
        }

        // ---------------------------------------------------------------- report
        "page" => {
            let page = doc.page(a)?;
            let eng = Engine::new(&doc.p);
            let pg = &doc.p.pages[page];
            return Ok(json!({
                "index": page,
                "name": pg.name,
                "dark": doc.p.dark_page,
                "theme": theme(doc.p.dark_page),
                "size": [PAGE_W, PAGE_H],
                "visuals": pg.visuals.iter().map(|v| doc.render(&eng, page, v)).collect::<Vec<_>>(),
            }));
        }
        "visual" => {
            let page = doc.page(a)?;
            let id = id(a)?;
            let v = doc.p.pages[page].visuals.iter().find(|v| v.id == id).ok_or("No such visual")?;
            let eng = Engine::new(&doc.p);
            return Ok(doc.render(&eng, page, v));
        }
        "page_add" => {
            let name = edit::new_page_name(&doc.p);
            doc.p.pages.push(Page { name, visuals: vec![] });
            json!({ "index": doc.p.pages.len() - 1 })
        }
        "page_duplicate" => {
            let page = doc.page(a)?;
            let mut pg = doc.p.pages[page].clone();
            pg.name = format!("{} (copy)", pg.name);
            for v in &mut pg.visuals {
                v.id = doc.p.new_id();
            }
            doc.p.pages.insert(page + 1, pg);
            json!({ "index": page + 1 })
        }
        "page_rename" => {
            let page = doc.page(a)?;
            let name = s(a, "name").trim();
            if name.is_empty() {
                return Err("The name is empty".into());
            }
            doc.p.pages[page].name = name.to_string();
            json!(null)
        }
        "page_remove" => {
            let page = doc.page(a)?;
            if doc.p.pages.len() == 1 {
                return Err("A report needs at least one page".into());
            }
            doc.p.pages.remove(page);
            if doc.cross.as_ref().map(|c| c.page >= page).unwrap_or(false) {
                doc.cross = None;
            }
            json!(null)
        }
        "page_move" => {
            let page = doc.page(a)?;
            let to = (a["to"].as_u64().unwrap_or(0) as usize).min(doc.p.pages.len() - 1);
            let pg = doc.p.pages.remove(page);
            doc.p.pages.insert(to, pg);
            doc.cross = None;
            json!({ "index": to })
        }
        "visual_add" => {
            let page = doc.page(a)?;
            let kind: VisualKind = serde_json::from_value(a["kind"].clone()).map_err(|_| "Unknown visual kind")?;
            json!({ "id": edit::new_visual(&mut doc.p, page, kind) })
        }
        "visual_paste" => {
            let page = doc.page(a)?;
            let mut v: Visual = serde_json::from_value(a["visual"].clone()).map_err(|e| e.to_string())?;
            v.id = doc.p.new_id();
            v.x = (v.x + 24.0).min(PAGE_W - v.w);
            v.y = (v.y + 24.0).min(PAGE_H - v.h);
            let nid = v.id;
            doc.p.pages[page].visuals.push(v);
            json!({ "id": nid })
        }
        "visual_duplicate" => {
            let page = doc.page(a)?;
            json!({ "id": edit::duplicate_visual(&mut doc.p, page, id(a)?).ok_or("No such visual")? })
        }
        "visual_remove" => {
            let page = doc.page(a)?;
            let id = id(a)?;
            doc.p.pages[page].visuals.retain(|v| v.id != id);
            if doc.cross.as_ref().map(|c| c.visual == id).unwrap_or(false) {
                doc.cross = None;
            }
            json!(null)
        }
        "visual_update" => {
            let page = doc.page(a)?;
            let new: Visual = serde_json::from_value(a["visual"].clone()).map_err(|e| e.to_string())?;
            let v = doc.visual_mut(page, new.id)?;
            *v = new;
            json!(null)
        }
        "visual_move" => {
            let page = doc.page(a)?;
            let v = doc.visual_mut(page, id(a)?)?;
            if let Some(w) = a["w"].as_f64() {
                v.w = (w as f32).clamp(40.0, PAGE_W);
            }
            if let Some(h) = a["h"].as_f64() {
                v.h = (h as f32).clamp(24.0, PAGE_H);
            }
            if let Some(x) = a["x"].as_f64() {
                v.x = (x as f32).clamp(0.0, PAGE_W - v.w);
            }
            if let Some(y) = a["y"].as_f64() {
                v.y = (y as f32).clamp(0.0, PAGE_H - v.h);
            }
            json!(null)
        }
        "visual_order" => {
            let page = doc.page(a)?;
            let id = id(a)?;
            let list = &mut doc.p.pages[page].visuals;
            let i = list.iter().position(|v| v.id == id).ok_or("No such visual")?;
            let v = list.remove(i);
            if a["front"].as_bool().unwrap_or(true) { list.push(v) } else { list.insert(0, v) }
            json!(null)
        }
        "field_toggle" => {
            let page = doc.page(a)?;
            let f = FieldRef::new(s(a, "table"), s(a, "column"));
            let numeric = edit::is_numeric(&doc.p, &f);
            let vid = match a["id"].as_u64() {
                Some(i) => i as u32,
                None => edit::new_visual(&mut doc.p, page, VisualKind::ColumnChart),
            };
            edit::toggle_column(doc.visual_mut(page, vid)?, f, numeric);
            json!({ "id": vid })
        }
        "measure_toggle" => {
            let page = doc.page(a)?;
            let m = doc.p.measures.iter().find(|m| m.name == s(a, "name")).cloned().ok_or("No such measure")?;
            let vid = match a["id"].as_u64() {
                Some(i) => i as u32,
                None => edit::new_visual(&mut doc.p, page, VisualKind::Card),
            };
            edit::toggle_measure(doc.visual_mut(page, vid)?, &m);
            json!({ "id": vid })
        }
        "value_add" => {
            let page = doc.page(a)?;
            let vf = if !s(a, "measure").is_empty() {
                let m = doc.p.measures.iter().find(|m| m.name == s(a, "measure")).ok_or("No such measure")?;
                edit::value_from_measure(m)
            } else {
                let f = FieldRef::new(s(a, "table"), s(a, "column"));
                edit::value_from_column(&f, edit::is_numeric(&doc.p, &f))
            };
            let v = doc.visual_mut(page, id(a)?)?;
            if v.kind == VisualKind::Card {
                v.values = vec![vf];
            } else if !v.values.iter().any(|x| x.formula == vf.formula) {
                v.values.push(vf);
            }
            json!(null)
        }
        "value_remove" => {
            let page = doc.page(a)?;
            let i = a["value"].as_u64().unwrap_or(0) as usize;
            let v = doc.visual_mut(page, id(a)?)?;
            if i < v.values.len() {
                v.values.remove(i);
            }
            json!(null)
        }
        "value_agg" => {
            let page = doc.page(a)?;
            let i = a["value"].as_u64().unwrap_or(0) as usize;
            let agg = edit::agg_from_name(s(a, "agg")).ok_or("Unknown aggregation")?;
            let v = doc.visual_mut(page, id(a)?)?;
            if let Some(vf) = v.values.get_mut(i) {
                edit::set_agg(vf, agg);
            }
            json!(null)
        }
        "value_info" => {
            // aggregation of a value field and the choices for it (format pane)
            let f = s(a, "formula");
            return Ok(match edit::simple_agg(f) {
                Some((agg, table, col)) => {
                    let numeric = edit::is_numeric(&doc.p, &FieldRef::new(&table, &col));
                    json!({
                        "agg": agg.name(), "table": table, "column": col,
                        "options": edit::agg_options(numeric).iter().map(|x| json!({ "value": x.name(), "label": edit::agg_label(*x).trim_end_matches(" of") })).collect::<Vec<_>>(),
                    })
                }
                None => json!(null),
            });
        }
        "cross" => {
            // click on a category of a chart: filter the other visuals by it (again: off)
            let page = doc.page(a)?;
            let id = id(a)?;
            let Some(idx) = a["index"].as_u64() else {
                doc.cross = None;
                return Ok(json!(null));
            };
            let v = doc.p.pages[page].visuals.iter().find(|v| v.id == id).ok_or("No such visual")?;
            let field = v.category.clone().ok_or("This visual has no category")?;
            let d = Engine::new(&doc.p).compute(v, &doc.filters_for(page, v));
            let value = d.labels.get(idx as usize).cloned().ok_or("No such category")?;
            let same = doc.cross.as_ref().map(|c| c.page == page && c.visual == id && c.value == value).unwrap_or(false);
            doc.cross = if same { None } else { Some(Cross { page, visual: id, field, value }) };
            return Ok(json!(null));
        }
        "slicer_toggle" => {
            let page = doc.page(a)?;
            let value = s(a, "value").to_string();
            let only = a["only"].as_bool().unwrap_or(false);
            let v = doc.visual_mut(page, id(a)?)?;
            if only {
                v.slicer_sel = if v.slicer_sel == [value.clone()] { vec![] } else { vec![value] };
            } else if let Some(i) = v.slicer_sel.iter().position(|x| *x == value) {
                v.slicer_sel.remove(i);
            } else {
                v.slicer_sel.push(value);
            }
            json!(null)
        }
        "slicer_clear" => {
            let page = doc.page(a)?;
            doc.visual_mut(page, id(a)?)?.slicer_sel.clear();
            json!(null)
        }

        // ---------------------------------------------------------------- model
        "measure_check" => {
            let f = s(a, "formula");
            let eng = Engine::new(&doc.p);
            return Ok(match eng.eval_total(f) {
                Ok(v) => json!({ "ok": true, "value": v, "text": v.map(|x| fmt_num(x, fmt_of(a), &doc.p.currency)).unwrap_or_else(|| "(blank)".into()) }),
                Err(e) => json!({ "ok": false, "error": e }),
            });
        }
        "measure_save" => {
            let name = s(a, "name").trim().to_string();
            let formula = s(a, "formula").trim().to_string();
            if name.is_empty() {
                return Err("The measure needs a name".into());
            }
            Engine::new(&doc.p).eval_total(&formula)?;
            let editing = a["index"].as_u64().map(|i| i as usize);
            if doc.p.measures.iter().enumerate().any(|(i, m)| m.name == name && Some(i) != editing) {
                return Err(format!("There is already a measure called '{name}'"));
            }
            let m = Measure { name: name.clone(), formula, fmt: fmt_of(a) };
            match editing {
                Some(i) if i < doc.p.measures.len() => {
                    let old = std::mem::replace(&mut doc.p.measures[i], m.clone());
                    // visuals that use the measure follow its new name and format
                    let (of, nf) = (format!("[{}]", old.name), format!("[{}]", m.name));
                    for pg in &mut doc.p.pages {
                        for v in &mut pg.visuals {
                            for vf in &mut v.values {
                                if vf.formula == of {
                                    vf.formula = nf.clone();
                                    if vf.label == old.name {
                                        vf.label = m.name.clone();
                                    }
                                    vf.fmt = m.fmt;
                                }
                            }
                        }
                    }
                }
                _ => doc.p.measures.push(m),
            }
            json!(null)
        }
        "measure_remove" => {
            let i = a["index"].as_u64().unwrap_or(u64::MAX) as usize;
            if i >= doc.p.measures.len() {
                return Err("No such measure".into());
            }
            doc.p.measures.remove(i);
            json!(null)
        }
        "relationship_add" => {
            let r = Relationship {
                from_table: s(a, "from_table").into(),
                from_col: s(a, "from_col").into(),
                to_table: s(a, "to_table").into(),
                to_col: s(a, "to_col").into(),
            };
            let ok = |t: &str, c: &str| doc.p.table(t).and_then(|t| t.col(c)).is_some();
            if !ok(&r.from_table, &r.from_col) || !ok(&r.to_table, &r.to_col) {
                return Err("Pick a table and a column on both sides".into());
            }
            if r.from_table == r.to_table {
                return Err("A relationship links two different tables".into());
            }
            if doc.p.relationships.contains(&r) {
                return Err("That relationship already exists".into());
            }
            doc.p.relationships.push(r);
            json!(null)
        }
        "relationship_remove" => {
            let i = a["index"].as_u64().unwrap_or(u64::MAX) as usize;
            if i < doc.p.relationships.len() {
                doc.p.relationships.remove(i);
            }
            json!(null)
        }
        "table_rows" => {
            let t = doc.p.table(s(a, "table")).ok_or("No such table")?;
            let offset = a["offset"].as_u64().unwrap_or(0) as usize;
            let limit = a["limit"].as_u64().unwrap_or(500) as usize;
            let n = t.nrows();
            let rows: Vec<Vec<String>> = (offset.min(n)..(offset + limit).min(n)).map(|r| t.columns.iter().map(|c| c.key(r)).collect()).collect();
            return Ok(json!({
                "columns": t.columns.iter().map(|c| json!({ "name": c.name, "numeric": c.is_num() })).collect::<Vec<_>>(),
                "rows": rows,
                "total": n,
                "offset": offset,
            }));
        }
        "table_move" => {
            let name = s(a, "table").to_string();
            let t = doc.p.tables.iter_mut().find(|t| t.name == name).ok_or("No such table")?;
            t.pos = (a["x"].as_f64().unwrap_or(0.0).max(0.0) as f32, a["y"].as_f64().unwrap_or(0.0).max(0.0) as f32);
            json!(null)
        }
        "table_remove" => {
            let name = s(a, "table").to_string();
            doc.p.tables.retain(|t| t.name != name);
            doc.p.relationships.retain(|r| r.from_table != name && r.to_table != name);
            doc.cross = None;
            doc.modified = true;
            json!(null)
        }
        "settings" => {
            if let Some(d) = a["dark_page"].as_bool() {
                doc.p.dark_page = d;
            }
            if let Some(p) = a["palette"].as_u64() {
                doc.p.palette = p as usize % format::PALETTE_NAMES.len();
            }
            if let Some(c) = a["currency"].as_str() {
                doc.p.currency = c.to_string();
            }
            json!(null)
        }
        other => return Err(format!("Unknown command '{other}'")),
    };
    doc.commit();
    Ok(out)
}

/// Handle one JSON request; always answers with `{"ok":…}` JSON.
pub fn call(request: &str) -> String {
    let reply = match serde_json::from_str::<Value>(request) {
        Ok(a) => {
            let cmd = a["cmd"].as_str().unwrap_or("").to_string();
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&cmd, &a))) {
                Ok(Ok(data)) => json!({ "ok": true, "data": data }),
                Ok(Err(e)) => json!({ "ok": false, "error": e }),
                Err(_) => json!({ "ok": false, "error": format!("internal error in '{cmd}'") }),
            }
        }
        Err(e) => json!({ "ok": false, "error": format!("bad request: {e}") }),
    };
    reply.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(req: Value) -> Value {
        let r: Value = serde_json::from_str(&call(&req.to_string())).unwrap();
        assert_eq!(r["ok"], true, "{req} → {r}");
        r["data"].clone()
    }

    #[test]
    fn report_round_trip() {
        ok(json!({ "cmd": "sample" }));
        let info = ok(json!({ "cmd": "info" }));
        assert!(info["tables"].as_array().unwrap().len() >= 3);
        let page = ok(json!({ "cmd": "page", "index": 0 }));
        let visuals = page["visuals"].as_array().unwrap();
        assert!(!visuals.is_empty());
        assert!(visuals.iter().any(|v| v["data"]["axis"].is_object()));

        let id = ok(json!({ "cmd": "visual_add", "page": 0, "kind": "Card" }))["id"].as_u64().unwrap();
        let t = info["tables"][0]["name"].as_str().unwrap().to_string();
        let col = info["tables"][0]["columns"].as_array().unwrap().iter().find(|c| c["numeric"] == true).unwrap()["name"].as_str().unwrap().to_string();
        ok(json!({ "cmd": "field_toggle", "page": 0, "id": id, "table": t, "column": col }));
        let v = ok(json!({ "cmd": "visual", "page": 0, "id": id }));
        assert!(!v["data"]["card"]["text"].as_str().unwrap().is_empty());
        assert_eq!(ok(json!({ "cmd": "info" }))["can_undo"], true);
        ok(json!({ "cmd": "undo" }));
        ok(json!({ "cmd": "undo" }));
        let r: Value = serde_json::from_str(&call(&json!({ "cmd": "visual", "page": 0, "id": id }).to_string())).unwrap();
        assert_eq!(r["ok"], false);
        ok(json!({ "cmd": "redo" }));

        let check = ok(json!({ "cmd": "measure_check", "formula": "1+1" }));
        assert_eq!(check["text"], "2");
        let bad = ok(json!({ "cmd": "measure_check", "formula": "SUM(" }));
        assert_eq!(bad["ok"], false);

        let dir = std::env::temp_dir().join(format!("datadive-test-{}.dive", std::process::id()));
        ok(json!({ "cmd": "save", "path": dir.to_string_lossy() }));
        ok(json!({ "cmd": "new" }));
        let back = ok(json!({ "cmd": "open", "path": dir.to_string_lossy() }));
        assert_eq!(back["modified"], false);
        assert!(back["tables"].as_array().unwrap().len() >= 3);
        let _ = std::fs::remove_file(dir);
    }
}
