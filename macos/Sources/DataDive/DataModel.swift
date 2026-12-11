// Data view (rows of a table), model view (tables, relationships, measures) and the measure editor.
import SwiftUI

struct DataView: View {
    @Environment(Doc.self) private var doc
    let table: String
    @State private var limit = 500

    var body: some View {
        let _ = doc.revision
        let d = (try? Core.call("table_rows", ["table": table, "offset": 0, "limit": limit])) ?? J(nil)
        let cols = d.a("columns")
        let rows = d.a("rows")
        let widths = cols.enumerated().map { i, c in
            min(280, max(CGFloat(c.s("name").count) * 8.5 + 44, CGFloat(rows.prefix(50).map { $0[i].str.count }.max() ?? 0) * 7.5 + 24, 80))
        }
        VStack(spacing: 0) {
            ScrollView([.horizontal, .vertical]) {
                LazyVStack(alignment: .leading, spacing: 0, pinnedViews: [.sectionHeaders]) {
                    Section {
                        ForEach(Array(rows.enumerated()), id: \.offset) { r, row in
                            HStack(spacing: 0) {
                                ForEach(Array(cols.enumerated()), id: \.offset) { i, c in
                                    Text(row[i].str)
                                        .lineLimit(1)
                                        .monospacedDigit()
                                        .frame(width: widths[i] - 12, alignment: c.b("numeric") ? .trailing : .leading)
                                        .padding(.horizontal, 6)
                                }
                            }
                            .frame(height: 24)
                            .background(r % 2 == 1 ? Color.secondary.opacity(0.07) : .clear)
                        }
                        if rows.count < Int(d.n("total")) {
                            Button("Show more rows") { limit += 2000 }.padding(10)
                        }
                    } header: {
                        HStack(spacing: 0) {
                            ForEach(Array(cols.enumerated()), id: \.offset) { i, c in
                                Label(c.s("name"), systemImage: c.b("numeric") ? "number" : "textformat")
                                    .font(.headline)
                                    .lineLimit(1)
                                    .frame(width: widths[i] - 12, alignment: c.b("numeric") ? .trailing : .leading)
                                    .padding(.horizontal, 6)
                            }
                        }
                        .frame(height: 30)
                        .background(.bar)
                    }
                }
                .padding(.bottom, 8)
            }
            Divider()
            Text("\(table): \(Int(d.n("total"))) rows, \(cols.count) columns").font(.caption).foregroundStyle(.secondary).padding(6)
        }
        .navigationTitle(table)
        .onChange(of: table) { _, _ in limit = 500 }
    }
}

// MARK: - model

struct ModelView: View {
    @Environment(Doc.self) private var doc
    @State private var from = ("", "")
    @State private var to = ("", "")

    var body: some View {
        let _ = doc.revision
        HSplitView {
            ModelDiagram()
                .frame(minWidth: 400, maxWidth: .infinity, maxHeight: .infinity)
            Form {
                Section("Relationships") {
                    let rels = doc.info.a("relationships")
                    if rels.isEmpty { Text("No relationships yet.").foregroundStyle(.secondary) }
                    ForEach(Array(rels.enumerated()), id: \.offset) { i, r in
                        HStack {
                            VStack(alignment: .leading) {
                                Text("\(r.s("from_table"))[\(r.s("from_col"))]")
                                Text("→ \(r.s("to_table"))[\(r.s("to_col"))]").foregroundStyle(.secondary)
                            }
                            Spacer()
                            Button { doc.run("relationship_remove", ["index": i]) } label: { Image(systemName: "trash") }
                                .buttonStyle(.borderless).accessibilityLabel("Remove relationship")
                        }
                    }
                }
                Section {
                    columnPicker("Many side", $from)
                    columnPicker("One side", $to)
                    Button("Add Relationship") {
                        doc.run("relationship_add", ["from_table": from.0, "from_col": from.1, "to_table": to.0, "to_col": to.1])
                    }
                    .disabled(from.1.isEmpty || to.1.isEmpty)
                } header: {
                    Text("New relationship")
                } footer: {
                    Text("Each row of the many side (e.g. Sales) points to one row of the one side (e.g. Products). Columns with the same name are linked automatically when you get data.")
                        .font(.caption).foregroundStyle(.secondary)
                }
                Section("Measures") {
                    if doc.measures.isEmpty { Text("No measures yet.").foregroundStyle(.secondary) }
                    ForEach(Array(doc.measures.enumerated()), id: \.offset) { i, m in
                        HStack {
                            VStack(alignment: .leading) {
                                Text(m.s("name"))
                                Text(m.s("formula")).font(.caption.monospaced()).foregroundStyle(.secondary).lineLimit(2)
                            }
                            Spacer()
                            Button { doc.editingMeasure = .some(i) } label: { Image(systemName: "pencil") }.buttonStyle(.borderless).accessibilityLabel("Edit \(m.s("name"))")
                            Button { doc.run("measure_remove", ["index": i]) } label: { Image(systemName: "trash") }.buttonStyle(.borderless).accessibilityLabel("Delete \(m.s("name"))")
                        }
                    }
                    Button("New Measure …") { doc.editingMeasure = .some(nil) }
                }
            }
            .formStyle(.grouped)
            .frame(minWidth: 300, idealWidth: 360, maxWidth: 460)
        }
        .navigationTitle("Model")
    }

