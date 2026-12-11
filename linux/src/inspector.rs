//! Right-hand inspector: page settings, visual settings (fields and format) and the field list.

use crate::core::{call, J};
use crate::win;
use adw::prelude::*;
use serde_json::{json, Value};
use std::cell::Cell;

pub struct Inspector {
    pub root: gtk::Box,
    tabs: adw::ViewStack,
    settings: gtk::Box,
    fields: gtk::Box,
    search: gtk::SearchEntry,
    building: Cell<bool>,
}

fn clear(b: &gtk::Box) {
    while let Some(c) = b.first_child() {
        b.remove(&c);
    }
}

fn group(title: &str) -> adw::PreferencesGroup {
    adw::PreferencesGroup::builder().title(title).build()
}

fn string_list(items: &[String]) -> gtk::StringList {
    let refs: Vec<&str> = items.iter().map(|s| s.as_str()).collect();
    gtk::StringList::new(&refs)
}

impl Inspector {
    pub fn new() -> Inspector {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.set_width_request(320);
        root.set_hexpand(false);
        root.add_css_class("background");
        let tabs = adw::ViewStack::new();
        let settings = gtk::Box::new(gtk::Orientation::Vertical, 18);
        for m in [&settings] {
            m.set_margin_top(12);
            m.set_margin_bottom(18);
            m.set_margin_start(12);
            m.set_margin_end(12);
        }
        let fields = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let search = gtk::SearchEntry::builder().placeholder_text("Search fields").margin_start(8).margin_end(8).margin_top(8).margin_bottom(4).build();
        let fields_page = gtk::Box::new(gtk::Orientation::Vertical, 0);
        fields_page.append(&search);
        fields_page.append(&gtk::ScrolledWindow::builder().child(&fields).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build());
        let hint = gtk::Label::builder().label("Click a field to add it to the selected visual or take it out.").wrap(true).max_width_chars(30).xalign(0.0).margin_start(10).margin_end(10).margin_top(6).margin_bottom(8).build();
        hint.add_css_class("dim-label");
        hint.add_css_class("caption");
        fields_page.append(&hint);
        tabs.add_titled_with_icon(&gtk::ScrolledWindow::builder().child(&settings).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build(), Some("settings"), "Format", "document-properties-symbolic");
        tabs.add_titled_with_icon(&fields_page, Some("fields"), "Fields", "view-list-symbolic");
        let switcher = adw::ViewSwitcher::builder().stack(&tabs).policy(adw::ViewSwitcherPolicy::Wide).margin_top(6).margin_bottom(6).margin_start(6).margin_end(6).build();
        root.append(&switcher);
        root.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        root.append(&tabs);
        Inspector { root, tabs, settings, fields, search, building: Cell::new(false) }
    }

    pub fn connect(&self) {
        self.search.connect_search_changed(|_| win().inspector.fill_fields());
    }

    pub fn show_fields(&self) {
        self.tabs.set_visible_child_name("fields");
    }

    pub fn refresh(&self) {
        self.building.set(true);
        clear(&self.settings);
        let w = win();
        match w.selected_visual() {
            Some(r) => self.visual_settings(&r),
            None => self.page_settings(),
        }
        self.fill_fields();
        self.building.set(false);
    }

