// Inspector: the selected visual's fields and format, page settings, and the field list.
import Observation
import SwiftUI

@MainActor @Observable
final class InspectorState {
    static let shared = InspectorState()
    enum Tab: Hashable { case visual, fields }
    var tab: Tab = .visual
}

struct InspectorView: View {
    @Environment(Doc.self) private var doc
    @State private var state = InspectorState.shared

    var body: some View {
        @Bindable var state = state
        VStack(spacing: 0) {
            Picker("", selection: $state.tab) {
                Text(doc.selected == nil ? "Page" : "Visual").tag(InspectorState.Tab.visual)
                Text("Fields").tag(InspectorState.Tab.fields)
            }
            .pickerStyle(.segmented)
            .labelsHidden()
            .padding(10)
            Divider()
            switch state.tab {
            case .visual:
                if let r = doc.selectedVisual { VisualSettings(render: r).id("\(r.idKey)-\(doc.revision)") } else { PageSettings() }
            case .fields: FieldList()
            }
        }
    }
}

// MARK: - page

struct PageSettings: View {
    @Environment(Doc.self) private var doc
    @State private var name = ""
    @State private var currency = ""

    var body: some View {
        let _ = doc.revision
        Form {
            Section("Page") {
                TextField("Name", text: $name).onSubmit { doc.run("page_rename", ["index": doc.page, "name": name]) }
                Toggle("Dark page", isOn: Binding(get: { doc.info.b("dark_page") }, set: { doc.run("settings", ["dark_page": $0]) }))
                Picker("Colors", selection: Binding(get: { Int(doc.info.n("palette")) }, set: { doc.run("settings", ["palette": $0]) })) {
                    ForEach(Array(doc.types.a("palettes").enumerated()), id: \.offset) { i, p in
                        HStack {
                            Text(p.s("name"))
                            ForEach(p.a("colors").prefix(4).map(\.str), id: \.self) { c in Circle().fill(Color(hex: c)).frame(width: 8, height: 8) }
                        }
                        .tag(i)
                    }
                }
                TextField("Currency symbol", text: $currency).onSubmit { doc.run("settings", ["currency": currency]) }
            }
            Section("Add a visual") {
                LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 6), count: 3), spacing: 6) {
                    ForEach(Array(doc.kinds.enumerated()), id: \.offset) { _, k in
                        Button { doc.addVisual(k.s("value")) } label: {
                            VStack(spacing: 4) {
                                Image(systemName: kindIcon(k.s("value"))).font(.title3)
                                Text(k.s("label")).font(.caption2).lineLimit(1)
                            }
                            .frame(maxWidth: .infinity, minHeight: 46)
                        }
                        .buttonStyle(.bordered)
                        .help(k.s("label"))
                    }
                }
            }
            Text("Select a visual on the page to change its fields and format, or click a field to start a new chart.")
                .font(.caption).foregroundStyle(.secondary)
        }
        .formStyle(.grouped)
        .task(id: doc.revision) {
            name = doc.pageData.s("name")
            currency = doc.info.s("currency")
        }
    }
}

// MARK: - visual

struct VisualSettings: View {
    @Environment(Doc.self) private var doc
    let render: J
    @State private var title = ""
    @State private var text = ""

    private var v: J { render["visual"] }
    private var kind: String { v.s("kind") }

