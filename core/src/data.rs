//! Loading data (CSV) and the built-in sample project.

use crate::model::*;
use std::path::Path;

pub fn load_csv(path: &Path) -> Result<Table, String> {
    let raw = std::fs::read(path).map_err(|e| format!("Cannot read the file: {e}"))?;
    let text = String::from_utf8_lossy(&raw).trim_start_matches('\u{feff}').to_string();
    let first = text.lines().next().unwrap_or("");
    let delim = [b',', b';', b'\t', b'|']
        .into_iter()
        .max_by_key(|d| first.bytes().filter(|b| b == d).count())
        .unwrap_or(b',');
    let mut rdr = csv::ReaderBuilder::new().delimiter(delim).flexible(true).from_reader(text.as_bytes());
    let headers: Vec<String> = rdr.headers().map_err(|e| e.to_string())?.iter().map(|s| s.trim().to_string()).collect();
    if headers.is_empty() {
        return Err("The file has no header row".into());
    }
    let mut cols: Vec<Vec<String>> = vec![vec![]; headers.len()];
    for rec in rdr.records() {
        let rec = rec.map_err(|e| e.to_string())?;
        for (i, c) in cols.iter_mut().enumerate() {
            c.push(rec.get(i).unwrap_or("").trim().to_string());
        }
    }
    let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Table".into());
    let mut columns = vec![];
    let mut used: Vec<String> = vec![];
    for (i, vals) in cols.into_iter().enumerate() {
        let mut cname = if headers[i].is_empty() { format!("Column{}", i + 1) } else { headers[i].clone() };
        while used.contains(&cname) {
            cname.push('_');
        }
        used.push(cname.clone());
        let numeric = vals.iter().any(|v| !v.is_empty()) && vals.iter().all(|v| v.is_empty() || parse_num(v).is_some());
        let data = if numeric {
            ColData::Num(vals.iter().map(|v| parse_num(v).unwrap_or(f64::NAN)).collect())
        } else {
            ColData::Text(vals)
        };
        columns.push(Column { name: cname, data });
    }
    Ok(Table { name, columns, pos: (0.0, 0.0) })
}

fn parse_num(s: &str) -> Option<f64> {
    if let Ok(v) = s.parse::<f64>() {
        return v.is_finite().then_some(v);
    }
    // 1.234,56 (German style) or 1,234.56
    let t: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if t.is_empty() || !t.chars().all(|c| c.is_ascii_digit() || ".,-".contains(c)) {
        return None;
    }
    let (dot, comma) = (t.rfind('.'), t.rfind(','));
    let norm = match (dot, comma) {
        (Some(d), Some(c)) if c > d => t.replace('.', "").replace(',', "."),
        (Some(_), Some(_)) => t.replace(',', ""),
        (None, Some(_)) if t.matches(',').count() == 1 => t.replace(',', "."),
        _ => return None,
    };
    norm.parse::<f64>().ok().filter(|v| v.is_finite())
}

struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as f64) / ((1u64 << 31) as f64)
    }
}

fn text(name: &str, v: Vec<String>) -> Column {
    Column { name: name.into(), data: ColData::Text(v) }
}
fn num(name: &str, v: Vec<f64>) -> Column {
    Column { name: name.into(), data: ColData::Num(v) }
}