    private func columnPicker(_ title: String, _ value: Binding<(String, String)>) -> some View {
        Menu(value.wrappedValue.1.isEmpty ? title : "\(value.wrappedValue.0)[\(value.wrappedValue.1)]") {
            ForEach(doc.tables, id: \.nameKey) { t in
                Menu(t.s("name")) {
                    ForEach(t.a("columns"), id: \.nameKey) { c in Button(c.s("name")) { value.wrappedValue = (t.s("name"), c.s("name")) } }
                }
            }
        }
    }
}

/// Table boxes (drag to arrange) with lines for the relationships.
struct ModelDiagram: View {
    @Environment(Doc.self) private var doc
    @State private var dragging: String?
    @State private var offset: CGSize = .zero

    private let boxW: CGFloat = 200

    var body: some View {
        let tables = doc.tables
        let rels = doc.info.a("relationships")
        GeometryReader { geo in
            let size = canvasSize
            let k = min(1, (geo.size.width - 40) / size.width, (geo.size.height - 40) / size.height)
            ZStack(alignment: .topLeading) {
                Path { p in
                    for r in rels {
                        guard let a = frame(r.s("from_table"), r.s("from_col")), let b = frame(r.s("to_table"), r.s("to_col")) else { continue }
                        let (start, end) = a.midX < b.midX ? (CGPoint(x: a.maxX, y: a.midY), CGPoint(x: b.minX, y: b.midY)) : (CGPoint(x: a.minX, y: a.midY), CGPoint(x: b.maxX, y: b.midY))
                        p.move(to: start)
                        let mx = (start.x + end.x) / 2
                        p.addCurve(to: end, control1: CGPoint(x: mx, y: start.y), control2: CGPoint(x: mx, y: end.y))
                    }
                }
                .stroke(Color.accentColor.opacity(0.7), lineWidth: 1.5)
                ForEach(tables, id: \.nameKey) { t in
                    let name = t.s("name")
                    let pos = position(t)
                    VStack(alignment: .leading, spacing: 0) {
                        Label(name, systemImage: "tablecells").font(.headline).padding(8)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .background(Color.accentColor.opacity(0.15))
                        ForEach(t.a("columns"), id: \.nameKey) { c in
                            Label(c.s("name"), systemImage: c.b("numeric") ? "number" : "textformat")
                                .font(.callout).lineLimit(1)
                                .frame(height: 20).padding(.horizontal, 8)
                        }
                    }
                    .padding(.bottom, 6)
                    .frame(width: boxW, alignment: .leading)
                    .background(RoundedRectangle(cornerRadius: 8).fill(Color(nsColor: .controlBackgroundColor)))
                    .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(Color.secondary.opacity(0.3)))
                    .offset(x: pos.x, y: pos.y)
                    .gesture(DragGesture()
                        .onChanged { g in dragging = name; offset = CGSize(width: g.translation.width / k, height: g.translation.height / k) }
                        .onEnded { g in
                            let p0 = t["pos"]
                            dragging = nil
                            offset = .zero
                            doc.run("table_move", ["table": name, "x": (p0[0].num ?? 0) + g.translation.width / k, "y": (p0[1].num ?? 0) + g.translation.height / k])
                        })
                        .accessibilityElement(children: .combine)
                }
            }
            .frame(width: size.width, height: size.height, alignment: .topLeading)
            .scaleEffect(k, anchor: .topLeading)
            .padding(20)
        }
        .background(Color(nsColor: .underPageBackgroundColor))
    }

    private func position(_ t: J) -> CGPoint {
        let p = t["pos"]
        var pt = CGPoint(x: p[0].num ?? 0, y: p[1].num ?? 0)
        if dragging == t.s("name") { pt.x += offset.width; pt.y += offset.height }
        return pt
    }

    private var canvasSize: CGSize {
        var w: CGFloat = 600, h: CGFloat = 400
        for t in doc.tables {
            let p = position(t)
            w = max(w, p.x + boxW + 40)
            h = max(h, p.y + CGFloat(t.a("columns").count) * 20 + 80)
        }
        return CGSize(width: w, height: h)
    }

    /// Row of a column inside its table box.
    private func frame(_ table: String, _ col: String) -> CGRect? {
        guard let t = doc.tables.first(where: { $0.s("name") == table }) else { return nil }
        let i = t.a("columns").firstIndex { $0.s("name") == col } ?? 0
        let p = position(t)
        return CGRect(x: p.x, y: p.y + 36 + CGFloat(i) * 20, width: boxW, height: 20)
    }
}

