//! The calculation engine: a small formula language plus grouping/filtering over the tables.
//!
//! Formulas: `SUM(Sales[Revenue])`, `AVG`, `MIN`, `MAX`, `COUNT`, `DISTINCTCOUNT`, `COUNTROWS(Sales)`,
//! `[Other Measure]`, `+ - * /`, parentheses, numbers and `DIVIDE(a, b)`.

use crate::model::*;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Agg {
    Sum,
    Avg,
    Min,
    Max,
    Count,
    DistinctCount,
    CountRows,
}

impl Agg {
    pub fn name(self) -> &'static str {
        match self {
            Agg::Sum => "SUM",
            Agg::Avg => "AVG",
            Agg::Min => "MIN",
            Agg::Max => "MAX",
            Agg::Count => "COUNT",
            Agg::DistinctCount => "DISTINCTCOUNT",
            Agg::CountRows => "COUNTROWS",
        }
    }
}

#[derive(Debug)]
pub enum Expr {
    Num(f64),
    Measure(String),
    Agg { agg: Agg, table: String, col: Option<String> },
    Bin(Box<Expr>, char, Box<Expr>),
    Neg(Box<Expr>),
    Divide(Box<Expr>, Box<Expr>),
}

// ---------------------------------------------------------------- parser

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Ident(String),
    Quoted(String),
    Bracket(String),
    Op(char),
}

fn tokenize(s: &str) -> Result<Vec<Tok>, String> {
    let cs: Vec<char> = s.chars().collect();
    let mut i = 0;
    let mut out = vec![];
    while i < cs.len() {
        let c = cs[i];
        if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() || c == '.' {
            let st = i;
            while i < cs.len() && (cs[i].is_ascii_digit() || cs[i] == '.') {
                i += 1;
            }
            let t: String = cs[st..i].iter().collect();
            out.push(Tok::Num(t.parse().map_err(|_| format!("Bad number '{t}'"))?));
        } else if c.is_alphabetic() || c == '_' {
            let st = i;
            while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '_') {
                i += 1;
            }
            out.push(Tok::Ident(cs[st..i].iter().collect()));
        } else if c == '\'' || c == '[' {
            let close = if c == '\'' { '\'' } else { ']' };
            let st = i + 1;
            i += 1;
            while i < cs.len() && cs[i] != close {
                i += 1;
            }
            if i >= cs.len() {
                return Err(format!("Missing closing {close}"));
            }
            let t: String = cs[st..i].iter().collect();
            i += 1;
            out.push(if c == '\'' { Tok::Quoted(t) } else { Tok::Bracket(t) });
        } else if "+-*/(),".contains(c) {
            out.push(Tok::Op(c));
            i += 1;
        } else {
            return Err(format!("Unexpected character '{c}'"));
        }
    }
    Ok(out)
}

