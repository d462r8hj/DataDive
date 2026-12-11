// Bridge to the Rust core (dd_call / dd_free, see docs/core-api.md) and the window's state.
import CDataDive
import Foundation
import Observation
import SwiftUI

// MARK: - JSON

/// Read-only view of a JSON value from the core.
struct J {
    let raw: Any

    init(_ raw: Any?) { self.raw = raw ?? NSNull() }

    var dict: [String: Any]? { raw as? [String: Any] }
    var isObject: Bool { raw is [String: Any] }
    var isNull: Bool { raw is NSNull }
    subscript(_ key: String) -> J { J(dict?[key]) }
    subscript(_ i: Int) -> J { let a = (raw as? [Any]) ?? []; return J(i < a.count ? a[i] : nil) }

    var str: String {
        if let s = raw as? String { return s }
        if let n = raw as? NSNumber, CFGetTypeID(n) != CFBooleanGetTypeID() { return n.stringValue }
        return ""
    }
    var num: Double? { (raw as? NSNumber).flatMap { CFGetTypeID($0) == CFBooleanGetTypeID() ? nil : $0.doubleValue } }
    var bool: Bool { (raw as? Bool) ?? false }
    var int: Int? { (raw as? NSNumber)?.intValue }
    func s(_ key: String) -> String { self[key].str }
    func b(_ key: String) -> Bool { self[key].bool }
    func n(_ key: String) -> Double { self[key].num ?? 0 }
    func a(_ key: String) -> [J] { self[key].items }
    var items: [J] { ((raw as? [Any]) ?? []).map { J($0) } }
    var strings: [String] { items.map(\.str) }
    /// Identity of a named item (table, column, measure) in lists.
    var nameKey: String { s("name") }
}

enum Core {
    struct Failure: LocalizedError {
        let message: String
        var errorDescription: String? { message }
    }

    @discardableResult
    static func call(_ cmd: String, _ args: [String: Any] = [:]) throws -> J {
        var req = args
        req["cmd"] = cmd
        let data = try JSONSerialization.data(withJSONObject: req)
        let text = String(decoding: data, as: UTF8.self)
        guard let raw = text.withCString({ dd_call($0) }) else { throw Failure(message: "No answer from the core") }
        defer { dd_free(raw) }
        let answer = String(cString: raw)
        guard let obj = try JSONSerialization.jsonObject(with: Data(answer.utf8), options: [.fragmentsAllowed]) as? [String: Any] else {
            throw Failure(message: "Invalid answer from the core")
        }
        if obj["ok"] as? Bool == true { return J(obj["data"]) }
        throw Failure(message: obj["error"] as? String ?? "?")
    }
}

extension Color {
    /// "#RRGGBB"
    init(hex: String) {
        let v = UInt32(hex.trimmingCharacters(in: CharacterSet(charactersIn: "#")), radix: 16) ?? 0
        self.init(red: Double((v >> 16) & 0xFF) / 255, green: Double((v >> 8) & 0xFF) / 255, blue: Double(v & 0xFF) / 255)
    }
}

// MARK: - State

enum Screen: Hashable {
    case report
    case data(String)
    case model
}

struct Toast: Equatable {
    let text: String
    let ok: Bool
    let id = UUID()
}

@MainActor @Observable
final class Doc {
    static let shared = Doc()

    var info = J(nil)
    var types = J(nil)
    var page = 0
    var pageData = J(nil)
    var section: Screen = .report
    var selected: UInt32?
    var toast: Toast?
    var editingMeasure: Int?? = nil
    var clipboard: [String: Any]?
    /// Bumped on every change, so views that read the core rebuild.
    var revision = 0

    var pages: [J] { info.a("pages") }
    var tables: [J] { info.a("tables") }
    var measures: [J] { info.a("measures") }
    var modified: Bool { info.b("modified") }
    var path: String? { let p = info.s("path"); return p.isEmpty ? nil : p }
    var visuals: [J] { pageData.a("visuals") }
    var selectedVisual: J? { visuals.first { UInt32($0["visual"].n("id")) == selected } }
    var kinds: [J] { types.a("kinds") }

    func say(_ text: String, ok: Bool = true) { toast = Toast(text: text, ok: ok) }

    func start() {
        types = (try? Core.call("types")) ?? J(nil)
        refresh()
    }

    func refresh() {
        info = (try? Core.call("info")) ?? J(nil)
        page = min(page, max(0, pages.count - 1))
        pageData = (try? Core.call("page", ["index": page])) ?? J(nil)
        if let s = selected, !visuals.contains(where: { UInt32($0["visual"].n("id")) == s }) { selected = nil }
        if case .data(let t) = section, !tables.contains(where: { $0.s("name") == t }) { section = .report }
        revision += 1
    }

    /// Run a command; refresh afterwards. Errors become a toast.
    @discardableResult
    func run(_ cmd: String, _ args: [String: Any] = [:]) -> J? {
        do {
            let d = try Core.call(cmd, args)
            refresh()
            return d
        } catch {
            say(error.localizedDescription, ok: false)
            return nil
        }
    }

    /// Run a command on the current page.
    @discardableResult
    func onPage(_ cmd: String, _ args: [String: Any] = [:]) -> J? {
        var a = args
        a["page"] = page
        return run(cmd, a)
    }

    func showPage(_ i: Int) {
        page = i
        selected = nil
        section = .report
        _ = try? Core.call("cross", ["page": i, "id": 0, "index": NSNull()])
        refresh()
    }

    func addVisual(_ kind: String) {
        section = .report
        if let d = onPage("visual_add", ["kind": kind]) { selected = UInt32(d.n("id")) }
    }

    func updateVisual(_ change: (inout [String: Any]) -> Void) {
        guard var v = selectedVisual?["visual"].dict else { return }
        change(&v)
        onPage("visual_update", ["visual": v])
    }

    func deleteSelected() {
        guard let id = selected else { return }
        onPage("visual_remove", ["id": id])
        selected = nil
    }

    func duplicateSelected() {
        guard let id = selected, let d = onPage("visual_duplicate", ["id": id]) else { return }
        selected = UInt32(d.n("id"))
    }

    func copySelected() { clipboard = selectedVisual?["visual"].dict }

    func paste() {
        guard let v = clipboard, let d = onPage("visual_paste", ["visual": v]) else { return }
        selected = UInt32(d.n("id"))
    }

    func nudge(_ dx: Double, _ dy: Double) {
        guard let v = selectedVisual?["visual"] else { return }
        onPage("visual_move", ["id": v.n("id"), "x": v.n("x") + dx, "y": v.n("y") + dy])
    }
}

/// Table name as it has to appear in a formula (same rule as the core).
func quoteTable(_ t: String) -> String {
    t.allSatisfy { $0.isLetter || $0.isNumber || $0 == "_" } ? t : "'\(t)'"
}