// MARK: - measure editor

struct MeasureEditor: View {
    @Environment(Doc.self) private var doc
    @Environment(\.dismiss) private var dismiss
    let index: Int?
    @State private var name = ""
    @State private var formula = ""
    @State private var fmt = "Auto"
    @State private var loaded = false

    var body: some View {
        let check = (try? Core.call("measure_check", ["formula": formula, "fmt": fmt])) ?? J(nil)
        VStack(alignment: .leading, spacing: 12) {
            Text(index == nil ? "New Measure" : "Edit Measure").font(.headline)
            Form {
                TextField("Name", text: $name)
                Picker("Format", selection: $fmt) {
                    ForEach(Array(doc.types.a("formats").enumerated()), id: \.offset) { _, f in Text(f.s("label")).tag(f.s("value")) }
                }
                VStack(alignment: .leading, spacing: 4) {
                    Text("Formula").font(.caption).foregroundStyle(.secondary)
                    TextEditor(text: $formula)
                        .font(.body.monospaced())
                        .frame(minHeight: 90)
                        .accessibilityLabel("Formula")
                    if formula.trimmingCharacters(in: .whitespaces).isEmpty {
                        Text("e.g. SUM(Sales[Revenue]) or DIVIDE([Profit], [Total Revenue])").font(.caption).foregroundStyle(.secondary)
                    } else if check.b("ok") {
                        Label("Result: \(check.s("text"))", systemImage: "checkmark.circle").font(.caption).foregroundStyle(.secondary)
                    } else {
                        Label(check.s("error"), systemImage: "exclamationmark.triangle").font(.caption).foregroundStyle(.red)
                    }
                }
                DisclosureGroup("Functions") {
                    Text("SUM, AVG, MIN, MAX, COUNT, DISTINCTCOUNT (Table[Column]), COUNTROWS(Table), DIVIDE(a, b), + − × ÷, [Other measure]")
                        .font(.caption).foregroundStyle(.secondary)
                }
            }
            .formStyle(.grouped)
            HStack {
                if let i = index {
                    Button("Delete", role: .destructive) { doc.run("measure_remove", ["index": i]); dismiss() }
                }
                Spacer()
                Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
                Button("Save") {
                    var a: [String: Any] = ["name": name, "formula": formula, "fmt": fmt]
                    if let i = index { a["index"] = i }
                    if doc.run("measure_save", a) != nil { dismiss() }
                }
                .keyboardShortcut(.defaultAction)
                .disabled(name.trimmingCharacters(in: .whitespaces).isEmpty || !check.b("ok"))
            }
        }
        .padding(18)
        .frame(width: 520, height: 440)
        .onAppear {
            guard !loaded else { return }
            loaded = true
            if let i = index, let m = doc.measures[safe: i] {
                name = m.s("name")
                formula = m.s("formula")
                fmt = m.s("fmt")
            }
        }
    }
}