    fn page_settings(&self) {
        let w = win();
        let st = w.state.borrow();
        let g = group("Page");
        let name = adw::EntryRow::builder().title("Name").text(st.page.s("name")).show_apply_button(true).build();
        name.connect_apply(|e| {
            let w = win();
            let i = w.state.borrow().page_index;
            w.run("page_rename", json!({ "index": i, "name": e.text().to_string() }));
        });
        g.add(&name);
        let dark = adw::SwitchRow::builder().title("Dark page").active(st.info.b("dark_page")).build();
        dark.connect_active_notify(|s| {
            if !win().inspector.building.get() {
                win().run("settings", json!({ "dark_page": s.is_active() }));
            }
        });
        g.add(&dark);
        let pals: Vec<String> = st.types.a("palettes").iter().map(|p| p.s("name")).collect();
        let pal = adw::ComboRow::builder().title("Colors").model(&string_list(&pals)).selected(st.info.n("palette") as u32).build();
        pal.connect_selected_notify(|c| {
            if !win().inspector.building.get() {
                win().run("settings", json!({ "palette": c.selected() }));
            }
        });
        g.add(&pal);
        let cur = adw::EntryRow::builder().title("Currency symbol").text(st.info.s("currency")).show_apply_button(true).build();
        cur.connect_apply(|e| {
            win().run("settings", json!({ "currency": e.text().to_string() }));
        });
        g.add(&cur);
        let pages = st.info.a("pages").len();
        drop(st);
        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        actions.set_margin_top(10);
        for (label, cmd) in [("Duplicate page", "page_duplicate"), ("Delete page", "page_remove")] {
            let b = gtk::Button::with_label(label);
            if cmd == "page_remove" {
                b.add_css_class("destructive-action");
                b.set_sensitive(pages > 1);
            }
            b.connect_clicked(move |_| {
                let w = win();
                let i = w.state.borrow().page_index;
                if let Some(d) = w.run(cmd, json!({ "index": i })) {
                    w.show_page(d.n("index") as usize);
                }
            });
            actions.append(&b);
        }
        g.add(&actions);
        self.settings.append(&g);

        let add = group("Add a visual");
        let grid = gtk::FlowBox::builder().max_children_per_line(3).min_children_per_line(3).selection_mode(gtk::SelectionMode::None).column_spacing(6).row_spacing(6).homogeneous(true).build();
        for k in w.state.borrow().types.a("kinds") {
            let b = gtk::Button::with_label(&k.s("label"));
            let kind = k.s("value");
            b.connect_clicked(move |_| win().add_visual(&kind));
            grid.append(&b);
        }
        add.add(&grid);
        self.settings.append(&add);
        let hint = gtk::Label::builder().label("Select a visual on the page to change its fields and format, or click a field to start a new chart.").wrap(true).max_width_chars(30).xalign(0.0).build();
        hint.add_css_class("dim-label");
        self.settings.append(&hint);
    }