struct Parser {
    t: Vec<Tok>,
    i: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.t.get(self.i)
    }
    fn next(&mut self) -> Option<Tok> {
        let t = self.t.get(self.i).cloned();
        self.i += 1;
        t
    }
    fn op(&mut self, c: char) -> bool {
        if self.peek() == Some(&Tok::Op(c)) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn expr(&mut self) -> Result<Expr, String> {
        let mut l = self.term()?;
        loop {
            let c = if self.peek() == Some(&Tok::Op('+')) {
                '+'
            } else if self.peek() == Some(&Tok::Op('-')) {
                '-'
            } else {
                break;
            };
            self.i += 1;
            let r = self.term()?;
            l = Expr::Bin(Box::new(l), c, Box::new(r));
        }
        Ok(l)
    }
    fn term(&mut self) -> Result<Expr, String> {
        let mut l = self.unary()?;
        loop {
            let c = if self.peek() == Some(&Tok::Op('*')) {
                '*'
            } else if self.peek() == Some(&Tok::Op('/')) {
                '/'
            } else {
                break;
            };
            self.i += 1;
            let r = self.unary()?;
            l = Expr::Bin(Box::new(l), c, Box::new(r));
        }
        Ok(l)
    }
    fn unary(&mut self) -> Result<Expr, String> {
        if self.op('-') {
            return Ok(Expr::Neg(Box::new(self.unary()?)));
        }
        self.primary()
    }
    fn primary(&mut self) -> Result<Expr, String> {
        match self.next() {
            Some(Tok::Num(n)) => Ok(Expr::Num(n)),
            Some(Tok::Op('(')) => {
                let e = self.expr()?;
                if !self.op(')') {
                    return Err("Missing )".into());
                }
                Ok(e)
            }
            Some(Tok::Bracket(n)) => Ok(Expr::Measure(n)),
            Some(Tok::Ident(f)) => self.call(&f),
            Some(Tok::Quoted(q)) => Err(format!("'{q}' must be used inside a function such as SUM('{q}'[Column])")),
            Some(Tok::Op(c)) => Err(format!("Unexpected '{c}'")),
            None => Err("The formula ends too early".into()),
        }
    }
    fn table_name(&mut self) -> Result<String, String> {
        match self.next() {
            Some(Tok::Ident(n)) | Some(Tok::Quoted(n)) => Ok(n),
            _ => Err("Expected a table name".into()),
        }
    }
    fn call(&mut self, f: &str) -> Result<Expr, String> {
        if !self.op('(') {
            return Err(format!("Expected ( after {f}"));
        }
        let up = f.to_uppercase();
        let e = match up.as_str() {
            "DIVIDE" => {
                let a = self.expr()?;
                if !self.op(',') {
                    return Err("DIVIDE needs two values".into());
                }
                let b = self.expr()?;
                Expr::Divide(Box::new(a), Box::new(b))
            }
            "COUNTROWS" => Expr::Agg { agg: Agg::CountRows, table: self.table_name()?, col: None },
            "SUM" | "AVG" | "AVERAGE" | "MIN" | "MAX" | "COUNT" | "DISTINCTCOUNT" => {
                let agg = match up.as_str() {
                    "SUM" => Agg::Sum,
                    "AVG" | "AVERAGE" => Agg::Avg,
                    "MIN" => Agg::Min,
                    "MAX" => Agg::Max,
                    "COUNT" => Agg::Count,
                    _ => Agg::DistinctCount,
                };
                let table = self.table_name()?;
                match self.next() {
                    Some(Tok::Bracket(c)) => Expr::Agg { agg, table, col: Some(c) },
                    _ => return Err(format!("{up} needs a column like Table[Column]")),
                }
            }
            _ => return Err(format!("Unknown function {f}")),
        };
        if !self.op(')') {
            return Err("Missing )".into());
        }
        Ok(e)
    }
}

pub fn parse(src: &str) -> Result<Expr, String> {
    let t = tokenize(src)?;
    if t.is_empty() {
        return Err("The formula is empty".into());
    }
    let mut p = Parser { t, i: 0 };
    let e = p.expr()?;
    if p.i < p.t.len() {
        return Err("Unexpected text after the formula".into());
    }
    Ok(e)
}

// ---------------------------------------------------------------- evaluation

pub type Key = Vec<String>;

#[derive(Clone, Debug)]
pub struct Filter {
    pub field: FieldRef,
    pub values: HashSet<String>,
}

#[derive(Clone)]
enum Val {
    Scalar(f64),
    Grouped(HashMap<Key, f64>),
}

#[derive(Clone, Default)]
pub struct Series {
    pub name: String,
    pub values: Vec<Option<f64>>,
    pub fmt: NumFmt,
}

#[derive(Clone, Default)]
pub struct VisualData {
    pub keys: Vec<Key>,
    pub labels: Vec<String>,
    pub series: Vec<Series>,
    /// Table visual: header and rows (as text).
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub numeric_cols: Vec<bool>,
    /// Slicer: the choices.
    pub choices: Vec<String>,
    pub error: Option<String>,
    pub total_rows: usize,
}

pub struct Engine<'a> {
    pub p: &'a Project,
    keys_cache: RefCell<HashMap<(String, FieldRef), Option<Rc<Vec<String>>>>>,
    rowmap_cache: RefCell<HashMap<(String, String), Option<Rc<Vec<u32>>>>>,
    parsed: RefCell<HashMap<String, Result<Rc<Expr>, String>>>,
}

const NONE: u32 = u32::MAX;

impl<'a> Engine<'a> {
    pub fn new(p: &'a Project) -> Self {
        Engine { p, keys_cache: Default::default(), rowmap_cache: Default::default(), parsed: Default::default() }
    }

    fn parsed(&self, f: &str) -> Result<Rc<Expr>, String> {
        if let Some(r) = self.parsed.borrow().get(f) {
            return r.clone();
        }
        let r = parse(f).map(Rc::new);
        self.parsed.borrow_mut().insert(f.to_string(), r.clone());
        r
    }