/// A small demo company so that a fresh start already shows something useful.
pub fn sample_project() -> Project {
    let products: [(&str, &str, f64, f64); 12] = [
        ("Trail Backpack", "Outdoor", 89.0, 0.52),
        ("Summit Tent", "Outdoor", 349.0, 0.61),
        ("Camp Stove", "Outdoor", 59.0, 0.55),
        ("Road Bike", "Cycling", 1190.0, 0.68),
        ("City Helmet", "Cycling", 69.0, 0.45),
        ("Pedal Set", "Cycling", 39.0, 0.40),
        ("Running Shoes", "Footwear", 129.0, 0.50),
        ("Hiking Boots", "Footwear", 169.0, 0.56),
        ("Wool Socks", "Footwear", 14.0, 0.38),
        ("Yoga Mat", "Fitness", 35.0, 0.42),
        ("Dumbbell Set", "Fitness", 119.0, 0.60),
        ("Smart Watch", "Fitness", 249.0, 0.66),
    ];
    let regions: [(&str, &str, &str, f64); 8] = [
        ("Germany", "Europe", "Central", 1.3),
        ("France", "Europe", "West", 1.1),
        ("Spain", "Europe", "South", 0.8),
        ("United States", "North America", "East", 1.9),
        ("Canada", "North America", "North", 0.7),
        ("Brazil", "South America", "South", 0.9),
        ("Japan", "Asia", "East", 1.2),
        ("Australia", "Oceania", "South", 0.6),
    ];
    let segments = ["Consumer", "Corporate", "Small Business"];

    let prod_tbl = Table {
        name: "Products".into(),
        columns: vec![
            num("ProductKey", (1..=products.len()).map(|i| i as f64).collect()),
            text("Product", products.iter().map(|p| p.0.to_string()).collect()),
            text("Category", products.iter().map(|p| p.1.to_string()).collect()),
            num("List Price", products.iter().map(|p| p.2).collect()),
        ],
        pos: (520.0, 40.0),
    };
    let reg_tbl = Table {
        name: "Regions".into(),
        columns: vec![
            num("RegionKey", (1..=regions.len()).map(|i| i as f64).collect()),
            text("Country", regions.iter().map(|p| p.0.to_string()).collect()),
            text("Continent", regions.iter().map(|p| p.1.to_string()).collect()),
            text("Zone", regions.iter().map(|p| p.2.to_string()).collect()),
        ],
        pos: (520.0, 250.0),
    };

    let mut rng = Lcg(42);
    let (mut month, mut year, mut pk, mut rk, mut seg, mut units, mut rev, mut cost) =
        (vec![], vec![], vec![], vec![], vec![], vec![], vec![], vec![]);
    for y in 2023..=2025 {
        for m in 1..=12 {
            let season = 1.0 + 0.35 * ((m as f64 - 6.0) / 6.0 * std::f64::consts::PI / 2.0).cos().max(-0.5);
            let growth = 1.0 + 0.18 * ((y - 2023) as f64) + 0.01 * m as f64;
            for (pi, p) in products.iter().enumerate() {
                for (ri, r) in regions.iter().enumerate() {
                    if rng.next() < 0.18 {
                        continue;
                    }
                    let base = (3.0 + 40.0 * rng.next()) * season * growth * r.3 * (350.0 / (p.2 + 150.0));
                    let u = base.round().max(1.0);
                    let price = p.2 * (0.92 + 0.12 * rng.next());
                    month.push(format!("{y}-{m:02}"));
                    year.push(y as f64);
                    pk.push((pi + 1) as f64);
                    rk.push((ri + 1) as f64);
                    seg.push(segments[(rng.next() * 3.0) as usize % 3].to_string());
                    units.push(u);
                    rev.push((u * price * 100.0).round() / 100.0);
                    cost.push((u * p.2 * (1.0 - p.3) * (0.95 + 0.1 * rng.next()) * 100.0).round() / 100.0);
                }
            }
        }
    }
    let sales = Table {
        name: "Sales".into(),
        columns: vec![
            text("Month", month),
            num("Year", year),
            num("ProductKey", pk),
            num("RegionKey", rk),
            text("Segment", seg),
            num("Units", units),
            num("Revenue", rev),
            num("Cost", cost),
        ],
        pos: (80.0, 110.0),
    };

    let mut p = Project::empty();
    p.name = "Sample sales".into();
    p.tables = vec![sales, prod_tbl, reg_tbl];
    p.relationships = vec![
        Relationship { from_table: "Sales".into(), from_col: "ProductKey".into(), to_table: "Products".into(), to_col: "ProductKey".into() },
        Relationship { from_table: "Sales".into(), from_col: "RegionKey".into(), to_table: "Regions".into(), to_col: "RegionKey".into() },
    ];
    let m = |n: &str, f: &str, fmt| Measure { name: n.into(), formula: f.into(), fmt };
    p.measures = vec![
        m("Total Revenue", "SUM(Sales[Revenue])", NumFmt::Currency),
        m("Total Cost", "SUM(Sales[Cost])", NumFmt::Currency),
        m("Profit", "[Total Revenue] - [Total Cost]", NumFmt::Currency),
        m("Margin %", "DIVIDE([Profit], [Total Revenue])", NumFmt::Percent),
        m("Units Sold", "SUM(Sales[Units])", NumFmt::Integer),
        m("Avg Price", "DIVIDE([Total Revenue], [Units Sold])", NumFmt::Currency),
    ];

    let vf = |name: &str, p: &Project| {
        let ms = p.measures.iter().find(|m| m.name == name).unwrap();
        ValueField { formula: format!("[{}]", ms.name), label: ms.name.clone(), fmt: ms.fmt }
    };
    let fr = FieldRef::new;

    // ---- Page 1: Overview
    let mut vis: Vec<Visual> = vec![];
    let mut id = 1;
    let mut add = |kind: VisualKind, x: f32, y: f32, w: f32, h: f32, f: &mut dyn FnMut(&mut Visual)| {
        let mut v = Visual::new(id, kind, x, y);
        v.w = w;
        v.h = h;
        id += 1;
        f(&mut v);
        vis.push(v);
    };
    add(VisualKind::TextBox, 24.0, 14.0, 520.0, 56.0, &mut |v| v.text = "Sales overview".into());
    add(VisualKind::Slicer, 1056.0, 14.0, 200.0, 150.0, &mut |v| {
        v.category = Some(fr("Regions", "Continent"));
        v.title = "Continent".into();
        v.show_title = true;
    });
    add(VisualKind::Card, 24.0, 84.0, 232.0, 100.0, &mut |v| v.values = vec![vf("Total Revenue", &p)]);
    add(VisualKind::Card, 272.0, 84.0, 232.0, 100.0, &mut |v| v.values = vec![vf("Profit", &p)]);
    add(VisualKind::Card, 520.0, 84.0, 232.0, 100.0, &mut |v| v.values = vec![vf("Margin %", &p)]);
    add(VisualKind::Card, 768.0, 84.0, 272.0, 100.0, &mut |v| v.values = vec![vf("Units Sold", &p)]);
    add(VisualKind::LineChart, 24.0, 200.0, 560.0, 250.0, &mut |v| {
        v.title = "Revenue by month".into();
        v.category = Some(fr("Sales", "Month"));
        v.values = vec![vf("Total Revenue", &p), vf("Profit", &p)];
    });
    add(VisualKind::BarChart, 600.0, 200.0, 440.0, 250.0, &mut |v| {
        v.title = "Revenue by product".into();
        v.category = Some(fr("Products", "Product"));
        v.values = vec![vf("Total Revenue", &p)];
        v.sort_by_value = true;
        v.top_n = 6;
        v.labels = true;
    });
    add(VisualKind::Slicer, 1056.0, 180.0, 200.0, 150.0, &mut |v| {
        v.category = Some(fr("Sales", "Year"));
        v.title = "Year".into();
        v.show_title = true;
    });
    add(VisualKind::Donut, 1056.0, 346.0, 200.0, 190.0, &mut |v| {
        v.title = "By category".into();
        v.category = Some(fr("Products", "Category"));
        v.values = vec![vf("Total Revenue", &p)];
    });
    add(VisualKind::ColumnChart, 24.0, 466.0, 520.0, 238.0, &mut |v| {
        v.title = "Profit by country".into();
        v.category = Some(fr("Regions", "Country"));
        v.values = vec![vf("Profit", &p)];
        v.sort_by_value = true;
        v.color_offset = 2;
    });
    add(VisualKind::Table, 560.0, 466.0, 480.0, 238.0, &mut |v| {
        v.title = "Segments".into();
        v.columns = vec![fr("Sales", "Segment"), fr("Products", "Category")];
        v.values = vec![vf("Total Revenue", &p), vf("Margin %", &p)];
    });
    let overview = Page { name: "Overview".into(), visuals: vis };

    // ---- Page 2: Products
    let mut vis: Vec<Visual> = vec![];
    let mut id2 = 100;
    let mut add = |kind: VisualKind, x: f32, y: f32, w: f32, h: f32, f: &mut dyn FnMut(&mut Visual)| {
        let mut v = Visual::new(id2, kind, x, y);
        v.w = w;
        v.h = h;
        id2 += 1;
        f(&mut v);
        vis.push(v);
    };
    add(VisualKind::TextBox, 24.0, 14.0, 520.0, 56.0, &mut |v| v.text = "Products and regions".into());
    add(VisualKind::Slicer, 24.0, 84.0, 200.0, 250.0, &mut |v| {
        v.category = Some(fr("Products", "Category"));
        v.title = "Category".into();
        v.show_title = true;
    });
    add(VisualKind::AreaChart, 240.0, 84.0, 600.0, 250.0, &mut |v| {
        v.title = "Units sold by month".into();
        v.category = Some(fr("Sales", "Month"));
        v.values = vec![vf("Units Sold", &p)];
        v.color_offset = 1;
    });
    add(VisualKind::Donut, 856.0, 84.0, 400.0, 250.0, &mut |v| {
        v.title = "Revenue by segment".into();
        v.category = Some(fr("Sales", "Segment"));
        v.values = vec![vf("Total Revenue", &p)];
    });
    add(VisualKind::Table, 24.0, 350.0, 816.0, 354.0, &mut |v| {
        v.title = "Product performance".into();
        v.columns = vec![fr("Products", "Category"), fr("Products", "Product")];
        v.values = vec![vf("Units Sold", &p), vf("Total Revenue", &p), vf("Profit", &p), vf("Margin %", &p)];
        v.sort_by_value = true;
    });
    add(VisualKind::ColumnChart, 856.0, 350.0, 400.0, 354.0, &mut |v| {
        v.title = "Average price by category".into();
        v.category = Some(fr("Products", "Category"));
        v.values = vec![vf("Avg Price", &p)];
        v.labels = true;
        v.color_offset = 3;
    });
    let products_page = Page { name: "Products".into(), visuals: vis };

    p.pages = vec![overview, products_page];
    p.next_id = 200;
    p
}
