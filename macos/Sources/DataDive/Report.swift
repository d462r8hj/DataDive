// Window layout (sidebar, report canvas, inspector) and the report visuals.
import Charts
import SwiftUI

struct RootView: View {
    @Environment(Doc.self) private var doc
    @State private var inspector = true

    var body: some View {
        @Bindable var doc = doc
        NavigationSplitView {
            Sidebar().navigationSplitViewColumnWidth(min: 190, ideal: 220, max: 300)
        } detail: {
            Group {
                switch doc.section {
                case .report: ReportView()
                case .data(let t): DataView(table: t)
                case .model: ModelView()
                }
            }
            .inspector(isPresented: $inspector) {
                InspectorView().inspectorColumnWidth(min: 260, ideal: 300, max: 400)
            }
            .toolbar {
                ToolbarItemGroup {
                    Button { Files.getData() } label: { Label("Get Data", systemImage: "tablecells.badge.ellipsis") }.help("Get data from CSV files")
                    Menu {
                        ForEach(Array(doc.kinds.enumerated()), id: \.offset) { _, k in
                            Button { doc.addVisual(k.s("value")) } label: { Label(k.s("label"), systemImage: kindIcon(k.s("value"))) }
                        }
                    } label: { Label("Add Visual", systemImage: "plus.rectangle.on.rectangle") }
                        .help("Add a visual to the page")
                    Button { doc.editingMeasure = .some(nil) } label: { Label("New Measure", systemImage: "function") }.help("New measure")
                    Button { inspector.toggle() } label: { Label("Inspector", systemImage: "sidebar.right") }.help("Show or hide the inspector")
                }
            }
        }
        .navigationTitle(doc.info.s("name"))
        .navigationSubtitle(doc.modified ? "Edited" : "")
        .overlay(alignment: .bottom) { ToastView() }
        .sheet(item: Binding(get: { doc.editingMeasure.map { MeasureTarget(index: $0) } }, set: { if $0 == nil { doc.editingMeasure = nil } })) { t in
            MeasureEditor(index: t.index)
        }
        .onDrop(of: [.fileURL], isTargeted: nil) { providers in
            for p in providers {
                _ = p.loadObject(ofClass: URL.self) { url, _ in
                    guard let url else { return }
                    DispatchQueue.main.async {
                        switch url.pathExtension.lowercased() {
                        case "dive": Files.confirmDiscard { Files.open(url.path) }
                        case "csv", "tsv", "txt":
                            if let d = Doc.shared.run("import_csv", ["paths": [url.path]]) { Doc.shared.say("Loaded: \(d.a("added").map(\.str).joined(separator: ", "))") }
                        default: Doc.shared.say("Drop a .dive project or a CSV file", ok: false)
                        }
                    }
                }
            }
            return true
        }
    }
}

struct MeasureTarget: Identifiable {
    let index: Int?
    var id: Int { index ?? -1 }
}

func kindIcon(_ kind: String) -> String {
    switch kind {
    case "ColumnChart": return "chart.bar"
    case "BarChart": return "chart.bar.xaxis"
    case "LineChart": return "chart.xyaxis.line"
    case "AreaChart": return "chart.line.uptrend.xyaxis"
    case "Donut": return "chart.pie"
    case "Card": return "rectangle.and.text.magnifyingglass"
    case "Table": return "tablecells"
    case "Slicer": return "line.3.horizontal.decrease.circle"
    default: return "textformat"
    }
}

struct Sidebar: View {
    @Environment(Doc.self) private var doc
    @State private var renaming: Int?
    @State private var newName = ""