    var body: some View {
        Form {
            Section {
                Picker("Type", selection: Binding(get: { kind }, set: { k in doc.updateVisual { $0["kind"] = k } })) {
                    ForEach(Array(doc.kinds.enumerated()), id: \.offset) { _, k in Label(k.s("label"), systemImage: kindIcon(k.s("value"))).tag(k.s("value")) }
                }
            }
            switch kind {
            case "TextBox":
                Section("Text") {
                    TextEditor(text: $text).frame(minHeight: 80)
                    Button("Apply") { doc.updateVisual { $0["text"] = text } }
                }
            case "Slicer":
                Section("Field") {
                    fieldMenu(current: v["category"], placeholder: "Choose field") { t, c in
                        doc.updateVisual { $0["category"] = ["table": t, "column": c]; $0["slicer_sel"] = [String]() }
                    }
                    if !v.a("slicer_sel").isEmpty { Button("Clear selection") { doc.onPage("slicer_clear", ["id": v.n("id")]) } }
                }
            case "Card":
                Section("Value") { valueWells(single: true) }
            case "Table":
                Section("Columns") {
                    ForEach(Array(v.a("columns").enumerated()), id: \.offset) { i, f in
                        HStack {
                            Text("\(f.s("table")) / \(f.s("column"))").lineLimit(1)
                            Spacer()
                            removeButton { doc.updateVisual { var cols = ($0["columns"] as? [Any]) ?? []; if i < cols.count { cols.remove(at: i) }; $0["columns"] = cols } }
                        }
                    }
                    fieldMenu(current: J(nil), placeholder: "Add column") { t, c in
                        doc.updateVisual {
                            var cols = ($0["columns"] as? [[String: Any]]) ?? []
                            if !cols.contains(where: { ($0["table"] as? String) == t && ($0["column"] as? String) == c }) { cols.append(["table": t, "column": c]) }
                            $0["columns"] = cols
                        }
                    }
                }
                Section("Values") { valueWells(single: false) }
            default:
                Section("Category") {
                    fieldMenu(current: v["category"], placeholder: "Choose field") { t, c in doc.updateVisual { $0["category"] = ["table": t, "column": c] } }
                }
                Section("Values") { valueWells(single: false) }
            }
            if !v.s("note").isEmpty {
                Text("Imported layout: \(v.s("note"))").font(.caption).foregroundStyle(.secondary)
            }
            formatSection
            Section("Position") {
                HStack {
                    number("X", "x")
                    number("Y", "y")
                }
                HStack {
                    number("W", "w")
                    number("H", "h")
                }
            }
            Section {
                HStack {
                    Button("Duplicate") { doc.duplicateSelected() }
                    Spacer()
                    Button("Delete", role: .destructive) { doc.deleteSelected() }
                }
            }
        }
        .formStyle(.grouped)
        .onAppear {
            title = v.s("title")
            text = v.s("text")
        }
    }

    @ViewBuilder private var formatSection: some View {
        Section("Format") {
            if kind != "TextBox" {
                Toggle("Title", isOn: Binding(get: { v.b("show_title") }, set: { x in doc.updateVisual { $0["show_title"] = x } }))
                if v.b("show_title") {
                    TextField("Title", text: $title, prompt: Text(render.s("title_hint")))
                        .onSubmit { doc.updateVisual { $0["title"] = title } }
                }
            }
            let axis = ["ColumnChart", "BarChart", "LineChart", "AreaChart"].contains(kind)
            if axis {
                Toggle("Data labels", isOn: Binding(get: { v.b("labels") }, set: { x in doc.updateVisual { $0["labels"] = x } }))
            }
            if axis || kind == "Donut" || kind == "Table" {
                Toggle("Sort by first value", isOn: Binding(get: { v.b("sort_by_value") }, set: { x in doc.updateVisual { $0["sort_by_value"] = x } }))
                if v.b("sort_by_value") {
                    Picker("Order", selection: Binding(get: { v.b("sort_desc") }, set: { x in doc.updateVisual { $0["sort_desc"] = x } })) {
                        Text("High – Low").tag(true)
                        Text("Low – High").tag(false)
                    }
                    .pickerStyle(.segmented)
                }
                Stepper(value: Binding(get: { Int(v.n("top_n")) }, set: { x in doc.updateVisual { $0["top_n"] = max(0, min(500, x)) } }), in: 0...500) {
                    Text(v.n("top_n") == 0 ? "Show all" : "Show top \(Int(v.n("top_n")))")
                }
            }
            ForEach(Array(v.a("values").enumerated()), id: \.offset) { i, vf in
                Picker(vf.s("label"), selection: Binding(get: { vf.s("fmt") }, set: { f in
                    doc.updateVisual {
                        var vals = ($0["values"] as? [[String: Any]]) ?? []
                        if i < vals.count { vals[i]["fmt"] = f }
                        $0["values"] = vals
                    }
                })) {
                    ForEach(Array(doc.types.a("formats").enumerated()), id: \.offset) { _, f in Text(f.s("label")).tag(f.s("value")) }
                }
            }
            if kind != "TextBox" && kind != "Table" {
                LabeledContent("Color") {
                    HStack(spacing: 4) {
                        let pal = doc.types.a("palettes")[safe: Int(doc.info.n("palette"))]?.a("colors").map(\.str) ?? []
                        ForEach(Array(pal.enumerated()), id: \.offset) { i, c in
                            Button { doc.updateVisual { $0["color_offset"] = i } } label: {
                                RoundedRectangle(cornerRadius: 3).fill(Color(hex: c)).frame(width: 16, height: 16)
                                    .overlay(RoundedRectangle(cornerRadius: 3).strokeBorder(Int(v.n("color_offset")) % 8 == i ? Color.primary : .clear, lineWidth: 1.5))
                            }
                            .buttonStyle(.plain)
                            .accessibilityLabel("Color \(i + 1)")
                        }
                    }
                }
            }
        }
    }

