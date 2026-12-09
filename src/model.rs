//! Core data structures of DataDive: tables, relationships, measures, report pages and visuals.

use serde::{Deserialize, Serialize};

pub const PAGE_W: f32 = 1280.0;
pub const PAGE_H: f32 = 720.0;

#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub enum ColData {
    /// Numbers; `NaN` means "empty".
    Num(Vec<f64>),
    Text(Vec<String>),
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Column {
    pub name: String,
    pub data: ColData,
}

impl Column {
    pub fn len(&self) -> usize {
        match &self.data {
            ColData::Num(v) => v.len(),
            ColData::Text(v) => v.len(),
        }
    }
    pub fn is_num(&self) -> bool {
        matches!(self.data, ColData::Num(_))
    }
    /// The cell as text (used for grouping, filtering and display).
    pub fn key(&self, r: usize) -> String {
        match &self.data {
            ColData::Num(v) => num_key(v.get(r).copied().unwrap_or(f64::NAN)),
            ColData::Text(v) => v.get(r).cloned().unwrap_or_default(),
        }
    }
    pub fn num(&self, r: usize) -> Option<f64> {
        match &self.data {
            ColData::Num(v) => v.get(r).copied().filter(|x| !x.is_nan()),
            ColData::Text(_) => None,
        }
    }
}

pub fn num_key(v: f64) -> String {
    if v.is_nan() {
        String::new()
    } else if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        format!("{}", v)
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Table {
    pub name: String,
    pub columns: Vec<Column>,
    /// Position of the table box in the model view.
    #[serde(default)]
    pub pos: (f32, f32),
}

impl Table {
    pub fn nrows(&self) -> usize {
        self.columns.first().map(|c| c.len()).unwrap_or(0)
    }
    pub fn col(&self, name: &str) -> Option<&Column> {
        self.columns.iter().find(|c| c.name == name)
    }
}

/// "many" side (`from`) points to the "one" side (`to`), e.g. Sales[ProductKey] -> Products[ProductKey].
#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Relationship {
    pub from_table: String,
    pub from_col: String,
    pub to_table: String,
    pub to_col: String,
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug, Default)]
pub enum NumFmt {
    #[default]
    Auto,
    Integer,
    Decimal,
    Percent,
    Currency,
}

impl NumFmt {
    pub const ALL: [NumFmt; 5] = [NumFmt::Auto, NumFmt::Integer, NumFmt::Decimal, NumFmt::Percent, NumFmt::Currency];
    pub fn label(self) -> &'static str {
        match self {
            NumFmt::Auto => "Automatic",
            NumFmt::Integer => "Whole number",
            NumFmt::Decimal => "Decimal",
            NumFmt::Percent => "Percent",
            NumFmt::Currency => "Currency",
        }
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Measure {
    pub name: String,
    pub formula: String,
    #[serde(default)]
    pub fmt: NumFmt,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, Hash, Debug)]
pub struct FieldRef {
    pub table: String,
    pub column: String,
}