    /// For each row of `from`, the matching row of `to` (following many-to-one relationships).
    fn rowmap(&self, from: &str, to: &str, depth: u8) -> Option<Rc<Vec<u32>>> {
        if from == to {
            return None;
        }
        let ck = (from.to_string(), to.to_string());
        if let Some(r) = self.rowmap_cache.borrow().get(&ck) {
            return r.clone();
        }
        let mut result: Option<Rc<Vec<u32>>> = None;
        let ft = self.p.table(from);
        for rel in self.p.relationships.iter().filter(|r| r.from_table == from) {
            let (Some(ft), Some(tt)) = (ft, self.p.table(&rel.to_table)) else { continue };
            let (Some(fc), Some(tc)) = (ft.col(&rel.from_col), tt.col(&rel.to_col)) else { continue };
            let mut index: HashMap<String, u32> = HashMap::new();
            for r in 0..tt.nrows() {
                index.entry(tc.key(r)).or_insert(r as u32);
            }
            let direct: Vec<u32> = (0..ft.nrows()).map(|r| index.get(&fc.key(r)).copied().unwrap_or(NONE)).collect();
            if rel.to_table == to {
                result = Some(Rc::new(direct));
                break;
            } else if depth < 3 {
                if let Some(next) = self.rowmap(&rel.to_table, to, depth + 1) {
                    let composed: Vec<u32> = direct
                        .iter()
                        .map(|&m| if m == NONE { NONE } else { next[m as usize] })
                        .collect();
                    result = Some(Rc::new(composed));
                    break;
                }
            }
        }
        self.rowmap_cache.borrow_mut().insert(ck, result.clone());
        result
    }

    /// Text of `field` for every row of `table`, following relationships; `None` if unreachable.
    fn column_keys(&self, table: &str, field: &FieldRef) -> Option<Rc<Vec<String>>> {
        let ck = (table.to_string(), field.clone());
        if let Some(r) = self.keys_cache.borrow().get(&ck) {
            return r.clone();
        }
        let res = (|| {
            let ft = self.p.table(&field.table)?;
            let col = ft.col(&field.column)?;
            if field.table == table {
                return Some(Rc::new((0..col.len()).map(|r| col.key(r)).collect::<Vec<_>>()));
            }
            let map = self.rowmap(table, &field.table, 0)?;
            Some(Rc::new(
                map.iter().map(|&m| if m == NONE { String::new() } else { col.key(m as usize) }).collect::<Vec<_>>(),
            ))
        })();
        self.keys_cache.borrow_mut().insert(ck, res.clone());
        res
    }

    fn aggregate(
        &self,
        agg: Agg,
        table: &str,
        col: Option<&str>,
        filters: &[Filter],
        group: &[FieldRef],
    ) -> Result<Val, String> {
        let t = self.p.table(table).ok_or_else(|| format!("Unknown table '{table}'"))?;
        let column = match col {
            Some(c) => Some(t.col(c).ok_or_else(|| format!("Unknown column {table}[{c}]"))?),
            None => None,
        };
        if let Some(c) = column {
            if matches!(agg, Agg::Sum | Agg::Avg | Agg::Min | Agg::Max) && !c.is_num() {
                return Err(format!("{}({table}[{}]) needs a number column", agg.name(), c.name));
            }
        }
        let n = t.nrows();
        let mut pass = vec![true; n];
        for f in filters {
            if let Some(keys) = self.column_keys(table, &f.field) {
                for r in 0..n {
                    if pass[r] && !f.values.contains(&keys[r]) {
                        pass[r] = false;
                    }
                }
            }
        }
        let gk: Vec<Option<Rc<Vec<String>>>> = group.iter().map(|g| self.column_keys(table, g)).collect();

        #[derive(Default)]
        struct Acc {
            sum: f64,
            n: f64,
            min: f64,
            max: f64,
            set: HashSet<String>,
        }
        let mut accs: HashMap<Key, Acc> = HashMap::new();
        for r in 0..n {
            if !pass[r] {
                continue;
            }
            let key: Key = gk.iter().map(|k| k.as_ref().map(|k| k[r].clone()).unwrap_or_default()).collect();
            let a = accs.entry(key).or_insert_with(|| Acc { min: f64::INFINITY, max: f64::NEG_INFINITY, ..Default::default() });
            match (agg, column) {
                (Agg::CountRows, _) => a.n += 1.0,
                (Agg::Count, Some(c)) => {
                    if !c.key(r).is_empty() {
                        a.n += 1.0
                    }
                }
                (Agg::DistinctCount, Some(c)) => {
                    let k = c.key(r);
                    if !k.is_empty() {
                        a.set.insert(k);
                    }
                }
                (_, Some(c)) => {
                    if let Some(v) = c.num(r) {
                        a.sum += v;
                        a.n += 1.0;
                        a.min = a.min.min(v);
                        a.max = a.max.max(v);
                    }
                }
                _ => {}
            }
        }
        let out = accs
            .into_iter()
            .filter_map(|(k, a)| {
                let v = match agg {
                    Agg::Sum => a.sum,
                    Agg::Avg => {
                        if a.n == 0.0 {
                            return None;
                        }
                        a.sum / a.n
                    }
                    Agg::Min => {
                        if a.n == 0.0 {
                            return None;
                        }
                        a.min
                    }
                    Agg::Max => {
                        if a.n == 0.0 {
                            return None;
                        }
                        a.max
                    }
                    Agg::Count | Agg::CountRows => a.n,
                    Agg::DistinctCount => a.set.len() as f64,
                };
                Some((k, v))
            })
            .collect();
        Ok(Val::Grouped(out))
    }