    private func number(_ label: String, _ key: String) -> some View {
        TextField(label, value: Binding(get: { v.n(key) }, set: { x in doc.onPage("visual_move", ["id": v.n("id"), key: x]) }), format: .number.precision(.fractionLength(0)))
    }

    private func removeButton(_ action: @escaping () -> Void) -> some View {
        Button(action: action) { Image(systemName: "xmark.circle.fill").foregroundStyle(.secondary) }
            .buttonStyle(.plain)
            .accessibilityLabel("Remove")
    }

    @ViewBuilder private func valueWells(single: Bool) -> some View {
        let values = v.a("values")
        ForEach(Array(values.enumerated()), id: \.offset) { i, vf in
            HStack {
                if let info = try? Core.call("value_info", ["formula": vf.s("formula")]), !info.isNull {
                    Picker("", selection: Binding(get: { info.s("agg") }, set: { a in doc.onPage("value_agg", ["id": v.n("id"), "value": i, "agg": a]) })) {
                        ForEach(Array(info.a("options").enumerated()), id: \.offset) { _, o in Text(o.s("label")).tag(o.s("value")) }
                    }
                    .labelsHidden()
                    .frame(width: 110)
                    Text(info.s("column")).lineLimit(1)
                } else {
                    Label(vf.s("label"), systemImage: "function").lineLimit(1)
                }
                Spacer()
                removeButton { doc.onPage("value_remove", ["id": v.n("id"), "value": i]) }
            }
        }
        if !single || values.isEmpty {
            Menu(single ? "Choose value" : "Add value") {
                if !doc.measures.isEmpty {
                    Section("Measures") {
                        ForEach(doc.measures, id: \.nameKey) { m in
                            Button(m.s("name")) { doc.onPage("value_add", ["id": v.n("id"), "measure": m.s("name")]) }
                        }
                    }
                }
                ForEach(doc.tables, id: \.nameKey) { t in
                    Menu(t.s("name")) {
                        ForEach(t.a("columns"), id: \.nameKey) { c in
                            Button { doc.onPage("value_add", ["id": v.n("id"), "table": t.s("name"), "column": c.s("name")]) } label: {
                                Label(c.s("name"), systemImage: c.b("numeric") ? "number" : "textformat")
                            }
                        }
                    }
                }
            }
        }
    }

