//! Import of the page layout of report files in the `.pbix` container format.
//!
//! Only the report layout (pages, chart types, positions, titles, text boxes) is read. The compressed
//! data model inside those files is not read, so imported visuals come in unbound, with the names of
//! the fields they used noted on them; the person then binds them to their own data.

use crate::model::*;
use serde_json::Value;
use std::io::Read;
use std::path::Path;

pub struct Imported {
    pub pages: Vec<Page>,
    pub skipped: usize,
    pub visuals: usize,
}

fn read(z: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Option<Value> {
    let mut f = z.by_name(name).ok()?;
    let mut s = String::new();
    f.read_to_string(&mut s).ok()?;
    serde_json::from_str(s.trim_start_matches('\u{feff}')).ok()
}

fn literal(v: Option<&Value>) -> Option<String> {
    let s = v?.as_str()?;
    Some(s.trim_matches('\'').to_string())
}

fn collect_text(v: &Value, out: &mut String) {
    match v {
        Value::Object(m) => {
            if let Some(Value::String(s)) = m.get("value") {
                if m.contains_key("textStyle") || m.len() <= 2 {
                    out.push_str(s);
                }
            }
            for (k, x) in m {
                if k != "value" {
                    collect_text(x, out);
                }
            }
        }
        Value::Array(a) => {
            for (i, x) in a.iter().enumerate() {
                if i > 0 && x.get("textRuns").is_some() {
                    out.push('\n');
                }
                collect_text(x, out);
            }
        }
        _ => {}
    }
}

fn collect_fields(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            if let (Some(Value::String(prop)), Some(ent)) =
                (m.get("Property"), v.pointer("/Expression/SourceRef/Entity").and_then(|e| e.as_str()))
            {
                let n = format!("{ent}.{prop}");
                if !out.contains(&n) {
                    out.push(n);
                }
            }
            for x in m.values() {
                collect_fields(x, out);
            }
        }
        Value::Array(a) => a.iter().for_each(|x| collect_fields(x, out)),
        _ => {}
    }
}

fn map_kind(t: &str) -> Option<(VisualKind, bool)> {
    // (kind, exact)
    use VisualKind::*;
    Some(match t {
        "barChart" | "clusteredBarChart" | "stackedBarChart" | "hundredPercentStackedBarChart" => (BarChart, true),
        "columnChart" | "clusteredColumnChart" | "stackedColumnChart" | "hundredPercentStackedColumnChart" => (ColumnChart, true),
        "lineChart" => (LineChart, true),
        "areaChart" | "stackedAreaChart" => (AreaChart, true),
        "donutChart" | "pieChart" => (Donut, true),
        "cardVisual" | "card" | "multiRowCard" | "kpi" => (Card, true),
        "tableEx" | "pivotTable" => (Table, true),
        "slicer" | "advancedSlicerVisual" => (Slicer, true),
        "textbox" => (TextBox, true),
        "lineStackedColumnComboChart" | "lineClusteredColumnComboChart" | "waterfallChart" | "ribbonChart" | "funnel" => (ColumnChart, false),
        "gauge" => (Card, false),
        "shape" | "image" | "pageNavigator" | "actionButton" | "bookmarkNavigator" => return None,
        _ => (ColumnChart, false),
    })
}

pub fn import(path: &Path, next_id: &mut u32) -> Result<Imported, String> {
    let f = std::fs::File::open(path).map_err(|e| format!("Cannot open the file: {e}"))?;
    let mut z = zip::ZipArchive::new(f).map_err(|_| "This is not a report container file".to_string())?;
    let order: Vec<String> = match read(&mut z, "Report/definition/pages/pages.json") {
        Some(v) => v
            .get("pageOrder")
            .and_then(|o| o.as_array())
            .map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect())
            .unwrap_or_default(),
        None => return Err("No readable report layout found in this file".into()),
    };
    let names: Vec<String> = (0..z.len()).filter_map(|i| z.by_index_raw(i).ok().and_then(|f| f.name().ok().map(|n| n.to_string()))).collect();
    let (mut pages, mut skipped, mut count) = (vec![], 0usize, 0usize);
    for pid in order {
        let Some(pj) = read(&mut z, &format!("Report/definition/pages/{pid}/page.json")) else { continue };
        let pw = pj.get("width").and_then(|x| x.as_f64()).unwrap_or(1280.0) as f32;
        let is_tooltip = pj.get("type").and_then(|t| t.as_str()) == Some("Tooltip") || pw < 800.0;
        if is_tooltip {
            skipped += 1;
            continue;
        }
        let k = PAGE_W / pw.max(1.0);
        let name = pj.get("displayName").and_then(|n| n.as_str()).unwrap_or("Page").to_string();
        let prefix = format!("Report/definition/pages/{pid}/visuals/");
        let mut vnames: Vec<&String> = names.iter().filter(|n| n.starts_with(&prefix) && n.ends_with("/visual.json")).collect();
        vnames.sort();
        let mut visuals: Vec<(f32, Visual)> = vec![];
        for vn in vnames {
            let Some(vj) = read(&mut z, vn) else { continue };
            let vtype = vj.pointer("/visual/visualType").and_then(|t| t.as_str()).unwrap_or("");
            let Some((kind, exact)) = map_kind(vtype) else {
                skipped += 1;
                continue;
            };
            let pos = vj.get("position");
            let g = |key: &str| pos.and_then(|p| p.get(key)).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32;
            let mut v = Visual::new(*next_id, kind, g("x") * k, g("y") * k);
            *next_id += 1;
            v.w = (g("width") * k).max(30.0);
            v.h = (g("height") * k).max(24.0);
            let z_order = g("z");
            if let Some(t) = literal(vj.pointer("/visual/visualContainerObjects/title/0/properties/text/expr/Literal/Value")) {
                v.title = t;
                v.show_title = true;
            }
            if kind == VisualKind::TextBox {
                let mut txt = String::new();
                if let Some(o) = vj.pointer("/visual/objects/general") {
                    collect_text(o, &mut txt);
                }
                v.text = if txt.trim().is_empty() { "Text".into() } else { txt.trim().to_string() };
            }
            let mut fields = vec![];
            if let Some(q) = vj.pointer("/visual/query") {
                collect_fields(q, &mut fields);
            }
            let mut note = String::new();
            if !exact {
                note.push_str(&format!("Original type: {vtype}. "));
            }
            if !fields.is_empty() {
                let shown: Vec<String> = fields.iter().take(5).cloned().collect();
                note.push_str(&format!("Fields used: {}{}", shown.join(", "), if fields.len() > 5 { ", …" } else { "" }));
            }
            v.note = note;
            visuals.push((z_order, v));
            count += 1;
        }
        visuals.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        pages.push(Page { name, visuals: visuals.into_iter().map(|(_, v)| v).collect() });
    }
    if pages.is_empty() {
        return Err("The file has no report pages that can be imported".into());
    }
    Ok(Imported { pages, skipped, visuals: count })
}

#[cfg(test)]
mod tests {
    #[test]
    fn imports_sample_layouts_when_present() {
        let dir = std::path::Path::new("C:/Users/Raphael/Downloads");
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut id = 1;
        for f in rd.flatten().filter(|f| f.path().extension().map(|e| e == "pbix").unwrap_or(false)) {
            let imp = super::import(&f.path(), &mut id).unwrap();
            assert!(!imp.pages.is_empty() && imp.visuals > 0, "{:?}", f.path());
            println!("{:?}: {} pages, {} visuals, {} skipped", f.file_name(), imp.pages.len(), imp.visuals, imp.skipped);
        }
    }
}