impl FieldRef {
    pub fn new(t: &str, c: &str) -> Self {
        FieldRef { table: t.into(), column: c.into() }
    }
    pub fn label(&self) -> String {
        format!("{} / {}", self.table, self.column)
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct ValueField {
    pub formula: String,
    pub label: String,
    #[serde(default)]
    pub fmt: NumFmt,
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug)]
pub enum VisualKind {
    ColumnChart,
    BarChart,
    LineChart,
    AreaChart,
    Donut,
    Card,
    Table,
    Slicer,
    TextBox,
}

impl VisualKind {
    pub const ALL: [VisualKind; 9] = [
        VisualKind::ColumnChart,
        VisualKind::BarChart,
        VisualKind::LineChart,
        VisualKind::AreaChart,
        VisualKind::Donut,
        VisualKind::Card,
        VisualKind::Table,
        VisualKind::Slicer,
        VisualKind::TextBox,
    ];
    pub fn label(self) -> &'static str {
        match self {
            VisualKind::ColumnChart => "Column chart",
            VisualKind::BarChart => "Bar chart",
            VisualKind::LineChart => "Line chart",
            VisualKind::AreaChart => "Area chart",
            VisualKind::Donut => "Donut chart",
            VisualKind::Card => "Card",
            VisualKind::Table => "Table",
            VisualKind::Slicer => "Slicer",
            VisualKind::TextBox => "Text box",
        }
    }
    pub fn default_size(self) -> (f32, f32) {
        match self {
            VisualKind::Card => (200.0, 110.0),
            VisualKind::Slicer => (200.0, 220.0),
            VisualKind::TextBox => (360.0, 70.0),
            VisualKind::Table => (460.0, 280.0),
            VisualKind::Donut => (320.0, 280.0),
            _ => (420.0, 280.0),
        }
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Visual {
    pub id: u32,
    pub kind: VisualKind,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub title: String,
    pub show_title: bool,
    /// Category axis / legend / slicer field.
    pub category: Option<FieldRef>,
    pub values: Vec<ValueField>,
    /// Columns of a table visual.
    pub columns: Vec<FieldRef>,
    /// Text of a text box.
    pub text: String,
    pub sort_by_value: bool,
    pub sort_desc: bool,
    /// 0 = show all.
    pub top_n: u32,
    pub labels: bool,
    pub color_offset: usize,
    /// Fields an imported layout asked for but that are not in the model.
    #[serde(default)]
    pub note: String,
    pub slicer_sel: Vec<String>,
}

impl Visual {
    pub fn new(id: u32, kind: VisualKind, x: f32, y: f32) -> Self {
        let (w, h) = kind.default_size();
        Visual {
            id,
            kind,
            x,
            y,
            w,
            h,
            title: String::new(),
            show_title: !matches!(kind, VisualKind::TextBox | VisualKind::Slicer),
            category: None,
            values: vec![],
            columns: vec![],
            text: if kind == VisualKind::TextBox { "Text".into() } else { String::new() },
            sort_by_value: false,
            sort_desc: true,
            top_n: 0,
            labels: false,
            color_offset: 0,
            note: String::new(),
            slicer_sel: vec![],
        }
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Page {
    pub name: String,
    pub visuals: Vec<Visual>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Project {
    pub name: String,
    pub tables: Vec<Table>,
    pub relationships: Vec<Relationship>,
    pub measures: Vec<Measure>,
    pub pages: Vec<Page>,
    pub next_id: u32,
    pub dark_page: bool,
    pub palette: usize,
    pub currency: String,
}

impl Project {
    pub fn empty() -> Self {
        Project {
            name: "Untitled".into(),
            tables: vec![],
            relationships: vec![],
            measures: vec![],
            pages: vec![Page { name: "Page 1".into(), visuals: vec![] }],
            next_id: 1,
            dark_page: false,
            palette: 0,
            currency: "€".into(),
        }
    }
    pub fn table(&self, name: &str) -> Option<&Table> {
        self.tables.iter().find(|t| t.name == name)
    }
    pub fn new_id(&mut self) -> u32 {
        let i = self.next_id;
        self.next_id += 1;
        i
    }
    /// The part of the project that undo/redo covers (everything except the raw data).
    pub fn design_json(&self) -> String {
        serde_json::to_string(&(
            &self.pages,
            &self.measures,
            &self.relationships,
            self.dark_page,
            self.palette,
            &self.currency,
            self.tables.iter().map(|t| (&t.name, t.pos)).collect::<Vec<_>>(),
        ))
        .unwrap_or_default()
    }
}

pub type DesignSnapshot = (
    Vec<Page>,
    Vec<Measure>,
    Vec<Relationship>,
    bool,
    usize,
    String,
    Vec<(String, (f32, f32))>,
);

impl Project {
    pub fn restore_design(&mut self, json: &str) {
        if let Ok(s) = serde_json::from_str::<DesignSnapshot>(json) {
            self.pages = s.0;
            self.measures = s.1;
            self.relationships = s.2;
            self.dark_page = s.3;
            self.palette = s.4;
            self.currency = s.5;
            for (n, p) in s.6 {
                if let Some(t) = self.tables.iter_mut().find(|t| t.name == n) {
                    t.pos = p;
                }
            }
            if self.pages.is_empty() {
                self.pages.push(Page { name: "Page 1".into(), visuals: vec![] });
            }
        }
    }
}