    var body: some View {
        let _ = doc.revision
        List(selection: Binding<String?>(get: { key(doc.section) }, set: { pick($0) })) {
            Section("Report pages") {
                ForEach(Array(doc.pages.enumerated()), id: \.offset) { i, p in
                    Label(p.s("name"), systemImage: "doc.richtext")
                        .badge(Int(p.n("visuals")))
                        .tag("page:\(i)")
                        .contextMenu {
                            Button("Rename …") { newName = p.s("name"); renaming = i }
                            Button("Duplicate") { if let d = doc.run("page_duplicate", ["index": i]) { doc.showPage(d.int("index") ?? i) } }
                            Divider()
                            Button("Delete", role: .destructive) {
                                doc.run("page_remove", ["index": i])
                                doc.showPage(max(0, min(doc.page, doc.pages.count - 1)))
                            }
                            .disabled(doc.pages.count < 2)
                        }
                }
                Button { if let d = doc.run("page_add") { doc.showPage(d.int("index") ?? 0) } } label: { Label("New Page", systemImage: "plus") }
                    .buttonStyle(.borderless)
            }
            Section("Data") {
                ForEach(doc.tables.indices, id: \.self) { i in
                    let t = doc.tables[i]
                    Label(t.s("name"), systemImage: "tablecells").badge(Int(t.n("rows"))).tag("data:\(t.s("name"))")
                        .contextMenu {
                            Button("Remove Table", role: .destructive) { doc.run("table_remove", ["table": t.s("name")]) }
                        }
                }
                Button { Files.getData() } label: { Label("Get Data …", systemImage: "plus") }.buttonStyle(.borderless)
            }
            Section("Model") {
                Label("Relationships and Measures", systemImage: "point.3.connected.trianglepath.dotted").tag("model")
            }
        }
        .alert("Rename page", isPresented: Binding(get: { renaming != nil }, set: { if !$0 { renaming = nil } })) {
            TextField("Name", text: $newName)
            Button("Rename") { if let i = renaming { doc.run("page_rename", ["index": i, "name": newName]) }; renaming = nil }
            Button("Cancel", role: .cancel) { renaming = nil }
        }
    }

    private func key(_ s: Screen) -> String {
        switch s {
        case .report: return "page:\(doc.page)"
        case .data(let t): return "data:\(t)"
        case .model: return "model"
        }
    }

    private func pick(_ k: String?) {
        guard let k else { return }
        if k.hasPrefix("page:"), let i = Int(k.dropFirst(5)) { doc.showPage(i) }
        else if k.hasPrefix("data:") { doc.section = .data(String(k.dropFirst(5))) }
        else if k == "model" { doc.section = .model }
    }
}

// MARK: - report

struct ReportView: View {
    @Environment(Doc.self) private var doc

    var body: some View {
        let _ = doc.revision
        let page = doc.pageData
        GeometryReader { geo in
            let s = max(0.3, min((geo.size.width - 48) / 1280, (geo.size.height - 48) / 720))
            ZStack {
                Color(nsColor: .underPageBackgroundColor)
                    .contentShape(Rectangle())
                    .onTapGesture { doc.selected = nil }
                PageCanvas(page: page, scale: s, interactive: true)
                    .frame(width: 1280 * s, height: 720 * s)
                    .shadow(color: .black.opacity(0.12), radius: 8, y: 2)
            }
        }
        .navigationTitle(page.s("name"))
        .onKeyPress(.delete) { if doc.selected != nil { doc.deleteSelected(); return .handled }; return .ignored }
        .onKeyPress(.deleteForward) { if doc.selected != nil { doc.deleteSelected(); return .handled }; return .ignored }
        .onKeyPress(.escape) {
            doc.selected = nil
            if !doc.info["cross"].isNull { doc.onPage("cross", ["id": 0, "index": NSNull()]) }
            return .handled
        }
        .onKeyPress(keys: [.leftArrow, .rightArrow, .upArrow, .downArrow]) { press in
            guard doc.selected != nil else { return .ignored }
            let step = press.modifiers.contains(.shift) ? 10.0 : 1.0
            switch press.key {
            case .leftArrow: doc.nudge(-step, 0)
            case .rightArrow: doc.nudge(step, 0)
            case .upArrow: doc.nudge(0, -step)
            default: doc.nudge(0, step)
            }
            return .handled
        }
        .focusable()
        .focusEffectDisabled()
    }
}

