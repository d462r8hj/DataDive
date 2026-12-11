//! DataDive for Linux: GTK 4 / libadwaita front end on datadive-core.
//!
//! datadive-gtk [file.dive]
//! datadive-gtk --screenshot out.png   picture of the window, then quit. DATADIVE_VIEW: report, data,
//!                                     model, measure, fields; DATADIVE_PAGE; DATADIVE_SELECT.

mod core;
mod datamodel;
mod inspector;
mod report;

use crate::core::{call, J};
use adw::prelude::*;
use serde_json::{json, Value};
use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

#[derive(Clone, PartialEq)]
pub enum Screen {
    Report,
    Data(String),
    Model,
}

pub struct State {
    pub info: Value,
    pub types: Value,
    pub page_index: usize,
    pub page: Value,
    pub selected: Option<u64>,
    pub screen: Screen,
    pub clipboard: Option<Value>,
}

pub struct Win {
    pub window: adw::ApplicationWindow,
    pub state: RefCell<State>,
    pub canvas: report::Canvas,
    pub inspector: inspector::Inspector,
    pub data: datamodel::DataView,
    pub model: datamodel::ModelView,
    sidebar: gtk::ListBox,
    stack: gtk::Stack,
    inspector_toggle: gtk::ToggleButton,
    title: adw::WindowTitle,
    toasts: adw::ToastOverlay,
    filling: std::cell::Cell<bool>,
}

thread_local! {
    static WIN: OnceCell<Rc<Win>> = const { OnceCell::new() };
}

/// The one window.
pub fn win() -> Rc<Win> {
    WIN.with(|w| w.get().expect("window exists").clone())
}

impl Win {
    pub fn say(&self, text: &str) {
        let t = adw::Toast::new(text);
        t.set_timeout(4);
        self.toasts.add_toast(t);
    }

    pub fn visual(&self, id: u64) -> Option<Value> {
        self.state.borrow().page["visuals"].as_array()?.iter().find(|r| r["visual"]["id"].as_u64() == Some(id)).cloned()
    }

    pub fn selected_visual(&self) -> Option<Value> {
        let id = self.state.borrow().selected?;
        self.visual(id)
    }

    /// Read everything again from the core and update the window.
    pub fn refresh(&self) {
        {
            let mut st = self.state.borrow_mut();
            st.info = call("info", Value::Null).unwrap_or(Value::Null);
            let pages = st.info.a("pages").len().max(1);
            st.page_index = st.page_index.min(pages - 1);
            st.page = call("page", json!({ "index": st.page_index })).unwrap_or(Value::Null);
            let ids: Vec<u64> = st.page.a("visuals").iter().filter_map(|r| r["visual"]["id"].as_u64()).collect();
            if st.selected.map(|s| !ids.contains(&s)).unwrap_or(false) {
                st.selected = None;
            }
            if let Screen::Data(t) = &st.screen {
                if !st.info.a("tables").iter().any(|x| x.s("name") == *t) {
                    st.screen = Screen::Report;
                }
            }
        }
        self.fill_sidebar();
        let st = self.state.borrow();
        let name = st.info.s("name");
        self.title.set_title(&if st.info.b("modified") { format!("{name} •") } else { name });
        let sub = match &st.screen {
            Screen::Report => st.page.s("name"),
            Screen::Data(t) => t.clone(),
            Screen::Model => "Model".into(),
        };
        self.title.set_subtitle(&sub);
        let screen = st.screen.clone();
        drop(st);
        match screen {
            Screen::Report => {
                self.stack.set_visible_child_name("report");
                self.canvas.area.queue_draw();
            }
            Screen::Data(t) => {
                self.stack.set_visible_child_name("data");
                self.data.show(&t);
            }
            Screen::Model => {
                self.stack.set_visible_child_name("model");
                self.model.refresh();
            }
        }
        // the inspector belongs to the report pages
        let on_report = matches!(self.state.borrow().screen, Screen::Report);
        self.inspector_toggle.set_sensitive(on_report);
        self.inspector.root.set_visible(on_report && self.inspector_toggle.is_active());
        self.inspector.refresh();
    }