    fn eval(&self, e: &Expr, filters: &[Filter], group: &[FieldRef], depth: u8) -> Result<Val, String> {
        if depth > 8 {
            return Err("Measures refer to each other in a loop".into());
        }
        Ok(match e {
            Expr::Num(n) => Val::Scalar(*n),
            Expr::Measure(name) => {
                let m = self
                    .p
                    .measures
                    .iter()
                    .find(|m| &m.name == name)
                    .ok_or_else(|| format!("Unknown measure [{name}]"))?;
                let ex = self.parsed(&m.formula).map_err(|er| format!("[{name}]: {er}"))?;
                self.eval(&ex, filters, group, depth + 1)?
            }
            Expr::Agg { agg, table, col } => self.aggregate(*agg, table, col.as_deref(), filters, group)?,
            Expr::Neg(a) => map_val(self.eval(a, filters, group, depth)?, |x| -x),
            Expr::Bin(a, op, b) => {
                let (a, b) = (self.eval(a, filters, group, depth)?, self.eval(b, filters, group, depth)?);
                combine(a, b, *op)
            }
            Expr::Divide(a, b) => {
                let (a, b) = (self.eval(a, filters, group, depth)?, self.eval(b, filters, group, depth)?);
                combine(a, b, '/')
            }
        })
    }

    /// Evaluate one formula; the result has one number per group key.
    pub fn eval_formula(
        &self,
        formula: &str,
        filters: &[Filter],
        group: &[FieldRef],
    ) -> Result<HashMap<Key, f64>, String> {
        let ex = self.parsed(formula)?;
        Ok(match self.eval(&ex, filters, group, 0)? {
            Val::Grouped(m) => m,
            Val::Scalar(s) => {
                let mut m = HashMap::new();
                m.insert(group.iter().map(|_| String::new()).collect(), s);
                m
            }
        })
    }

    /// Value of the formula without grouping (for the measure editor preview).
    pub fn eval_total(&self, formula: &str) -> Result<Option<f64>, String> {
        let m = self.eval_formula(formula, &[], &[])?;
        Ok(m.values().next().copied())
    }

    pub fn distinct_values(&self, f: &FieldRef) -> Vec<String> {
        let Some(t) = self.p.table(&f.table) else { return vec![] };
        let Some(c) = t.col(&f.column) else { return vec![] };
        let set: BTreeSet<String> = (0..c.len()).map(|r| c.key(r)).filter(|s| !s.is_empty()).collect();
        let mut v: Vec<String> = set.into_iter().collect();
        sort_keys_natural(&mut v);
        v
    }

