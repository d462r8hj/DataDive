//! Editing rules shared by every front end: what a click on a field does to a visual, automatic
//! titles, new tables (names, positions, relationships), importing a report layout.

use crate::engine::{self, Agg};
use crate::model::*;
use std::collections::HashSet;
use std::path::Path;

/// Table name as it has to appear in a formula.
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

/// Title that would be shown with an empty title field (hint text in the format pane).
pub fn title_hint(v: &Visual) -> String {
    auto_title(&Visual { title: String::new(), ..v.clone() })
}

pub fn is_numeric(p: &Project, f: &FieldRef) -> bool {
    p.table(&f.table).and_then(|t| t.col(&f.column)).map(|c| c.is_num()).unwrap_or(false)
}

pub fn is_field_used(v: &Visual, f: &FieldRef) -> bool {
    v.category.as_ref() == Some(f) || v.columns.contains(f) || {
        let q = format!("({}[{}])", quote(&f.table), f.column);
        v.values.iter().any(|x| x.formula.contains(&q))
    }
}

pub fn is_measure_used(v: &Visual, m: &Measure) -> bool {
    let f = value_from_measure(m).formula;
    v.values.iter().any(|x| x.formula == f)
}

/// Click on a column in the field list: add it to (or take it from) the visual.
pub fn toggle_column(v: &mut Visual, f: FieldRef, numeric: bool) {
    let used = is_field_used(v, &f);
    let vf = value_from_column(&f, numeric);
    match v.kind {
        VisualKind::TextBox => {}
        VisualKind::Slicer => {
            v.category = if used { None } else { Some(f) };
            v.slicer_sel.clear();
        }
        VisualKind::Card => v.values = if used { vec![] } else { vec![vf] },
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

pub fn toggle_measure(v: &mut Visual, m: &Measure) {
    let vf = value_from_measure(m);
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

/// `SUM(Table[Col])` and friends: (aggregation, table, column).
pub fn simple_agg(formula: &str) -> Option<(Agg, String, String)> {
    match engine::parse(formula).ok()? {
        engine::Expr::Agg { agg, table, col: Some(c) } if agg != Agg::CountRows => Some((agg, table, c)),
        _ => None,
    }
}

pub fn agg_label(a: Agg) -> &'static str {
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

pub fn agg_from_name(n: &str) -> Option<Agg> {
    [Agg::Sum, Agg::Avg, Agg::Min, Agg::Max, Agg::Count, Agg::DistinctCount].into_iter().find(|a| a.name().eq_ignore_ascii_case(n))
}

/// Aggregations offered for a column.
pub fn agg_options(numeric: bool) -> &'static [Agg] {
    if numeric { &[Agg::Sum, Agg::Avg, Agg::Min, Agg::Max, Agg::Count, Agg::DistinctCount] } else { &[Agg::Count, Agg::DistinctCount] }
}

/// Change the aggregation of a simple value field (`SUM(x)` → `AVG(x)`).
pub fn set_agg(vf: &mut ValueField, agg: Agg) {
    if let Some((_, table, col)) = simple_agg(&vf.formula) {
        vf.formula = format!("{}({}[{}])", agg.name(), quote(&table), col);
        vf.label = format!("{} {}", agg_label(agg), col);
    }
}

/// Where a new visual goes on a page: a little below and right of the last one.
pub fn new_visual(p: &mut Project, page: usize, kind: VisualKind) -> u32 {
    let id = p.new_id();
    let n = p.pages[page].visuals.len() as f32;
    let (w, h) = kind.default_size();
    let x = (40.0 + (n * 28.0) % 300.0).min(PAGE_W - w);
    let y = (90.0 + (n * 28.0) % 240.0).min(PAGE_H - h);
    p.pages[page].visuals.push(Visual::new(id, kind, x, y));
    id
}

pub fn duplicate_visual(p: &mut Project, page: usize, id: u32) -> Option<u32> {
    let mut v = p.pages[page].visuals.iter().find(|v| v.id == id)?.clone();
    v.id = p.new_id();
    v.x = (v.x + 24.0).min(PAGE_W - v.w);
    v.y = (v.y + 24.0).min(PAGE_H - v.h);
    let nid = v.id;
    p.pages[page].visuals.push(v);
    Some(nid)
}

/// Relationships for a new table, from columns with the same name where one side is unique.
pub fn auto_relationships(p: &mut Project, new_table: &str) {
    let Some(nt) = p.table(new_table).cloned() else { return };
    let mut add: Vec<Relationship> = vec![];
    for other in p.tables.iter().filter(|t| t.name != new_table) {
        for nc in &nt.columns {
            let Some(oc) = other.col(&nc.name) else { continue };
            if nc.is_num() != oc.is_num() {
                continue;
            }
            let uniq = |c: &Column| {
                let s: HashSet<String> = (0..c.len()).map(|r| c.key(r)).collect();
                s.len() == c.len() && c.len() > 0
            };
            let (nu, ou) = (uniq(nc), uniq(oc));
            let exists = p.relationships.iter().any(|r| {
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
    p.relationships.extend(add);
}

/// Load a CSV file as a new table (unique name, a free spot in the model view, relationships).
/// Returns the table's name.
pub fn add_csv(p: &mut Project, path: &Path) -> Result<String, String> {
    let mut t = crate::data::load_csv(path)?;
    let base = t.name.clone();
    let mut i = 2;
    while p.table(&t.name).is_some() {
        t.name = format!("{base} {i}");
        i += 1;
    }
    let n = p.tables.len() as f32;
    t.pos = (60.0 + 230.0 * (n % 3.0), 60.0 + 200.0 * (n / 3.0).floor());
    let name = t.name.clone();
    p.tables.push(t);
    auto_relationships(p, &name);
    Ok(name)
}

/// Add the pages of a `.pbix` report. Returns (index of the first new page, message).
pub fn import_layout(p: &mut Project, path: &Path) -> Result<(usize, String), String> {
    let mut next = p.next_id;
    let imp = crate::pbix::import(path, &mut next)?;
    p.next_id = next;
    let n = imp.pages.len();
    let first = p.pages.len();
    for mut pg in imp.pages {
        let mut name = pg.name.clone();
        let mut i = 2;
        while p.pages.iter().any(|x| x.name == name) {
            name = format!("{} ({i})", pg.name);
            i += 1;
        }
        pg.name = name;
        p.pages.push(pg);
    }
    Ok((
        first,
        format!(
            "Imported {} pages with {} visuals ({} helper pages/decorations skipped). The data inside that file is not read - pick fields for each visual from your own tables.",
            n, imp.visuals, imp.skipped
        ),
    ))
}

/// Unique page name ("Page 2", "Page 3" …).
pub fn new_page_name(p: &Project) -> String {
    let mut i = p.pages.len() + 1;
    loop {
        let name = format!("Page {i}");
        if !p.pages.iter().any(|x| x.name == name) {
            return name;
        }
        i += 1;
    }
}