    /// Run a command, then refresh. Errors become a toast.
    pub fn run(&self, cmd: &str, args: Value) -> Option<Value> {
        match call(cmd, args) {
            Ok(v) => {
                self.refresh();
                Some(v)
            }
            Err(e) => {
                self.say(&e);
                None
            }
        }
    }

    pub fn on_page(&self, cmd: &str, mut args: Value) -> Option<Value> {
        if !args.is_object() {
            args = json!({});
        }
        args["page"] = json!(self.state.borrow().page_index);
        self.run(cmd, args)
    }

    pub fn show_page(&self, i: usize) {
        {
            let mut st = self.state.borrow_mut();
            st.page_index = i;
            st.selected = None;
            st.screen = Screen::Report;
        }
        let _ = call("cross", json!({ "page": i, "id": 0, "index": null }));
        self.refresh();
    }

    pub fn show(&self, s: Screen) {
        self.state.borrow_mut().screen = s;
        self.refresh();
    }

    pub fn select(&self, id: Option<u64>) {
        self.state.borrow_mut().selected = id;
        self.refresh();
    }

    pub fn add_visual(&self, kind: &str) {
        self.state.borrow_mut().screen = Screen::Report;
        if let Some(d) = self.on_page("visual_add", json!({ "kind": kind })) {
            self.select(d["id"].as_u64());
        }
    }

    /// Change the selected visual's object and write it back.
    pub fn update_visual(&self, change: impl FnOnce(&mut Value)) {
        let Some(r) = self.selected_visual() else { return };
        let mut v = r["visual"].clone();
        change(&mut v);
        self.on_page("visual_update", json!({ "visual": v }));
    }

    fn fill_sidebar(&self) {
        self.filling.set(true);
        while let Some(c) = self.sidebar.first_child() {
            self.sidebar.remove(&c);
        }
        let st = self.state.borrow();
        let header = |t: &str| {
            let l = gtk::Label::builder().label(t).xalign(0.0).margin_top(12).margin_start(8).build();
            l.add_css_class("heading");
            l.add_css_class("dim-label");
            let r = gtk::ListBoxRow::builder().child(&l).selectable(false).activatable(false).build();
            r.set_widget_name("");
            r
        };
        let item = |icon: &str, label: &str, badge: Option<usize>, key: String| {
            let b = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            b.set_margin_top(4);
            b.set_margin_bottom(4);
            b.append(&gtk::Image::from_icon_name(icon));
            let l = gtk::Label::builder().label(label).xalign(0.0).hexpand(true).ellipsize(gtk::pango::EllipsizeMode::End).build();
            b.append(&l);
            if let Some(n) = badge {
                let c = gtk::Label::new(Some(&n.to_string()));
                c.add_css_class("dim-label");
                c.add_css_class("caption");
                b.append(&c);
            }
            let r = gtk::ListBoxRow::builder().child(&b).build();
            r.set_widget_name(&key);
            r.update_property(&[gtk::accessible::Property::Label(label)]);
            r
        };
        let mut pick = None;
        self.sidebar.append(&header("Report pages"));
        for (i, p) in st.info.a("pages").iter().enumerate() {
            let r = item("x-office-presentation-symbolic", &p.s("name"), Some(p.n("visuals") as usize), format!("page:{i}"));
            if st.screen == Screen::Report && st.page_index == i {
                pick = Some(r.clone());
            }
            self.sidebar.append(&r);
        }
        self.sidebar.append(&header("Data"));
        for t in st.info.a("tables") {
            let r = item("x-office-spreadsheet-symbolic", &t.s("name"), Some(t.n("rows") as usize), format!("data:{}", t.s("name")));
            if st.screen == Screen::Data(t.s("name")) {
                pick = Some(r.clone());
            }
            self.sidebar.append(&r);
        }
        self.sidebar.append(&header("Model"));
        let m = item("network-workgroup-symbolic", "Relationships and measures", None, "model".into());
        if st.screen == Screen::Model {
            pick = Some(m.clone());
        }
        self.sidebar.append(&m);
        self.sidebar.select_row(pick.as_ref());
        self.filling.set(false);
    }
}

// ---------------------------------------------------------------- files