    pub fn compute(&self, v: &Visual, filters: &[Filter]) -> VisualData {
        let mut d = VisualData::default();
        match v.kind {
            VisualKind::TextBox => {}
            VisualKind::Slicer => {
                if let Some(f) = &v.category {
                    d.choices = self.distinct_values(f);
                } else {
                    d.error = Some("Choose a field for this slicer".into());
                }
            }
            VisualKind::Table => self.compute_table(v, filters, &mut d),
            VisualKind::Card => {
                if v.values.is_empty() {
                    d.error = Some("Add a value".into());
                    return d;
                }
                for vf in v.values.iter().take(1) {
                    match self.eval_formula(&vf.formula, filters, &[]) {
                        Ok(m) => d.series.push(Series {
                            name: vf.label.clone(),
                            values: vec![m.values().next().copied()],
                            fmt: vf.fmt,
                        }),
                        Err(e) => d.error = Some(e),
                    }
                }
            }
            _ => {
                if v.values.is_empty() || v.category.is_none() {
                    d.error = Some(if v.category.is_none() { "Add a category field" } else { "Add a value" }.into());
                    return d;
                }
                let group: Vec<FieldRef> = v.category.iter().cloned().collect();
                let mut all: Vec<HashMap<Key, f64>> = vec![];
                for vf in &v.values {
                    match self.eval_formula(&vf.formula, filters, &group) {
                        Ok(m) => all.push(m),
                        Err(e) => {
                            d.error = Some(e);
                            return d;
                        }
                    }
                }
                let mut keys: Vec<Key> = {
                    let set: BTreeSet<&Key> = all.iter().flat_map(|m| m.keys()).collect();
                    set.into_iter().cloned().collect()
                };
                keys.retain(|k| !k.iter().all(|p| p.is_empty()));
                sort_keys(&mut keys);
                if v.sort_by_value {
                    keys.sort_by(|a, b| {
                        let x = all[0].get(a).copied().unwrap_or(0.0);
                        let y = all[0].get(b).copied().unwrap_or(0.0);
                        let o = x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal);
                        if v.sort_desc { o.reverse() } else { o }
                    });
                }
                d.total_rows = keys.len();
                if v.top_n > 0 {
                    keys.truncate(v.top_n as usize);
                }
                d.labels = keys.iter().map(|k| k.join(" · ")).collect();
                for (i, vf) in v.values.iter().enumerate() {
                    d.series.push(Series {
                        name: vf.label.clone(),
                        values: keys.iter().map(|k| all[i].get(k).copied()).collect(),
                        fmt: vf.fmt,
                    });
                }
                d.keys = keys;
            }
        }
        d
    }

    fn compute_table(&self, v: &Visual, filters: &[Filter], d: &mut VisualData) {
        if v.columns.is_empty() && v.values.is_empty() {
            d.error = Some("Add columns".into());
            return;
        }
        d.headers = v.columns.iter().map(|c| c.column.clone()).chain(v.values.iter().map(|x| x.label.clone())).collect();
        d.numeric_cols = v
            .columns
            .iter()
            .map(|c| self.p.table(&c.table).and_then(|t| t.col(&c.column)).map(|c| c.is_num()).unwrap_or(false))
            .chain(v.values.iter().map(|_| true))
            .collect();
        if v.values.is_empty() {
            // Plain rows of the first column's table.
            let base = &v.columns[0].table;
            let Some(t) = self.p.table(base) else {
                d.error = Some(format!("Unknown table '{base}'"));
                return;
            };
            let n = t.nrows();
            let mut pass = vec![true; n];
            for f in filters {
                if let Some(keys) = self.column_keys(base, &f.field) {
                    for r in 0..n {
                        if pass[r] && !f.values.contains(&keys[r]) {
                            pass[r] = false;
                        }
                    }
                }
            }
            let cols: Vec<Option<Rc<Vec<String>>>> = v.columns.iter().map(|c| self.column_keys(base, c)).collect();
            for r in 0..n {
                if !pass[r] {
                    continue;
                }
                d.total_rows += 1;
                if d.rows.len() < 2000 {
                    d.rows.push(cols.iter().map(|c| c.as_ref().map(|c| c[r].clone()).unwrap_or_default()).collect());
                }
            }
            return;
        }
        let mut all = vec![];
        for vf in &v.values {
            match self.eval_formula(&vf.formula, filters, &v.columns) {
                Ok(m) => all.push(m),
                Err(e) => {
                    d.error = Some(e);
                    return;
                }
            }
        }
        let mut keys: Vec<Key> = {
            let set: BTreeSet<&Key> = all.iter().flat_map(|m| m.keys()).collect();
            set.into_iter().cloned().collect()
        };
        sort_keys(&mut keys);
        if v.sort_by_value {
            keys.sort_by(|a, b| {
                let x = all[0].get(a).copied().unwrap_or(0.0);
                let y = all[0].get(b).copied().unwrap_or(0.0);
                let o = x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal);
                if v.sort_desc { o.reverse() } else { o }
            });
        }
        d.total_rows = keys.len();
        if v.top_n > 0 {
            keys.truncate(v.top_n as usize);
        }
        for k in keys.iter().take(2000) {
            let mut row = k.clone();
            for (i, vf) in v.values.iter().enumerate() {
                row.push(all[i].get(k).map(|x| crate::charts::fmt_num(*x, vf.fmt, &self.p.currency)).unwrap_or_default());
            }
            d.rows.push(row);
        }
    }
}