    fn visual_settings(&self, r: &Value) {
        let w = win();
        let st = w.state.borrow();
        let v = r["visual"].clone();
        let kind = v.s("kind");
        let id = v["id"].clone();
        let g = group("Visual");
        let kinds = st.types.a("kinds");
        let labels: Vec<String> = kinds.iter().map(|k| k.s("label")).collect();
        let values: Vec<String> = kinds.iter().map(|k| k.s("value")).collect();
        let pos = values.iter().position(|k| *k == kind).unwrap_or(0);
        let ty = adw::ComboRow::builder().title("Type").model(&string_list(&labels)).selected(pos as u32).build();
        ty.connect_selected_notify(move |c| {
            if win().inspector.building.get() {
                return;
            }
            let k = values.get(c.selected() as usize).cloned().unwrap_or_default();
            win().update_visual(|v| v["kind"] = json!(k));
        });
        g.add(&ty);
        self.settings.append(&g);
        let tables = st.info.a("tables");
        let measures = st.info.a("measures");
        drop(st);

        match kind.as_str() {
            "TextBox" => {
                let g = group("Text");
                let tv = gtk::TextView::builder().wrap_mode(gtk::WrapMode::WordChar).height_request(90).top_margin(8).bottom_margin(8).left_margin(8).right_margin(8).build();
                tv.buffer().set_text(&v.s("text"));
                tv.add_css_class("card");
                g.add(&tv);
                let apply = gtk::Button::builder().label("Apply").halign(gtk::Align::Start).margin_top(6).build();
                apply.connect_clicked(move |_| {
                    let b = tv.buffer();
                    let t = b.text(&b.start_iter(), &b.end_iter(), false).to_string();
                    win().update_visual(|v| v["text"] = json!(t));
                });
                g.add(&apply);
                self.settings.append(&g);
            }
            "Slicer" => {
                let g = group("Field");
                g.add(&field_row("Field", &v["category"], &tables, |t, c| win().update_visual(|v| {
                    v["category"] = json!({ "table": t, "column": c });
                    v["slicer_sel"] = json!([]);
                })));
                if !v.a("slicer_sel").is_empty() {
                    let b = gtk::Button::builder().label("Clear selection").halign(gtk::Align::Start).margin_top(6).build();
                    let id = id.clone();
                    b.connect_clicked(move |_| {
                        win().on_page("slicer_clear", json!({ "id": id }));
                    });
                    g.add(&b);
                }
                self.settings.append(&g);
            }
            "Card" => {
                let g = group("Value");
                value_wells(&g, &v, &tables, &measures);
                self.settings.append(&g);
            }
            "Table" => {
                let g = group("Columns");
                for (i, f) in v.a("columns").iter().enumerate() {
                    let row = adw::ActionRow::builder().title(format!("{} / {}", f.s("table"), f.s("column"))).build();
                    row.add_suffix(&remove_button(move || win().update_visual(|v| {
                        if let Some(a) = v["columns"].as_array_mut() {
                            if i < a.len() {
                                a.remove(i);
                            }
                        }
                    })));
                    g.add(&row);
                }
                g.add(&field_row("Add column", &Value::Null, &tables, |t, c| win().update_visual(|v| {
                    let col = json!({ "table": t, "column": c });
                    if !v["columns"].is_array() {
                        v["columns"] = json!([]);
                    }
                    let a = v["columns"].as_array_mut().unwrap();
                    if !a.contains(&col) {
                        a.push(col);
                    }
                })));
                self.settings.append(&g);
                let g = group("Values");
                value_wells(&g, &v, &tables, &measures);
                self.settings.append(&g);
            }
            _ => {
                let g = group("Category");
                g.add(&field_row("Category", &v["category"], &tables, |t, c| win().update_visual(|v| v["category"] = json!({ "table": t, "column": c }))));
                self.settings.append(&g);
                let g = group("Values");
                value_wells(&g, &v, &tables, &measures);
                self.settings.append(&g);
            }
        }
        if !v.s("note").is_empty() {
            let l = gtk::Label::builder().label(format!("Imported layout: {}", v.s("note"))).wrap(true).max_width_chars(30).xalign(0.0).build();
            l.add_css_class("dim-label");
            l.add_css_class("caption");
            self.settings.append(&l);
        }
        if kind != "TextBox" {
            self.format(r, &v);
        }
        // position
        let g = group("Position");
        for (label, key) in [("X", "x"), ("Y", "y"), ("Width", "w"), ("Height", "h")] {
            let row = adw::SpinRow::with_range(0.0, 1280.0, 1.0);
            row.set_title(label);
            row.set_value(v.n(key));
            let id = id.clone();
            row.connect_value_notify(move |s| {
                if win().inspector.building.get() {
                    return;
                }
                let mut a = json!({ "id": id });
                a[key] = json!(s.value());
                win().on_page("visual_move", a);
            });
            g.add(&row);
        }
        self.settings.append(&g);
        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let dup = gtk::Button::with_label("Duplicate");
        dup.set_action_name(Some("win.duplicate"));
        let del = gtk::Button::with_label("Delete");
        del.add_css_class("destructive-action");
        del.set_action_name(Some("win.delete"));
        actions.append(&dup);
        actions.append(&del);
        self.settings.append(&actions);
    }