/// The page at a scale: 1 unit of the 1280 × 720 page = `scale` points.
struct PageCanvas: View {
    @Environment(Doc.self) private var doc
    let page: J
    let scale: CGFloat
    let interactive: Bool

    var body: some View {
        let theme = page["theme"]
        ZStack(alignment: .topLeading) {
            Rectangle().fill(Color(hex: theme.s("bg")))
                .onTapGesture { if interactive { doc.selected = nil } }
            ForEach(page.a("visuals"), id: \.self.idKey) { r in
                VisualBox(render: r, theme: theme, scale: scale, interactive: interactive)
            }
        }
        .frame(width: 1280 * scale, height: 720 * scale, alignment: .topLeading)
        .clipped()
        .environment(\.colorScheme, page.b("dark") ? .dark : .light)
    }
}

extension J {
    var idKey: Int { Int(self["visual"].n("id")) }
}

/// One visual: card, title, content; drag to move, handle to resize, click to select.
struct VisualBox: View {
    @Environment(Doc.self) private var doc
    let render: J
    let theme: J
    let scale: CGFloat
    let interactive: Bool
    @State private var drag: CGSize = .zero
    @State private var resize: CGSize = .zero

    var body: some View {
        let v = render["visual"]
        let id = UInt32(v.n("id"))
        let selected = interactive && doc.selected == id
        let kind = v.s("kind")
        let w = max(40, v.n("w") * scale + resize.width), h = max(24, v.n("h") * scale + resize.height)
        let framed = kind != "TextBox"
        VStack(alignment: .leading, spacing: 2 * scale) {
            if v.b("show_title") && !render.s("title").isEmpty {
                Text(render.s("title"))
                    .font(.system(size: 12 * scale, weight: .semibold))
                    .foregroundStyle(Color(hex: theme.s("text")))
                    .lineLimit(1)
            }
            VisualContent(render: render, theme: theme, scale: scale, interactive: interactive)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        .padding(framed ? 8 * scale : 2 * scale)
        .frame(width: w, height: h, alignment: .topLeading)
        .background(
            RoundedRectangle(cornerRadius: 6 * scale)
                .fill(framed ? Color(hex: theme.s("card")) : .clear)
                .overlay(RoundedRectangle(cornerRadius: 6 * scale).strokeBorder(framed ? Color(hex: theme.s("border")) : .clear))
        )
        .overlay {
            if selected {
                RoundedRectangle(cornerRadius: 6 * scale).strokeBorder(Color.accentColor, lineWidth: 2)
            }
        }
        .overlay(alignment: .bottomTrailing) {
            if selected {
                RoundedRectangle(cornerRadius: 2).fill(Color.accentColor)
                    .frame(width: 10, height: 10)
                    .offset(x: 4, y: 4)
                    .gesture(DragGesture(minimumDistance: 1, coordinateSpace: .global)
                        .onChanged { resize = $0.translation }
                        .onEnded { g in
                            resize = .zero
                            doc.onPage("visual_move", ["id": id, "w": v.n("w") + g.translation.width / scale, "h": v.n("h") + g.translation.height / scale])
                        })
                    .accessibilityLabel("Resize")
            }
        }
        .contentShape(Rectangle())
        .offset(x: v.n("x") * scale + drag.width, y: v.n("y") * scale + drag.height)
        .gesture(interactive ? DragGesture(minimumDistance: 4, coordinateSpace: .global)
            .onChanged { g in
                if doc.selected != id { doc.selected = id }
                drag = g.translation
            }
            .onEnded { g in
                drag = .zero
                doc.onPage("visual_move", ["id": id, "x": v.n("x") + g.translation.width / scale, "y": v.n("y") + g.translation.height / scale])
            } : nil)
        .simultaneousGesture(TapGesture().onEnded { if interactive { doc.selected = id } })
        .contextMenu {
            if interactive {
                Button("Duplicate") { doc.selected = id; doc.duplicateSelected() }
                Button("Copy") { doc.selected = id; doc.copySelected() }
                Button("Bring to Front") { doc.onPage("visual_order", ["id": id, "front": true]) }
                Button("Send to Back") { doc.onPage("visual_order", ["id": id, "front": false]) }
                Divider()
                Button("Delete", role: .destructive) { doc.selected = id; doc.deleteSelected() }
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(render.s("title").isEmpty ? (doc.kinds.first { $0.s("value") == kind }?.s("label") ?? kind) : render.s("title"))
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

struct VisualContent: View {
    @Environment(Doc.self) private var doc
    let render: J
    let theme: J
    let scale: CGFloat
    let interactive: Bool

    var body: some View {
        let v = render["visual"], d = render["data"]
        let kind = v.s("kind")
        let text = Color(hex: theme.s("text")), sub = Color(hex: theme.s("sub"))
        if kind == "TextBox" {
            Text(v.s("text"))
                .font(.system(size: min(34, max(12, v.n("h") * 0.42)) * scale))
                .foregroundStyle(text)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        } else if !d["error"].isNull {
            Placeholder(kind: kind, message: d.s("error"), color: sub, scale: scale)
        } else {
            switch kind {
            case "Card":
                VStack(spacing: 2 * scale) {
                    Text(d["card"].s("text"))
                        .font(.system(size: min(v.n("h") * 0.38, v.n("w") * 0.2, 44) * scale, weight: .semibold))
                        .minimumScaleFactor(0.4).lineLimit(1)
                        .foregroundStyle(text)
                    Text(d["card"].s("label")).font(.system(size: 11 * scale)).foregroundStyle(sub).lineLimit(1)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .accessibilityElement(children: .combine)
            case "Table": TableVisual(data: d, theme: theme, scale: scale)
            case "Slicer": SlicerVisual(render: render, theme: theme, scale: scale, interactive: interactive)
            case "Donut": DonutVisual(render: render, theme: theme, scale: scale, interactive: interactive)
            default: AxisChart(render: render, theme: theme, scale: scale, interactive: interactive)
            }
        }
    }
}

struct Placeholder: View {
    let kind: String
    let message: String
    let color: Color
    let scale: CGFloat
    var body: some View {
        VStack(spacing: 6 * scale) {
            Image(systemName: kindIcon(kind)).font(.system(size: 26 * scale)).foregroundStyle(color.opacity(0.6))
            Text(message).font(.system(size: 11 * scale)).foregroundStyle(color).multilineTextAlignment(.center)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .padding(4)
    }
}

// MARK: - charts

struct Point: Identifiable {
    let series: String
    let seriesIndex: Int
    let label: String
    let index: Int
    let value: Double
    let text: String
    var id: String { "\(seriesIndex)-\(index)" }
}

struct AxisChart: View {
    @Environment(Doc.self) private var doc
    let render: J
    let theme: J
    let scale: CGFloat
    let interactive: Bool

    var body: some View {
        let v = render["visual"], d = render["data"]
        let kind = v.s("kind")
        let labels = d.a("labels").map(\.str)
        let series = d.a("series")
        let colors = render.a("colors").map { Color(hex: $0.str) }
        let names = series.map { $0.s("name") }
        let selected = render["selected"].int
        let points: [Point] = series.enumerated().flatMap { si, s in
            s.a("values").enumerated().compactMap { i, x in
                x.num.map { Point(series: s.s("name"), seriesIndex: si, label: i < labels.count ? labels[i] : "", index: i, value: $0, text: s.a("text")[safe: i]?.str ?? "") }
            }
        }
        let axis = d["axis"]
        let ticks = axis.a("ticks").map { ($0.n("value"), $0.s("label")) }
        let showLabels = v.b("labels")
        let sub = Color(hex: theme.s("sub")), grid = Color(hex: theme.s("grid"))
        let fontSize = 9.5 * scale
        if labels.isEmpty || series.isEmpty {
            Placeholder(kind: kind, message: "No data for the current filters", color: sub, scale: scale)
        } else {
            Chart(points) { p in
                let dim = selected != nil && selected != p.index
                switch kind {
                case "BarChart":
                    BarMark(x: .value("Value", p.value), y: .value("Category", p.label))
                        .foregroundStyle(by: .value("Series", p.series))
                        .position(by: .value("Series", p.series))
                        .opacity(dim ? 0.35 : 1)
                        .annotation(position: .trailing) { if showLabels { Text(p.text).font(.system(size: fontSize)).foregroundStyle(sub) } }
                case "LineChart":
                    LineMark(x: .value("Category", p.label), y: .value("Value", p.value))
                        .foregroundStyle(by: .value("Series", p.series))
                        .interpolationMethod(.monotone)
                        .annotation(position: .top) { if showLabels { Text(p.text).font(.system(size: fontSize)).foregroundStyle(sub) } }
                    if selected == p.index {
                        PointMark(x: .value("Category", p.label), y: .value("Value", p.value)).foregroundStyle(by: .value("Series", p.series))
                    }
                case "AreaChart":
                    AreaMark(x: .value("Category", p.label), y: .value("Value", p.value), stacking: .unstacked)
                        .foregroundStyle(by: .value("Series", p.series))
                        .opacity(0.35)
                        .interpolationMethod(.monotone)
                    LineMark(x: .value("Category", p.label), y: .value("Value", p.value))
                        .foregroundStyle(by: .value("Series", p.series))
                        .interpolationMethod(.monotone)
                        .annotation(position: .top) { if showLabels { Text(p.text).font(.system(size: fontSize)).foregroundStyle(sub) } }
                default:
                    BarMark(x: .value("Category", p.label), y: .value("Value", p.value))
                        .foregroundStyle(by: .value("Series", p.series))
                        .position(by: .value("Series", p.series))
                        .opacity(dim ? 0.35 : 1)
                        .annotation(position: .top) { if showLabels { Text(p.text).font(.system(size: fontSize)).foregroundStyle(sub) } }
                }
            }
            .chartForegroundStyleScale(domain: names, range: Array(colors.prefix(max(1, names.count))))
            .chartLegend(names.count > 1 ? .visible : .hidden)
            .chartLegend(position: .top, alignment: .leading)
            .modifier(ValueAxis(horizontal: kind == "BarChart", lo: axis.n("min"), hi: axis.n("max"), ticks: ticks, color: sub, grid: grid, size: fontSize))
            .modifier(CategoryAxis(horizontal: kind == "BarChart", labels: labels, width: v.n("w") * scale, color: sub, size: fontSize))
            .chartOverlay { proxy in
                GeometryReader { geo in
                    Rectangle().fill(.clear).contentShape(Rectangle())
                        .onTapGesture { loc in
                            guard interactive, let frame = proxy.plotFrame else { return }
                            let origin = geo[frame].origin
                            let label: String? = kind == "BarChart" ? proxy.value(atY: loc.y - origin.y) : proxy.value(atX: loc.x - origin.x)
                            doc.selected = UInt32(v.n("id"))
                            if let label, let i = labels.firstIndex(of: label) {
                                doc.onPage("cross", ["id": v.n("id"), "index": i])
                            }
                        }
                }
            }
            .accessibilityLabel(render.s("title"))
        }
    }
}

struct ValueAxis: ViewModifier {
    let horizontal: Bool
    let lo: Double
    let hi: Double
    let ticks: [(Double, String)]
    let color: Color
    let grid: Color
    let size: CGFloat

    func body(content: Content) -> some View {
        let marks = AxisMarks(values: ticks.map(\.0)) { value in
            AxisGridLine().foregroundStyle(grid)
            AxisValueLabel {
                if let x = value.as(Double.self) {
                    Text(ticks.min(by: { abs($0.0 - x) < abs($1.0 - x) })?.1 ?? "").font(.system(size: size)).foregroundStyle(color)
                }
            }
        }
        if horizontal {
            content.chartXScale(domain: lo...max(hi, lo + 1)).chartXAxis { marks }
        } else {
            content.chartYScale(domain: lo...max(hi, lo + 1)).chartYAxis { marks }
        }
    }
}

struct CategoryAxis: ViewModifier {
    let horizontal: Bool
    let labels: [String]
    let width: CGFloat
    let color: Color
    let size: CGFloat

    func body(content: Content) -> some View {
        // only as many labels as fit next to each other
        let longest = CGFloat(labels.map(\.count).max() ?? 1) * size * 0.6 + size
        let fit = horizontal ? labels.count : max(1, Int(width / max(longest, 1)))
        let step = max(1, Int(ceil(Double(labels.count) / Double(fit))))
        let shown = labels.enumerated().filter { $0.offset % step == 0 }.map(\.element)
        let marks = AxisMarks(position: horizontal ? .leading : .bottom, values: shown) { _ in
            AxisValueLabel().font(.system(size: size)).foregroundStyle(color)
        }
        if horizontal { content.chartYAxis { marks } } else { content.chartXAxis { marks } }
    }
}

extension Array {
    subscript(safe i: Int) -> Element? { i >= 0 && i < count ? self[i] : nil }
}

struct DonutVisual: View {
    @Environment(Doc.self) private var doc
    let render: J
    let theme: J
    let scale: CGFloat
    let interactive: Bool
    @State private var angle: Double?

    var body: some View {
        let v = render["visual"], d = render["data"]
        let labels = d.a("labels").map(\.str)
        let s0 = d.a("series").first ?? J(nil)
        let values = s0.a("values").map { max(0, $0.num ?? 0) }
        let total = values.reduce(0, +)
        let colors = render.a("colors").map { Color(hex: $0.str) }
        let selected = render["selected"].int
        let text = Color(hex: theme.s("text")), sub = Color(hex: theme.s("sub"))
        if total <= 0 {
            Placeholder(kind: "Donut", message: "No positive values to show", color: sub, scale: scale)
        } else {
            HStack(spacing: 8 * scale) {
                Chart(Array(values.enumerated()), id: \.offset) { i, x in
                    SectorMark(angle: .value("Value", x), innerRadius: .ratio(0.6), angularInset: 1)
                        .foregroundStyle(colors[i % max(1, colors.count)])
                        .opacity(selected != nil && selected != i ? 0.35 : 1)
                }
                .chartAngleSelection(value: $angle)
                .chartBackground { _ in
                    Text(s0.a("text").isEmpty ? "" : formatTotal(total, s0))
                        .font(.system(size: 12 * scale, weight: .semibold)).foregroundStyle(text)
                }
                .onChange(of: angle) { _, a in
                    guard interactive, let a else { return }
                    var acc = 0.0
                    for (i, x) in values.enumerated() {
                        acc += x
                        if a <= acc { doc.selected = UInt32(v.n("id")); doc.onPage("cross", ["id": v.n("id"), "index": i]); break }
                    }
                    angle = nil
                }
                VStack(alignment: .leading, spacing: 3 * scale) {
                    ForEach(Array(labels.enumerated().prefix(12)), id: \.offset) { i, l in
                        Button {
                            if interactive { doc.selected = UInt32(v.n("id")); doc.onPage("cross", ["id": v.n("id"), "index": i]) }
                        } label: {
                            HStack(spacing: 4 * scale) {
                                Circle().fill(colors[i % max(1, colors.count)]).frame(width: 7 * scale, height: 7 * scale)
                                Text(l).lineLimit(1).foregroundStyle(sub)
                                Text(String(format: "%.0f%%", values[safe: i].map { $0 / total * 100 } ?? 0)).foregroundStyle(text)
                            }
                            .font(.system(size: 10 * scale))
                        }
                        .buttonStyle(.plain)
                    }
                }
                .frame(maxWidth: min(150 * scale, 1000), alignment: .leading)
            }
        }
    }

    private func formatTotal(_ total: Double, _ s: J) -> String {
        (try? Core.call("format_number", ["value": total, "fmt": s["fmt"].raw]))?.str ?? ""
    }
}

struct TableVisual: View {
    let data: J
    let theme: J
    let scale: CGFloat

    var body: some View {
        let headers = data.a("headers").map(\.str)
        let numeric = data.a("numeric_cols").map(\.bool)
        let rows = data.a("rows")
        let text = Color(hex: theme.s("text")), grid = Color(hex: theme.s("grid"))
        let fs = 11 * scale
        VStack(spacing: 0) {
            row(headers, numeric: numeric, color: text, size: fs, bold: true)
                .background(grid.opacity(0.7))
            ScrollView {
                LazyVStack(spacing: 0) {
                    ForEach(Array(rows.enumerated()), id: \.offset) { i, r in
                        row(r.items.map(\.str), numeric: numeric, color: text, size: fs, bold: false)
                            .background(i % 2 == 1 ? grid.opacity(0.4) : .clear)
                    }
                }
            }
        }
    }

    private func row(_ cells: [String], numeric: [Bool], color: Color, size: CGFloat, bold: Bool) -> some View {
        HStack(spacing: 0) {
            ForEach(Array(cells.enumerated()), id: \.offset) { i, c in
                Text(c)
                    .font(.system(size: size, weight: bold ? .semibold : .regular))
                    .lineLimit(1)
                    .foregroundStyle(color)
                    .frame(maxWidth: .infinity, alignment: numeric[safe: i] == true ? .trailing : .leading)
                    .padding(.horizontal, 6 * scale)
            }
        }
        .frame(height: (bold ? 26 : 22) * scale)
    }
}

struct SlicerVisual: View {
    @Environment(Doc.self) private var doc
    let render: J
    let theme: J
    let scale: CGFloat
    let interactive: Bool

    var body: some View {
        let v = render["visual"]
        let sel = Set(v.a("slicer_sel").map(\.str))
        let color = render.a("colors").first.map { Color(hex: $0.str) } ?? .accentColor
        let text = Color(hex: theme.s("text")), sub = Color(hex: theme.s("sub"))
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                ForEach(render["data"].a("choices").map(\.str), id: \.self) { c in
                    let on = sel.contains(c)
                    Button {
                        if interactive { doc.selected = UInt32(v.n("id")); doc.onPage("slicer_toggle", ["id": v.n("id"), "value": c]) }
                    } label: {
                        HStack(spacing: 6 * scale) {
                            Image(systemName: on ? "checkmark.square.fill" : "square")
                                .foregroundStyle(on ? color : sub)
                            Text(c).lineLimit(1).foregroundStyle(sel.isEmpty || on ? text : sub)
                        }
                        .font(.system(size: 11.5 * scale))
                        .frame(maxWidth: .infinity, minHeight: 22 * scale, alignment: .leading)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityAddTraits(on ? .isSelected : [])
                }
            }
        }
    }
}

struct ToastView: View {
    @Environment(Doc.self) private var doc

    var body: some View {
        if let t = doc.toast {
            Label(t.text, systemImage: t.ok ? "checkmark.circle.fill" : "exclamationmark.triangle.fill")
                .padding(.horizontal, 14).padding(.vertical, 8)
                .background(.regularMaterial, in: Capsule())
                .padding(.bottom, 16)
                .frame(maxWidth: 700)
                .task(id: t.id) {
                    AccessibilityNotification.Announcement(t.text).post()
                    try? await Task.sleep(for: .seconds(t.ok ? 3 : 6))
                    if doc.toast?.id == t.id { withAnimation { doc.toast = nil } }
                }
        }
    }
}
