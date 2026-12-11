// App, menus, files and the test mode.
//
// DataDive [file.dive]       open a project (default: the sample project)
// DataDive --screenshot f    write a PNG of the window and quit. DATADIVE_VIEW picks the screen
//                            (report, data, model, measure, fields), DATADIVE_PAGE the page,
//                            DATADIVE_SELECT the index of a visual to select.
import AppKit
import SwiftUI
import UniformTypeIdentifiers

@main
struct DataDiveApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) var delegate
    @State private var doc = Doc.shared

    init() { DS.configure(for: .dataDive) }

    var body: some Scene {
        WindowGroup("DataDive", id: "main") {
            RootView()
                .environment(doc)
                .tint(DS.Color.accent)
                .frame(minWidth: 1000, minHeight: 620)
        }
        .defaultSize(width: 1480, height: 900)
        .commands { DataDiveCommands(doc: doc) }
    }
}

struct DataDiveCommands: Commands {
    let doc: Doc
    @Environment(\.openWindow) private var openWindow

    var body: some Commands {
        let _ = WindowOpener.remember(openWindow)
        CommandGroup(replacing: .newItem) {
            Button("New Report") { Files.confirmDiscard { doc.run("new"); doc.showPage(0) } }.keyboardShortcut("n")
            Button("Open …") { Files.openDialog() }.keyboardShortcut("o")
            Button("Open Sample") { Files.confirmDiscard { doc.run("sample"); doc.showPage(0) } }
            Divider()
            Button("Get Data …") { Files.getData() }.keyboardShortcut("g", modifiers: [.command, .shift])
            Button("Import Report Layout (.pbix) …") { Files.importLayout() }
        }
        CommandGroup(replacing: .saveItem) {
            Button("Save") { Files.save(ask: false) }.keyboardShortcut("s")
            Button("Save As …") { Files.save(ask: true) }.keyboardShortcut("s", modifiers: [.command, .shift])
            Button("Export Page as PNG …") { Files.exportPNG() }.keyboardShortcut("e")
        }
        CommandGroup(replacing: .undoRedo) {
            Button("Undo") { if Files.typing { NSApp.sendAction(Selector(("undo:")), to: nil, from: nil) } else { doc.run("undo") } }
                .keyboardShortcut("z")
            Button("Redo") { if Files.typing { NSApp.sendAction(Selector(("redo:")), to: nil, from: nil) } else { doc.run("redo") } }
                .keyboardShortcut("z", modifiers: [.command, .shift])
        }
        CommandGroup(replacing: .pasteboard) {
            Button("Cut") { if Files.typing { NSApp.sendAction(#selector(NSText.cut(_:)), to: nil, from: nil) } else { doc.copySelected(); doc.deleteSelected() } }
                .keyboardShortcut("x")
            Button("Copy") { if Files.typing { NSApp.sendAction(#selector(NSText.copy(_:)), to: nil, from: nil) } else { doc.copySelected() } }
                .keyboardShortcut("c")
            Button("Paste") { if Files.typing { NSApp.sendAction(#selector(NSText.paste(_:)), to: nil, from: nil) } else { doc.paste() } }
                .keyboardShortcut("v")
            Button("Duplicate") { doc.duplicateSelected() }.keyboardShortcut("d").disabled(doc.selected == nil)
            Button("Select All") { NSApp.sendAction(#selector(NSText.selectAll(_:)), to: nil, from: nil) }.keyboardShortcut("a")
        }
        CommandMenu("Insert") {
            ForEach(Array(doc.kinds.enumerated()), id: \.offset) { i, k in
                if i < 9 {
                    Button(k.s("label")) { doc.addVisual(k.s("value")) }
                        .keyboardShortcut(KeyEquivalent(Character("\(i + 1)")), modifiers: [.command, .option])
                } else {
                    Button(k.s("label")) { doc.addVisual(k.s("value")) }
                }
            }
            Divider()
            Button("New Page") { if let d = doc.run("page_add") { doc.showPage(d.int("index") ?? 0) } }
                .keyboardShortcut("n", modifiers: [.command, .shift])
            Button("New Measure …") { doc.editingMeasure = .some(nil) }.keyboardShortcut("m", modifiers: [.command, .shift])
        }
        CommandGroup(after: .sidebar) {
            Button("Report") { doc.section = .report }.keyboardShortcut("1")
            Button("Data") { if let t = doc.tables.first { doc.section = .data(t.s("name")) } }.keyboardShortcut("2")
            Button("Model") { doc.section = .model }.keyboardShortcut("3")
            Divider()
        }
        CommandGroup(replacing: .help) {
            Link("DataDive on GitHub", destination: URL(string: "https://github.com/d462r8hj/DataDive")!)
        }
    }
}

extension J {
    func int(_ key: String) -> Int? { self[key].int }
}

/// AppKit opens no window when the app starts with files to open; then one is opened here.
@MainActor
enum WindowOpener {
    private static var action: OpenWindowAction?
    static func remember(_ a: OpenWindowAction) { if action == nil { action = a } }
    static func ensure() {
        if NSApp.windows.contains(where: { $0.isVisible && $0.frame.width > 400 }) { return }
        action?(id: "main")
    }
}

// MARK: - Files

@MainActor
enum Files {
    static var typing: Bool { NSApp.keyWindow?.firstResponder is NSTextView }

    static func confirmDiscard(_ then: () -> Void) {
        guard Doc.shared.modified else { then(); return }
        let a = NSAlert()
        a.messageText = "Save changes to the report?"
        a.informativeText = "Your changes are lost if you don't save them."
        a.addButton(withTitle: "Save")
        a.addButton(withTitle: "Cancel")
        a.addButton(withTitle: "Don't Save")
        switch a.runModal() {
        case .alertFirstButtonReturn: if save(ask: false) { then() }
        case .alertThirdButtonReturn: then()
        default: break
        }
    }

    static func openDialog() {
        confirmDiscard {
            let p = NSOpenPanel()
            p.allowedContentTypes = [UTType(filenameExtension: "dive") ?? .json]
            if p.runModal() == .OK, let url = p.url { open(url.path) }
        }
    }

    static func open(_ path: String) {
        let doc = Doc.shared
        if doc.run("open", ["path": path]) != nil {
            NSDocumentController.shared.noteNewRecentDocumentURL(URL(fileURLWithPath: path))
            doc.showPage(0)
            doc.say("Opened \((path as NSString).lastPathComponent)")
        }
    }

    @discardableResult
    static func save(ask: Bool) -> Bool {
        let doc = Doc.shared
        var path = ask ? nil : doc.path
        if path == nil {
            let p = NSSavePanel()
            p.nameFieldStringValue = "\(doc.info.s("name")).dive"
            p.allowedContentTypes = [UTType(filenameExtension: "dive") ?? .json]
            guard p.runModal() == .OK, let url = p.url else { return false }
            path = url.path
        }
        guard let path, doc.run("save", ["path": path]) != nil else { return false }
        doc.say("Saved \((path as NSString).lastPathComponent)")
        return true
    }

    static func getData() {
        let p = NSOpenPanel()
        p.allowsMultipleSelection = true
        p.allowedContentTypes = ["csv", "tsv", "txt"].compactMap { UTType(filenameExtension: $0) }
        guard p.runModal() == .OK, !p.urls.isEmpty else { return }
        let doc = Doc.shared
        if let d = doc.run("import_csv", ["paths": p.urls.map(\.path)]) {
            let added = d.a("added").map(\.str)
            if let last = added.last { doc.section = .data(last) }
            doc.say("Loaded: \(added.joined(separator: ", "))")
        }
    }

    static func importLayout() {
        let p = NSOpenPanel()
        p.allowedContentTypes = [UTType(filenameExtension: "pbix") ?? .data]
        guard p.runModal() == .OK, let url = p.url else { return }
        let doc = Doc.shared
        if let d = doc.run("import_pbix", ["path": url.path]) {
            doc.showPage(d.int("first") ?? 0)
            doc.say(d.s("message"))
        }
    }

    static func exportPNG() {
        let doc = Doc.shared
        let p = NSSavePanel()
        p.nameFieldStringValue = "\(doc.pageData.s("name")).png"
        p.allowedContentTypes = [.png]
        guard p.runModal() == .OK, let url = p.url else { return }
        let renderer = ImageRenderer(content: PageCanvas(page: doc.pageData, scale: 1, interactive: false).environment(doc).frame(width: 1280, height: 720))
        renderer.scale = 2
        guard let image = renderer.nsImage, let tiff = image.tiffRepresentation,
              let png = NSBitmapImageRep(data: tiff)?.representation(using: .png, properties: [:]) else {
            doc.say("Could not draw the page", ok: false)
            return
        }
        do {
            try png.write(to: url)
            doc.say("Exported \(url.lastPathComponent)")
        } catch {
            doc.say(error.localizedDescription, ok: false)
        }
    }
}

// MARK: - App delegate

final class AppDelegate: NSObject, NSApplicationDelegate {
    private var screenshotPath: String?

    func applicationWillFinishLaunching(_ notification: Notification) {
        let args = CommandLine.arguments
        if let i = args.firstIndex(of: "--screenshot"), i + 1 < args.count {
            screenshotPath = args[i + 1]
            NSApp.setActivationPolicy(.accessory)
        }
    }

    @MainActor
    func applicationDidFinishLaunching(_ notification: Notification) {
        let doc = Doc.shared
        doc.start()
        let args = CommandLine.arguments.dropFirst()
        if let f = args.first(where: { $0.hasSuffix(".dive") }) { Files.open(f) }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) { WindowOpener.ensure() }
        if let path = screenshotPath {
            let env = ProcessInfo.processInfo.environment
            if let p = env["DATADIVE_PAGE"].flatMap(Int.init) { doc.showPage(p) }
            if let s = env["DATADIVE_SELECT"].flatMap(Int.init), s < doc.visuals.count {
                doc.selected = UInt32(doc.visuals[s]["visual"].n("id"))
            }
            switch env["DATADIVE_VIEW"] ?? "" {
            case "data": doc.section = .data(doc.tables.first?.s("name") ?? "")
            case "model": doc.section = .model
            case "measure": doc.section = .model; doc.editingMeasure = .some(0)
            case "fields": InspectorState.shared.tab = .fields
            default: break
            }
            scheduleScreenshot(path)
        }
    }

    @MainActor
    func application(_ application: NSApplication, open urls: [URL]) {
        if let u = urls.first(where: { $0.pathExtension == "dive" }) { Files.confirmDiscard { Files.open(u.path) } }
        WindowOpener.ensure()
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }

    @MainActor
    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        var reply = NSApplication.TerminateReply.terminateCancel
        Files.confirmDiscard { reply = .terminateNow }
        return reply
    }

    private static func windowImage(_ window: NSWindow) -> CGImage? {
        typealias Capture = @convention(c) (CGRect, UInt32, UInt32, UInt32) -> Unmanaged<CGImage>?
        guard let handle = dlopen("/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics", RTLD_NOW),
              let sym = dlsym(handle, "CGWindowListCreateImage") else { return nil }
        let capture = unsafeBitCast(sym, to: Capture.self)
        return capture(.null, 1 << 3, UInt32(window.windowNumber), (1 << 0) | (1 << 3))?.takeRetainedValue()
    }

    @MainActor
    private func scheduleScreenshot(_ path: String) {
        DispatchQueue.main.asyncAfter(deadline: .now() + 3) {
            let main = NSApp.windows.first { $0.isVisible && $0.contentView != nil && $0.frame.width > 400 }
            let window = main?.attachedSheet ?? main
            var ok = false
            if let window, let cg = Self.windowImage(window),
               let data = NSBitmapImageRep(cgImage: cg).representation(using: .png, properties: [:]) {
                ok = (try? data.write(to: URL(fileURLWithPath: path))) != nil
            }
            if ok { print("wrote \(path)") } else { FileHandle.standardError.write(Data("screenshot failed\n".utf8)) }
            exit(ok ? 0 : 1)
        }
    }
}