fn dive_filter() -> gtk::FileFilter {
    let f = gtk::FileFilter::new();
    f.set_name(Some("DataDive report"));
    f.add_suffix("dive");
    f
}

fn filters(list: &[gtk::FileFilter]) -> gtk::gio::ListStore {
    let s = gtk::gio::ListStore::new::<gtk::FileFilter>();
    for f in list {
        s.append(f);
    }
    s
}

/// Ask whether to save first; `then` runs if the report may be replaced.
fn confirm_discard(then: impl Fn() + 'static) {
    let w = win();
    if !w.state.borrow().info.b("modified") {
        then();
        return;
    }
    let d = adw::AlertDialog::new(Some("Save changes to the report?"), Some("Your changes are lost if you don't save them."));
    d.add_responses(&[("cancel", "Cancel"), ("discard", "Don't Save"), ("save", "Save")]);
    d.set_response_appearance("discard", adw::ResponseAppearance::Destructive);
    d.set_response_appearance("save", adw::ResponseAppearance::Suggested);
    d.set_default_response(Some("save"));
    d.set_close_response("cancel");
    let then = Rc::new(then);
    d.connect_response(None, move |_, r| match r {
        "discard" => then(),
        "save" => {
            let then = then.clone();
            save(false, move || then());
        }
        _ => {}
    });
    d.present(Some(&w.window));
}

fn open_dialog() {
    confirm_discard(|| {
        let d = gtk::FileDialog::builder().title("Open report").filters(&filters(&[dive_filter()])).build();
        d.open(Some(&win().window), gtk::gio::Cancellable::NONE, |r| {
            if let Some(p) = r.ok().and_then(|f| f.path()) {
                open(&p.to_string_lossy());
            }
        });
    });
}

fn open(path: &str) {
    let w = win();
    if w.run("open", json!({ "path": path })).is_some() {
        w.show_page(0);
        w.say(&format!("Opened {}", std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()));
    }
}

fn save(ask: bool, then: impl Fn() + 'static) {
    let w = win();
    let path = w.state.borrow().info.s("path");
    if !ask && !path.is_empty() {
        if w.run("save", json!({ "path": path })).is_some() {
            w.say("Saved");
            then();
        }
        return;
    }
    let name = format!("{}.dive", w.state.borrow().info.s("name"));
    let d = gtk::FileDialog::builder().title("Save report").initial_name(name).filters(&filters(&[dive_filter()])).build();
    d.save(Some(&w.window), gtk::gio::Cancellable::NONE, move |r| {
        if let Some(p) = r.ok().and_then(|f| f.path()) {
            let w = win();
            if w.run("save", json!({ "path": p.to_string_lossy() })).is_some() {
                w.say("Saved");
                then();
            }
        }
    });
}

fn get_data() {
    let f = gtk::FileFilter::new();
    f.set_name(Some("CSV and text files"));
    for s in ["csv", "tsv", "txt"] {
        f.add_suffix(s);
    }
    let d = gtk::FileDialog::builder().title("Get data").filters(&filters(&[f])).build();
    d.open_multiple(Some(&win().window), gtk::gio::Cancellable::NONE, |r| {
        let Ok(files) = r else { return };
        let paths: Vec<String> = (0..files.n_items()).filter_map(|i| files.item(i).and_downcast::<gtk::gio::File>()).filter_map(|f| f.path()).map(|p| p.to_string_lossy().to_string()).collect();
        import_csv(&paths);
    });
}

fn import_csv(paths: &[String]) {
    let w = win();
    if let Some(d) = w.run("import_csv", json!({ "paths": paths })) {
        let added: Vec<String> = d.a("added").iter().filter_map(|v| v.as_str().map(String::from)).collect();
        if let Some(last) = added.last() {
            w.show(Screen::Data(last.clone()));
        }
        w.say(&format!("Loaded: {}", added.join(", ")));
    }
}

fn import_layout() {
    let f = gtk::FileFilter::new();
    f.set_name(Some("Power BI report"));
    f.add_suffix("pbix");
    let d = gtk::FileDialog::builder().title("Import report layout").filters(&filters(&[f])).build();
    d.open(Some(&win().window), gtk::gio::Cancellable::NONE, |r| {
        if let Some(p) = r.ok().and_then(|f| f.path()) {
            let w = win();
            if let Some(d) = w.run("import_pbix", json!({ "path": p.to_string_lossy() })) {
                w.show_page(d.n("first") as usize);
                w.say(&d.s("message"));
            }
        }
    });
}