fn map_val(v: Val, f: impl Fn(f64) -> f64) -> Val {
    match v {
        Val::Scalar(s) => Val::Scalar(f(s)),
        Val::Grouped(m) => Val::Grouped(m.into_iter().map(|(k, x)| (k, f(x))).collect()),
    }
}

fn apply(op: char, a: f64, b: f64) -> Option<f64> {
    match op {
        '+' => Some(a + b),
        '-' => Some(a - b),
        '*' => Some(a * b),
        _ => {
            if b == 0.0 {
                None
            } else {
                Some(a / b)
            }
        }
    }
}

fn combine(a: Val, b: Val, op: char) -> Val {
    match (a, b) {
        (Val::Scalar(x), Val::Scalar(y)) => Val::Scalar(apply(op, x, y).unwrap_or(f64::NAN)),
        (Val::Scalar(x), Val::Grouped(m)) => {
            Val::Grouped(m.into_iter().filter_map(|(k, y)| apply(op, x, y).map(|v| (k, v))).collect())
        }
        (Val::Grouped(m), Val::Scalar(y)) => {
            Val::Grouped(m.into_iter().filter_map(|(k, x)| apply(op, x, y).map(|v| (k, v))).collect())
        }
        (Val::Grouped(a), Val::Grouped(b)) => {
            let keys: BTreeSet<&Key> = a.keys().chain(b.keys()).collect();
            let mut out = HashMap::new();
            for k in keys {
                let x = a.get(k).copied();
                let y = b.get(k).copied();
                if op == '/' && (x.is_none() || y.is_none()) {
                    continue;
                }
                if let Some(v) = apply(op, x.unwrap_or(0.0), y.unwrap_or(0.0)) {
                    out.insert(k.clone(), v);
                }
            }
            Val::Grouped(out)
        }
    }
}

fn cmp_part(a: &str, b: &str) -> std::cmp::Ordering {
    match (a.parse::<f64>(), b.parse::<f64>()) {
        (Ok(x), Ok(y)) => x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal),
        _ => a.cmp(b),
    }
}

pub fn sort_keys(keys: &mut [Key]) {
    keys.sort_by(|a, b| {
        for (x, y) in a.iter().zip(b.iter()) {
            let o = cmp_part(x, y);
            if o != std::cmp::Ordering::Equal {
                return o;
            }
        }
        std::cmp::Ordering::Equal
    });
}

pub fn sort_keys_natural(keys: &mut [String]) {
    keys.sort_by(|a, b| cmp_part(a, b));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formulas_group_and_filter_across_tables() {
        let p = crate::data::sample_project();
        let e = Engine::new(&p);
        let total = e.eval_total("SUM(Sales[Revenue])").unwrap().unwrap();
        let by_cat = e.eval_formula("SUM(Sales[Revenue])", &[], &[FieldRef::new("Products", "Category")]).unwrap();
        assert_eq!(by_cat.len(), 4);
        let sum: f64 = by_cat.values().sum();
        assert!((sum - total).abs() < 1e-6 * total);
        // measure refs + division
        let margin = e.eval_total("[Margin %]").unwrap().unwrap();
        assert!(margin > 0.3 && margin < 0.8, "{margin}");
        // filter on a dimension table narrows the fact table
        let f = Filter { field: FieldRef::new("Regions", "Continent"), values: ["Europe".to_string()].into_iter().collect() };
        let eu = e.eval_formula("SUM(Sales[Revenue])", &[f], &[]).unwrap().values().next().copied().unwrap();
        assert!(eu < total && eu > 0.0);
        assert!(e.eval_total("SUM(Sales[Nope])").is_err());
        assert!(e.eval_total("1 +").is_err());
    }

    #[test]
    fn sample_project_has_three_tables() {
        assert_eq!(crate::data::sample_project().tables.len(), 3);
    }
}