    private func fieldMenu(current: J, placeholder: String, pick: @escaping (String, String) -> Void) -> some View {
        Menu(current.isObject ? "\(current.s("table")) / \(current.s("column"))" : placeholder) {
            ForEach(doc.tables, id: \.nameKey) { t in
                Menu(t.s("name")) {
                    ForEach(t.a("columns"), id: \.nameKey) { c in
                        Button { pick(t.s("name"), c.s("name")) } label: { Label(c.s("name"), systemImage: c.b("numeric") ? "number" : "textformat") }
                    }
                }
            }
        }
    }
}

extension J: Hashable {
    static func == (a: J, b: J) -> Bool { (a.raw as? NSObject)?.isEqual(b.raw) ?? false }
    func hash(into h: inout Hasher) { h.combine((raw as? NSObject)?.hash ?? 0) }
}

// MARK: - fields

struct FieldList: View {
    @Environment(Doc.self) private var doc
    @State private var search = ""
    @State private var open: Set<String> = []

    var body: some View {
        let _ = doc.revision
        let uses = doc.selectedVisual?["uses"]
        let usedFields = Set((uses?.a("fields") ?? []).map { "\($0[0].str)/\($0[1].str)" })
        let usedMeasures = Set(uses?.a("measures").map(\.str) ?? [])
        let q = search.lowercased()
        VStack(spacing: 0) {
            TextField("Search fields", text: $search).textFieldStyle(.roundedBorder).padding(8)
            List {
                ForEach(doc.tables, id: \.nameKey) { t in
                    let cols = t.a("columns").filter { q.isEmpty || $0.s("name").lowercased().contains(q) }
                    if !cols.isEmpty {
                        DisclosureGroup(isExpanded: Binding(get: { !q.isEmpty || !open.contains(t.s("name")) }, set: { x in if x { open.remove(t.s("name")) } else { open.insert(t.s("name")) } })) {
                            ForEach(cols, id: \.nameKey) { c in
                                let used = usedFields.contains("\(t.s("name"))/\(c.s("name"))")
                                Toggle(isOn: Binding(get: { used }, set: { _ in toggle(t.s("name"), c.s("name")) })) {
                                    Label(c.s("name"), systemImage: c.b("numeric") ? "number" : "textformat")
                                }
                                .toggleStyle(.checkbox)
                            }
                        } label: {
                            Label("\(t.s("name"))", systemImage: "tablecells").badge(Int(t.n("rows")))
                        }
                    }
                }
                let ms = doc.measures.filter { q.isEmpty || $0.s("name").lowercased().contains(q) }
                if !ms.isEmpty {
                    Section("Measures") {
                        ForEach(Array(ms.enumerated()), id: \.offset) { _, m in
                            Toggle(isOn: Binding(get: { usedMeasures.contains(m.s("name")) }, set: { _ in toggleMeasure(m.s("name")) })) {
                                Label(m.s("name"), systemImage: "function")
                            }
                            .toggleStyle(.checkbox)
                            .contextMenu {
                                Button("Edit Measure …") { doc.editingMeasure = .some(doc.measures.firstIndex(where: { $0.s("name") == m.s("name") })) }
                            }
                        }
                    }
                }
            }
            Text(doc.selected == nil ? "Click a field to start a new visual." : "Click a field to add it to the selected visual or take it out.")
                .font(.caption).foregroundStyle(.secondary).padding(8)
        }
    }

    private func toggle(_ t: String, _ c: String) {
        var args: [String: Any] = ["table": t, "column": c]
        if let s = doc.selected { args["id"] = s }
        if let d = doc.onPage("field_toggle", args) { doc.selected = UInt32(d.n("id")) }
    }

    private func toggleMeasure(_ name: String) {
        var args: [String: Any] = ["name": name]
        if let s = doc.selected { args["id"] = s }
        if let d = doc.onPage("measure_toggle", args) { doc.selected = UInt32(d.n("id")) }
    }
}