    fn format(&self, r: &Value, v: &Value) {
        let w = win();
        let kind = v.s("kind");
        let g = group("Format");
        let show = adw::SwitchRow::builder().title("Title").active(v.b("show_title")).build();
        show.connect_active_notify(|s| {
            if !win().inspector.building.get() {
                let on = s.is_active();
                win().update_visual(|v| v["show_title"] = json!(on));
            }
        });
        g.add(&show);
        if v.b("show_title") {
            let t = adw::EntryRow::builder().title(if v.s("title").is_empty() && !r.s("title_hint").is_empty() { format!("Title ({})", r.s("title_hint")) } else { "Title".to_string() }).text(v.s("title")).show_apply_button(true).build();
            t.connect_apply(|e| {
                let t = e.text().to_string();
                win().update_visual(|v| v["title"] = json!(t));
            });
            g.add(&t);
        }
        if ["ColumnChart", "BarChart", "LineChart", "AreaChart"].contains(&kind.as_str()) {
            let l = adw::SwitchRow::builder().title("Data labels").active(v.b("labels")).build();
            l.connect_active_notify(|s| {
                if !win().inspector.building.get() {
                    let on = s.is_active();
                    win().update_visual(|v| v["labels"] = json!(on));
                }
            });
            g.add(&l);
        }
        if !["Card", "Slicer", "TextBox"].contains(&kind.as_str()) {
            let sort = adw::SwitchRow::builder().title("Sort by first value").active(v.b("sort_by_value")).build();
            sort.connect_active_notify(|s| {
                if !win().inspector.building.get() {
                    let on = s.is_active();
                    win().update_visual(|v| v["sort_by_value"] = json!(on));
                }
            });
            g.add(&sort);
            if v.b("sort_by_value") {
                let order = adw::ComboRow::builder().title("Order").model(&gtk::StringList::new(&["Ascending", "Descending"])).selected(v.b("sort_desc") as u32).build();
                order.connect_selected_notify(|c| {
                    if !win().inspector.building.get() {
                        let d = c.selected() == 1;
                        win().update_visual(|v| v["sort_desc"] = json!(d));
                    }
                });
                g.add(&order);
            }
            let top = adw::SpinRow::with_range(0.0, 500.0, 1.0);
            top.set_title("Show top N");
            top.set_subtitle("0 shows all");
            top.set_value(v.n("top_n"));
            top.connect_value_notify(|s| {
                if !win().inspector.building.get() {
                    let n = s.value() as u64;
                    win().update_visual(|v| v["top_n"] = json!(n));
                }
            });
            g.add(&top);
        }
        let formats = w.state.borrow().types.a("formats");
        let flabels: Vec<String> = formats.iter().map(|f| f.s("label")).collect();
        let fvalues: Vec<String> = formats.iter().map(|f| f.s("value")).collect();
        for (i, vf) in v.a("values").iter().enumerate() {
            let pos = fvalues.iter().position(|f| *f == vf.s("fmt")).unwrap_or(0);
            let c = adw::ComboRow::builder().title(vf.s("label")).subtitle("Number format").model(&string_list(&flabels)).selected(pos as u32).build();
            let fvalues = fvalues.clone();
            c.connect_selected_notify(move |c| {
                if win().inspector.building.get() {
                    return;
                }
                let f = fvalues.get(c.selected() as usize).cloned().unwrap_or_default();
                win().update_visual(|v| v["values"][i]["fmt"] = json!(f));
            });
            g.add(&c);
        }
        if kind != "Table" {
            let st = w.state.borrow();
            let pal: Vec<String> = st.types.a("palettes").get(st.info.n("palette") as usize).map(|p| p.a("colors").iter().filter_map(|c| c.as_str().map(String::from)).collect()).unwrap_or_default();
            drop(st);
            let row = adw::ActionRow::builder().title("Color").build();
            let swatches = gtk::Box::new(gtk::Orientation::Horizontal, 3);
            swatches.set_valign(gtk::Align::Center);
            for (i, c) in pal.iter().enumerate() {
                let b = gtk::Button::new();
                b.set_size_request(20, 20);
                b.set_tooltip_text(Some(&format!("Color {}", i + 1)));
                b.update_property(&[gtk::accessible::Property::Label(&format!("Color {}", i + 1))]);
                let css = gtk::CssProvider::new();
                let selected = v.n("color_offset") as usize % 8 == i;
                css.load_from_string(&format!(
                    "button {{ background: {c}; min-width: 18px; min-height: 18px; padding: 0; border-radius: 4px; {} }}",
                    if selected { "outline: 2px solid currentColor; outline-offset: 1px;" } else { "" }
                ));
                #[allow(deprecated)]
                b.style_context().add_provider(&css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
                b.connect_clicked(move |_| win().update_visual(|v| v["color_offset"] = json!(i)));
                swatches.append(&b);
            }
            row.add_suffix(&swatches);
            g.add(&row);
        }
        self.settings.append(&g);
    }

    /// The field list: every table with its columns, then the measures. Ticks show what the
    /// selected visual uses; a click adds or removes it (or starts a new visual).
    pub fn fill_fields(&self) {
        clear(&self.fields);
        let w = win();
        let st = w.state.borrow();
        let q = self.search.text().to_lowercase();
        let render = st.selected.and_then(|id| st.page["visuals"].as_array().and_then(|a| a.iter().find(|r| r["visual"]["id"].as_u64() == Some(id)).cloned()));
        let used_fields: Vec<(String, String)> = render.as_ref().map(|r| r["uses"].a("fields").iter().map(|f| (f[0].as_str().unwrap_or("").to_string(), f[1].as_str().unwrap_or("").to_string())).collect()).unwrap_or_default();
        let used_measures: Vec<String> = render.as_ref().map(|r| r["uses"].a("measures").iter().filter_map(|m| m.as_str().map(String::from)).collect()).unwrap_or_default();
        let list = gtk::ListBox::new();
        list.add_css_class("navigation-sidebar");
        list.set_selection_mode(gtk::SelectionMode::None);
        for t in st.info.a("tables") {
            let tname = t.s("name");
            let cols: Vec<Value> = t.a("columns").into_iter().filter(|c| q.is_empty() || c.s("name").to_lowercase().contains(&q)).collect();
            if cols.is_empty() && !q.is_empty() {
                continue;
            }
            let exp = adw::ExpanderRow::builder().title(&tname).subtitle(format!("{} rows", t.n("rows") as u64)).expanded(true).build();
            for c in cols {
                let cname = c.s("name");
                let check = gtk::CheckButton::builder().active(used_fields.contains(&(tname.clone(), cname.clone()))).build();
                check.set_can_focus(false);
                check.set_can_target(false);
                let row = adw::ActionRow::builder().title(&cname).activatable(true).build();
                row.add_prefix(&check);
                let ty = gtk::Label::new(Some(if c.b("numeric") { "#" } else { "Aa" }));
                ty.add_css_class("dim-label");
                ty.set_tooltip_text(Some(if c.b("numeric") { "Number" } else { "Text" }));
                row.add_suffix(&ty);
                let (t2, c2) = (tname.clone(), cname.clone());
                row.connect_activated(move |_| {
                    let w = win();
                    let mut a = json!({ "table": t2, "column": c2 });
                    if let Some(id) = w.state.borrow().selected {
                        a["id"] = json!(id);
                    }
                    if let Some(d) = w.on_page("field_toggle", a) {
                        w.select(d["id"].as_u64());
                    }
                });
                exp.add_row(&row);
            }
            list.append(&exp);
        }
        let ms: Vec<Value> = st.info.a("measures").into_iter().filter(|m| q.is_empty() || m.s("name").to_lowercase().contains(&q)).collect();
        if !ms.is_empty() {
            let exp = adw::ExpanderRow::builder().title("Measures").expanded(true).build();
            for (i, m) in st.info.a("measures").iter().enumerate() {
                if !ms.iter().any(|x| x.s("name") == m.s("name")) {
                    continue;
                }
                let name = m.s("name");
                let check = gtk::CheckButton::builder().active(used_measures.contains(&name)).build();
                check.set_can_focus(false);
                check.set_can_target(false);
                let row = adw::ActionRow::builder().title(&name).subtitle(m.s("formula")).activatable(true).build();
                row.set_subtitle_lines(1);
                row.add_prefix(&check);
                let edit = gtk::Button::builder().icon_name("document-edit-symbolic").tooltip_text("Edit measure").valign(gtk::Align::Center).build();
                edit.add_css_class("flat");
                edit.connect_clicked(move |_| crate::datamodel::measure_dialog(Some(i)));
                row.add_suffix(&edit);
                let n2 = name.clone();
                row.connect_activated(move |_| {
                    let w = win();
                    let mut a = json!({ "name": n2 });
                    if let Some(id) = w.state.borrow().selected {
                        a["id"] = json!(id);
                    }
                    if let Some(d) = w.on_page("measure_toggle", a) {
                        w.select(d["id"].as_u64());
                    }
                });
                exp.add_row(&row);
            }
            list.append(&exp);
        }
        self.fields.append(&list);
    }
}

fn remove_button(f: impl Fn() + 'static) -> gtk::Button {
    let b = gtk::Button::builder().icon_name("window-close-symbolic").tooltip_text("Remove").valign(gtk::Align::Center).build();
    b.add_css_class("flat");
    b.add_css_class("circular");
    b.connect_clicked(move |_| f());
    b
}

/// A row with a menu button listing every table and its columns.
fn field_row(title: &str, current: &Value, tables: &[Value], pick: impl Fn(String, String) + Clone + 'static) -> adw::ActionRow {
    let label = if current.is_object() { format!("{} / {}", current.s("table"), current.s("column")) } else { "Choose field".into() };
    let row = adw::ActionRow::builder().title(title).build();
    let pop = gtk::Popover::new();
    let b = gtk::Box::new(gtk::Orientation::Vertical, 2);
    for t in tables {
        let h = gtk::Label::builder().label(t.s("name")).xalign(0.0).margin_top(6).build();
        h.add_css_class("heading");
        b.append(&h);
        for c in t.a("columns") {
            let btn = gtk::Button::builder().label(c.s("name")).build();
            btn.add_css_class("flat");
            if let Some(l) = btn.child().and_downcast::<gtk::Label>() {
                l.set_xalign(0.0);
            }
            let (tn, cn, pick, pop) = (t.s("name"), c.s("name"), pick.clone(), pop.clone());
            btn.connect_clicked(move |_| {
                pop.popdown();
                pick(tn.clone(), cn.clone());
            });
            b.append(&btn);
        }
    }
    pop.set_child(Some(&gtk::ScrolledWindow::builder().child(&b).max_content_height(420).propagate_natural_height(true).min_content_width(220).build()));
    let mb = gtk::MenuButton::builder().label(label).popover(&pop).valign(gtk::Align::Center).build();
    row.add_suffix(&mb);
    row
}

/// The values of a visual: aggregation (for column sums) or measure name, with a remove button,
/// then a menu to add a measure or a column.
fn value_wells(g: &adw::PreferencesGroup, v: &Value, tables: &[Value], measures: &[Value]) {
    let id = v["id"].clone();
    for (i, vf) in v.a("values").iter().enumerate() {
        let info = call("value_info", json!({ "formula": vf.s("formula") })).unwrap_or(Value::Null);
        let row;
        if info.is_null() {
            row = adw::ActionRow::builder().title(vf.s("label")).subtitle("Measure").build();
        } else {
            row = adw::ActionRow::builder().title(info.s("column")).subtitle(info.s("table")).build();
            let opts = info.a("options");
            let labels: Vec<String> = opts.iter().map(|o| o.s("label")).collect();
            let values: Vec<String> = opts.iter().map(|o| o.s("value")).collect();
            let dd = gtk::DropDown::new(Some(string_list(&labels)), gtk::Expression::NONE);
            dd.set_selected(values.iter().position(|x| *x == info.s("agg")).unwrap_or(0) as u32);
            dd.set_valign(gtk::Align::Center);
            let id = id.clone();
            dd.connect_selected_notify(move |d| {
                if win().inspector.building.get() {
                    return;
                }
                let a = values.get(d.selected() as usize).cloned().unwrap_or_default();
                win().on_page("value_agg", json!({ "id": id, "value": i, "agg": a }));
            });
            row.add_suffix(&dd);
        }
        let id2 = id.clone();
        row.add_suffix(&remove_button(move || {
            win().on_page("value_remove", json!({ "id": id2, "value": i }));
        }));
        g.add(&row);
    }
    let pop = gtk::Popover::new();
    let b = gtk::Box::new(gtk::Orientation::Vertical, 2);
    let add_btn = |label: String, args: Value, pop: &gtk::Popover| {
        let btn = gtk::Button::builder().label(label).build();
        btn.add_css_class("flat");
        if let Some(l) = btn.child().and_downcast::<gtk::Label>() {
            l.set_xalign(0.0);
        }
        let pop = pop.clone();
        btn.connect_clicked(move |_| {
            pop.popdown();
            win().on_page("value_add", args.clone());
        });
        btn
    };
    if !measures.is_empty() {
        let h = gtk::Label::builder().label("Measures").xalign(0.0).build();
        h.add_css_class("heading");
        b.append(&h);
        for m in measures {
            b.append(&add_btn(m.s("name"), json!({ "id": id, "measure": m.s("name") }), &pop));
        }
    }
    for t in tables {
        let h = gtk::Label::builder().label(t.s("name")).xalign(0.0).margin_top(6).build();
        h.add_css_class("heading");
        b.append(&h);
        for c in t.a("columns") {
            b.append(&add_btn(c.s("name"), json!({ "id": id, "table": t.s("name"), "column": c.s("name") }), &pop));
        }
    }
    pop.set_child(Some(&gtk::ScrolledWindow::builder().child(&b).max_content_height(420).propagate_natural_height(true).min_content_width(220).build()));
    let mb = gtk::MenuButton::builder().label("Add value").popover(&pop).halign(gtk::Align::Start).margin_top(6).build();
    g.add(&mb);
}