fn export_png() {
    let w = win();
    let name = format!("{}.png", w.state.borrow().page.s("name"));
    let d = gtk::FileDialog::builder().title("Export page as PNG").initial_name(name).build();
    d.save(Some(&w.window), gtk::gio::Cancellable::NONE, |r| {
        let Some(p) = r.ok().and_then(|f| f.path()) else { return };
        let w = win();
        match widget_png(w.canvas.area.upcast_ref(), &p.to_string_lossy()) {
            Ok(()) => w.say("Exported"),
            Err(e) => w.say(&e),
        }
    });
}

/// Draw a widget into a PNG file.
fn widget_png(widget: &gtk::Widget, path: &str) -> Result<(), String> {
    let paintable = gtk::WidgetPaintable::new(Some(widget));
    let (w, h) = (widget.width() as f64, widget.height() as f64);
    if w < 1.0 || h < 1.0 {
        return Err("nothing to draw".into());
    }
    let snap = gtk::Snapshot::new();
    paintable.snapshot(&snap, w, h);
    let node = snap.to_node().ok_or("nothing rendered")?;
    let renderer = widget.native().and_then(|n| n.renderer()).ok_or("no renderer")?;
    let tex = renderer.render_texture(&node, None);
    tex.save_to_png(path).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------- window

fn load_css() {
    let sm = adw::StyleManager::default();
    let provider = gtk::CssProvider::new();
    let pick = move |p: &gtk::CssProvider| {
        let sm = adw::StyleManager::default();
        let css = match (sm.is_dark(), sm.is_high_contrast()) {
            (false, false) => include_str!("../data/style.css"),
            (true, false) => include_str!("../data/style-dark.css"),
            (false, true) => include_str!("../data/style-hc.css"),
            (true, true) => include_str!("../data/style-hc-dark.css"),
        };
        p.load_from_string(css);
    };
    pick(&provider);
    if let Some(d) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(&d, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
    let p2 = provider.clone();
    sm.connect_dark_notify(move |_| pick(&p2));
    sm.connect_high_contrast_notify(move |_| pick(&provider));
}

fn build(app: &adw::Application, file: Option<String>, shot: Option<String>) {
    load_css();
    let window = adw::ApplicationWindow::builder().application(app).title("DataDive").default_width(1480).default_height(900).build();
    let title = adw::WindowTitle::new("DataDive", "");
    let sidebar = gtk::ListBox::new();
    sidebar.add_css_class("navigation-sidebar");
    sidebar.update_property(&[gtk::accessible::Property::Label("Pages, tables and model")]);
    let stack = gtk::Stack::new();
    let canvas = report::Canvas::new();
    let data = datamodel::DataView::new();
    let model = datamodel::ModelView::new();
    stack.add_named(&canvas.area, Some("report"));
    stack.add_named(&data.root, Some("data"));
    stack.add_named(&model.root, Some("model"));
    let inspector = inspector::Inspector::new();
    let toasts = adw::ToastOverlay::new();

    // layout: sidebar | content | inspector
    let side_view = adw::ToolbarView::new();
    let side_header = adw::HeaderBar::new();
    side_header.set_title_widget(Some(&adw::WindowTitle::new("DataDive", "")));
    side_view.add_top_bar(&side_header);
    side_view.set_content(Some(&gtk::ScrolledWindow::builder().child(&sidebar).hscrollbar_policy(gtk::PolicyType::Never).build()));

    let content_view = adw::ToolbarView::new();
    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(&title));
    let menu = gtk::gio::Menu::new();
    let file_section = gtk::gio::Menu::new();
    file_section.append(Some("New report"), Some("win.new"));
    file_section.append(Some("Open …"), Some("win.open"));
    file_section.append(Some("Open sample"), Some("win.sample"));
    menu.append_section(None, &file_section);
    let save_section = gtk::gio::Menu::new();
    save_section.append(Some("Save"), Some("win.save"));
    save_section.append(Some("Save as …"), Some("win.save-as"));
    save_section.append(Some("Export page as PNG …"), Some("win.export"));
    menu.append_section(None, &save_section);
    let data_section = gtk::gio::Menu::new();
    data_section.append(Some("Get data …"), Some("win.get-data"));
    data_section.append(Some("Import report layout (.pbix) …"), Some("win.import-layout"));
    data_section.append(Some("New page"), Some("win.new-page"));
    data_section.append(Some("New measure …"), Some("win.new-measure"));
    menu.append_section(None, &data_section);
    let help = gtk::gio::Menu::new();
    help.append(Some("Keyboard shortcuts"), Some("win.shortcuts"));
    help.append(Some("About DataDive"), Some("win.about"));
    menu.append_section(None, &help);
    let menu_button = gtk::MenuButton::builder().icon_name("open-menu-symbolic").menu_model(&menu).tooltip_text("Main menu").primary(true).build();
    header.pack_end(&menu_button);
    let inspector_toggle = gtk::ToggleButton::builder().icon_name("document-properties-symbolic").active(true).tooltip_text("Show or hide the inspector").build();
    header.pack_end(&inspector_toggle);
    let add_menu = gtk::gio::Menu::new();
    for k in call("types", Value::Null).unwrap_or_default().a("kinds") {
        add_menu.append(Some(&k.s("label")), Some(&format!("win.add-visual::{}", k.s("value"))));
    }
    let add_button = gtk::MenuButton::builder().icon_name("list-add-symbolic").menu_model(&add_menu).tooltip_text("Add a visual").build();
    header.pack_start(&add_button);
    let data_button = gtk::Button::builder().icon_name("document-open-symbolic").tooltip_text("Get data from CSV files").build();
    data_button.set_action_name(Some("win.get-data"));
    header.pack_start(&data_button);
    let undo = gtk::Button::builder().icon_name("edit-undo-symbolic").tooltip_text("Undo (Ctrl+Z)").action_name("win.undo").build();
    let redo = gtk::Button::builder().icon_name("edit-redo-symbolic").tooltip_text("Redo (Ctrl+Shift+Z)").action_name("win.redo").build();
    header.pack_start(&undo);
    header.pack_start(&redo);
    content_view.add_top_bar(&header);
    let body = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    stack.set_hexpand(true);
    body.append(&stack);
    body.append(&inspector.root);
    inspector_toggle.connect_toggled(|_| win().refresh());
    content_view.set_content(Some(&body));

    let split = adw::NavigationSplitView::new();
    split.set_sidebar(Some(&adw::NavigationPage::new(&side_view, "DataDive")));
    split.set_content(Some(&adw::NavigationPage::new(&content_view, "Report")));
    split.set_min_sidebar_width(200.0);
    split.set_max_sidebar_width(280.0);
    toasts.set_child(Some(&split));
    window.set_content(Some(&toasts));

    let w = Rc::new(Win {
        window: window.clone(),
        state: RefCell::new(State { info: Value::Null, types: call("types", Value::Null).unwrap_or_default(), page_index: 0, page: Value::Null, selected: None, screen: Screen::Report, clipboard: None }),
        canvas,
        inspector,
        data,
        model,
        sidebar: sidebar.clone(),
        stack,
        inspector_toggle: inspector_toggle.clone(),
        title,
        toasts,
        filling: std::cell::Cell::new(false),
    });
    WIN.with(|c| {
        let _ = c.set(w.clone());
    });
    w.canvas.connect();
    w.inspector.connect();
    w.model.connect();
    sidebar.connect_row_selected(|_, row| {
        let w = win();
        if w.filling.get() {
            return;
        }
        let Some(row) = row else { return };
        let key = row.widget_name().to_string();
        let current = match &w.state.borrow().screen {
            Screen::Report => format!("page:{}", w.state.borrow().page_index),
            Screen::Data(t) => format!("data:{t}"),
            Screen::Model => "model".into(),
        };
        if key == current {
            return;
        }
        if let Some(i) = key.strip_prefix("page:").and_then(|i| i.parse().ok()) {
            w.show_page(i);
        } else if let Some(t) = key.strip_prefix("data:") {
            w.show(Screen::Data(t.to_string()));
        } else if key == "model" {
            w.show(Screen::Model);
        }
    });
    actions(&window);
    // drop CSV files or a .dive project on the window
    let drop = gtk::DropTarget::new(gtk::gdk::FileList::static_type(), gtk::gdk::DragAction::COPY);
    drop.connect_drop(|_, value, _, _| {
        let Ok(list) = value.get::<gtk::gdk::FileList>() else { return false };
        let paths: Vec<String> = list.files().iter().filter_map(|f| f.path()).map(|p| p.to_string_lossy().to_string()).collect();
        if let Some(d) = paths.iter().find(|p| p.ends_with(".dive")).cloned() {
            confirm_discard(move || open(&d));
        } else {
            let csv: Vec<String> = paths.into_iter().filter(|p| [".csv", ".tsv", ".txt"].iter().any(|e| p.to_lowercase().ends_with(e))).collect();
            if csv.is_empty() {
                win().say("Drop a .dive project or a CSV file");
            } else {
                import_csv(&csv);
            }
        }
        true
    });
    window.add_controller(drop);
    window.connect_close_request(|_| {
        let w = win();
        if !w.state.borrow().info.b("modified") {
            return gtk::glib::Propagation::Proceed;
        }
        confirm_discard(|| {
            let w = win();
            let _ = call("new", Value::Null);
            w.window.destroy();
        });
        gtk::glib::Propagation::Stop
    });

    w.refresh();
    if let Some(f) = file {
        open(&f);
    }
    if let Some(path) = shot {
        let env = |k: &str| std::env::var(k).unwrap_or_default();
        if let Ok(p) = env("DATADIVE_PAGE").parse::<usize>() {
            w.show_page(p);
        }
        if let Ok(i) = env("DATADIVE_SELECT").parse::<usize>() {
            let id = w.state.borrow().page.a("visuals").get(i).and_then(|r| r["visual"]["id"].as_u64());
            w.select(id);
        }
        match env("DATADIVE_VIEW").as_str() {
            "data" => {
                let t = w.state.borrow().info.a("tables").first().map(|t| t.s("name")).unwrap_or_default();
                w.show(Screen::Data(t));
            }
            "model" => w.show(Screen::Model),
            "measure" => {
                w.show(Screen::Model);
                datamodel::measure_dialog(Some(0));
            }
            "fields" => w.inspector.show_fields(),
            _ => {}
        }
        screenshot(path);
    }
    window.present();
}

/// Save a picture of the window (or an open dialog) once it has been drawn, then quit.
fn screenshot(path: String) {
    let tries = std::cell::Cell::new(0);
    gtk::glib::timeout_add_local(std::time::Duration::from_millis(1500), move || {
        let w = win();
        tries.set(tries.get() + 1);
        let target: gtk::Widget = match w.window.visible_dialog() {
            Some(d) => d.child().unwrap_or_else(|| d.upcast()),
            None => w.window.clone().upcast(),
        };
        match widget_png(&target, &path) {
            Ok(()) => {
                println!("wrote {path}");
                w.window.application().unwrap().quit();
                gtk::glib::ControlFlow::Break
            }
            Err(e) if tries.get() > 4 => {
                eprintln!("screenshot failed: {e}");
                std::process::exit(1);
            }
            Err(_) => gtk::glib::ControlFlow::Continue,
        }
    });
}

type Handler = Box<dyn Fn()>;

fn actions(window: &adw::ApplicationWindow) {
    let app = window.application().unwrap();
    let add = |name: &str, accels: &[&str], f: Handler| {
        let a = gtk::gio::SimpleAction::new(name, None);
        a.connect_activate(move |_, _| f());
        window.add_action(&a);
        if !accels.is_empty() {
            app.set_accels_for_action(&format!("win.{name}"), accels);
        }
    };
    let typing = || gtk::prelude::GtkWindowExt::focus(&win().window).map(|f| f.is::<gtk::Text>() || f.is::<gtk::TextView>()).unwrap_or(false);
    add("new", &["<Control>n"], Box::new(|| confirm_discard(|| {
        let w = win();
        w.run("new", Value::Null);
        w.show_page(0);
    })));
    add("open", &["<Control>o"], Box::new(open_dialog));
    add("sample", &[], Box::new(|| confirm_discard(|| {
        let w = win();
        w.run("sample", Value::Null);
        w.show_page(0);
    })));
    add("save", &["<Control>s"], Box::new(|| save(false, || {})));
    add("save-as", &["<Control><Shift>s"], Box::new(|| save(true, || {})));
    add("export", &["<Control>e"], Box::new(export_png));
    add("get-data", &["<Control><Shift>g"], Box::new(get_data));
    add("import-layout", &[], Box::new(import_layout));
    add("new-page", &["<Control><Shift>n"], Box::new(|| {
        let w = win();
        if let Some(d) = w.run("page_add", Value::Null) {
            w.show_page(d.n("index") as usize);
        }
    }));
    add("new-measure", &["<Control><Shift>m"], Box::new(|| datamodel::measure_dialog(None)));
    add("undo", &["<Control>z"], Box::new(move || if !typing() { win().run("undo", Value::Null); }));
    add("redo", &["<Control><Shift>z", "<Control>y"], Box::new(move || if !typing() { win().run("redo", Value::Null); }));
    add("delete", &["Delete"], Box::new(move || {
        let w = win();
        let sel = w.state.borrow().selected;
        let screen = w.state.borrow().screen.clone();
        if let (false, Some(id), Screen::Report) = (typing(), sel, screen) {
            w.state.borrow_mut().selected = None;
            w.on_page("visual_remove", json!({ "id": id }));
        }
    }));
    add("duplicate", &["<Control>d"], Box::new(|| {
        let w = win();
        let sel = w.state.borrow().selected;
        if let Some(id) = sel {
            if let Some(d) = w.on_page("visual_duplicate", json!({ "id": id })) {
                w.select(d["id"].as_u64());
            }
        }
    }));
    add("copy", &["<Control>c"], Box::new(move || {
        if typing() {
            return;
        }
        let w = win();
        let v = w.selected_visual().map(|r| r["visual"].clone());
        if v.is_some() {
            w.state.borrow_mut().clipboard = v;
        }
    }));
    add("paste", &["<Control>v"], Box::new(move || {
        if typing() {
            return;
        }
        let w = win();
        let clip = w.state.borrow().clipboard.clone();
        if let Some(v) = clip {
            if let Some(d) = w.on_page("visual_paste", json!({ "visual": v })) {
                w.select(d["id"].as_u64());
            }
        }
    }));
    add("front", &[], Box::new(|| {
        let w = win();
        let sel = w.state.borrow().selected;
        if let Some(id) = sel {
            w.on_page("visual_order", json!({ "id": id, "front": true }));
        }
    }));
    add("back", &[], Box::new(|| {
        let w = win();
        let sel = w.state.borrow().selected;
        if let Some(id) = sel {
            w.on_page("visual_order", json!({ "id": id, "front": false }));
        }
    }));
    add("escape", &["Escape"], Box::new(|| {
        let w = win();
        w.state.borrow_mut().selected = None;
        w.on_page("cross", json!({ "id": 0, "index": null }));
    }));
    add("report", &["<Control>1"], Box::new(|| win().show(Screen::Report)));
    add("data", &["<Control>2"], Box::new(|| {
        let w = win();
        let t = w.state.borrow().info.a("tables").first().map(|t| t.s("name"));
        if let Some(t) = t {
            w.show(Screen::Data(t));
        }
    }));
    add("model", &["<Control>3"], Box::new(|| win().show(Screen::Model)));
    add("shortcuts", &["<Control>question", "F1"], Box::new(shortcuts));
    add("about", &[], Box::new(|| {
        let a = adw::AboutDialog::builder()
            .application_name("DataDive")
            .version(call("version", Value::Null).map(|v| v.s("version")).unwrap_or_default())
            .comments("Open source app for exploring data and building interactive reports")
            .license_type(gtk::License::MitX11)
            .website("https://github.com/d462r8hj/DataDive")
            .build();
        a.present(Some(&win().window));
    }));
    add("quit", &["<Control>q"], Box::new(|| {
        let _ = win().window.close();
    }));
    // nudge the selected visual with the arrow keys
    for (name, key, dx, dy) in [("left", "Left", -1.0, 0.0), ("right", "Right", 1.0, 0.0), ("up", "Up", 0.0, -1.0), ("down", "Down", 0.0, 1.0)] {
        for (suffix, accel, k) in [("", key.to_string(), 1.0), ("-10", format!("<Shift>{key}"), 10.0)] {
            add(&format!("nudge-{name}{suffix}"), &[], Box::new(move || {
                let w = win();
                if let Some(r) = w.selected_visual() {
                    let v = &r["visual"];
                    w.on_page("visual_move", json!({ "id": v["id"], "x": v.n("x") + dx * k, "y": v.n("y") + dy * k }));
                }
            }));
            let _ = accel;
        }
    }
    let kinds = gtk::gio::SimpleAction::new("add-visual", Some(gtk::glib::VariantTy::STRING));
    kinds.connect_activate(|_, p| {
        if let Some(k) = p.and_then(|p| p.get::<String>()) {
            win().add_visual(&k);
        }
    });
    window.add_action(&kinds);
    // arrow keys only on the canvas (lists and fields keep theirs)
    let keys = gtk::EventControllerKey::new();
    keys.connect_key_pressed(|_, key, _, mods| {
        let w = win();
        let name = match key {
            gtk::gdk::Key::Left => "left",
            gtk::gdk::Key::Right => "right",
            gtk::gdk::Key::Up => "up",
            gtk::gdk::Key::Down => "down",
            _ => return gtk::glib::Propagation::Proceed,
        };
        let suffix = if mods.contains(gtk::gdk::ModifierType::SHIFT_MASK) { "-10" } else { "" };
        let _ = WidgetExt::activate_action(&w.window, &format!("win.nudge-{name}{suffix}"), None);
        gtk::glib::Propagation::Stop
    });
    win().canvas.area.add_controller(keys);
}

fn shortcuts() {
    let rows = [
        ("Ctrl+N", "New report"),
        ("Ctrl+O", "Open"),
        ("Ctrl+S / Ctrl+Shift+S", "Save / save as"),
        ("Ctrl+E", "Export page as PNG"),
        ("Ctrl+Shift+G", "Get data"),
        ("Ctrl+Shift+N", "New page"),
        ("Ctrl+Shift+M", "New measure"),
        ("Ctrl+Z / Ctrl+Shift+Z", "Undo / redo"),
        ("Ctrl+C / Ctrl+V / Ctrl+D", "Copy / paste / duplicate visual"),
        ("Delete", "Delete visual"),
        ("Arrow keys (Shift)", "Move visual by 1 (10)"),
        ("Escape", "Clear selection and cross-filter"),
        ("Ctrl+1 / 2 / 3", "Report / data / model"),
    ];
    let list = gtk::ListBox::new();
    list.add_css_class("boxed-list");
    list.set_selection_mode(gtk::SelectionMode::None);
    for (k, t) in rows {
        let r = adw::ActionRow::builder().title(t).build();
        let l = gtk::Label::new(Some(k));
        l.add_css_class("dim-label");
        r.add_suffix(&l);
        list.append(&r);
    }
    let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    page.set_margin_top(12);
    page.set_margin_bottom(12);
    page.set_margin_start(12);
    page.set_margin_end(12);
    page.append(&list);
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&gtk::ScrolledWindow::builder().child(&page).propagate_natural_height(true).build()));
    let d = adw::Dialog::builder().title("Keyboard shortcuts").content_width(460).child(&view).build();
    d.present(Some(&win().window));
}

fn main() -> gtk::glib::ExitCode {
    let mut file = None;
    let mut shot = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--screenshot" => shot = args.next(),
            x if !x.starts_with("--") => file = Some(x.to_string()),
            _ => {}
        }
    }
    let app = adw::Application::builder().application_id("app.datadive.DataDive").flags(gtk::gio::ApplicationFlags::NON_UNIQUE).build();
    app.connect_activate(move |app| build(app, file.clone(), shot.clone()));
    app.run_with_args::<&str>(&[])
}
