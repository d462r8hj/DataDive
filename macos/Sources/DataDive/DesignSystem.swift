// Generiert aus tokens/tokens.json von generator/generate.py. Nicht von Hand ändern.
// Design System 1.1.0.
// Einbinden: Datei ins Target kopieren. Beim Start einmal `DS.configure(for: .recipeJournal)` o. Ä.
import SwiftUI
#if canImport(AppKit)
import AppKit
#elseif canImport(UIKit)
import UIKit
#endif

/// Eine Farbe in vier Erscheinungen (hell, dunkel, je mit „Kontrast erhöhen“), als Hex für Tests.
public struct DSShade: Sendable, Equatable {
    public let light: String, dark: String, lightHC: String, darkHC: String
    public var color: SwiftUI.Color { SwiftUI.Color(dsShade: self) }
}

public enum DS {
    /// Profil der App: Akzent, Grundton, Titelschrift.
    public struct Theme: Sendable {
        public var accent: Accent, neutral: Neutral, typeface: Typeface
        public static let standard = Theme(accent: .standard, neutral: .slate, typeface: .system)
    }
    public enum App: String, CaseIterable, Sendable {
        case kintree = "kintree"
        case recipeJournal = "recipe-journal"
        case openDock = "opendock"
        case dataDive = "datadive"
        case vermoegenstracker = "vermoegenstracker"
        case ironNote = "ironnote"
        public var theme: Theme {
            switch self {
            case .kintree: return Theme(accent: .standard, neutral: .slate, typeface: .system)
            case .recipeJournal: return Theme(accent: .paprika, neutral: .warm, typeface: .serif)
            case .openDock: return Theme(accent: .standard, neutral: .slate, typeface: .system)
            case .dataDive: return Theme(accent: .teal, neutral: .slate, typeface: .system)
            case .vermoegenstracker: return Theme(accent: .standard, neutral: .slate, typeface: .system)
            case .ironNote: return Theme(accent: .standard, neutral: .slate, typeface: .system)
            }
        }
    }
    nonisolated(unsafe) public static var theme: Theme = .standard
    /// Einmal beim Start aufrufen. Zusätzlich `AccentColor` im Asset-Katalog auf `accent` setzen.
    public static func configure(for app: App) { theme = app.theme }

    public enum Typeface: Sendable { case system, serif }

    /// Grundtöne (neutrale Rollen).
    public struct Neutral: Sendable {
        public let canvas, card, sidebar, hover, fill, border, text, textSecondary, textTertiary: DSShade
        public static let slate = Neutral(
            canvas: DSShade(light: "#F8FAFC", dark: "#0F172A", lightHC: "#F8FAFC", darkHC: "#0F172A"),
            card: DSShade(light: "#FFFFFF", dark: "#1E293B", lightHC: "#FFFFFF", darkHC: "#1E293B"),
            sidebar: DSShade(light: "#F3F4F6", dark: "#0B1220", lightHC: "#F3F4F6", darkHC: "#0B1220"),
            hover: DSShade(light: "#F1F5F9", dark: "#273449", lightHC: "#F1F5F9", darkHC: "#273449"),
            fill: DSShade(light: "#E2E8F0", dark: "#334155", lightHC: "#E2E8F0", darkHC: "#334155"),
            border: DSShade(light: "#E2E8F0", dark: "#334155", lightHC: "#94A3B8", darkHC: "#64748B"),
            text: DSShade(light: "#0F172A", dark: "#F1F5F9", lightHC: "#000000", darkHC: "#FFFFFF"),
            textSecondary: DSShade(light: "#4B5A70", dark: "#A3B1C4", lightHC: "#1E293B", darkHC: "#E2E8F0"),
            textTertiary: DSShade(light: "#64748B", dark: "#8494AA", lightHC: "#334155", darkHC: "#CBD5E1"))
        public static let warm = Neutral(
            canvas: DSShade(light: "#FCF9F5", dark: "#1E1B19", lightHC: "#FCF9F5", darkHC: "#1E1B19"),
            card: DSShade(light: "#FFFDFA", dark: "#2C2824", lightHC: "#FFFDFA", darkHC: "#2C2824"),
            sidebar: DSShade(light: "#F3ECE3", dark: "#26221F", lightHC: "#F3ECE3", darkHC: "#26221F"),
            hover: DSShade(light: "#F1E9DF", dark: "#38322D", lightHC: "#F1E9DF", darkHC: "#38322D"),
            fill: DSShade(light: "#EEE6DC", dark: "#433C36", lightHC: "#EEE6DC", darkHC: "#433C36"),
            border: DSShade(light: "#E6DCD0", dark: "#3E3833", lightHC: "#A8988A", darkHC: "#7A6E63"),
            text: DSShade(light: "#2C2520", dark: "#EEE6DE", lightHC: "#140F0B", darkHC: "#FFFFFF"),
            textSecondary: DSShade(light: "#6B5E53", dark: "#B8AB9E", lightHC: "#3D332B", darkHC: "#F0E8E0"),
            textTertiary: DSShade(light: "#7D6F63", dark: "#A0927F", lightHC: "#54483E", darkHC: "#D6CBBF"))
    }

    /// Akzent-Sets.
    public struct Accent: Sendable {
        public let accent: DSShade, accentStrong: DSShade, link: DSShade, selection: DSShade
        public static let standard = Accent(
            accent: DSShade(light: "#2563EB", dark: "#3B82F6", lightHC: "#1D4ED8", darkHC: "#60A5FA"),
            accentStrong: DSShade(light: "#2563EB", dark: "#2563EB", lightHC: "#1D4ED8", darkHC: "#1D4ED8"),
            link: DSShade(light: "#2563EB", dark: "#60A5FA", lightHC: "#1D4ED8", darkHC: "#93C5FD"),
            selection: DSShade(light: "#2563EB21", dark: "#3B82F647", lightHC: "#1D4ED821", darkHC: "#60A5FA47"))
        public static let paprika = Accent(
            accent: DSShade(light: "#C43E28", dark: "#EC684E", lightHC: "#A3301C", darkHC: "#F59A86"),
            accentStrong: DSShade(light: "#B23A24", dark: "#B23A24", lightHC: "#93291A", darkHC: "#93291A"),
            link: DSShade(light: "#B23A24", dark: "#F08A73", lightHC: "#93291A", darkHC: "#F8B4A5"),
            selection: DSShade(light: "#C43E2821", dark: "#EC684E47", lightHC: "#A3301C21", darkHC: "#F59A8647"))
        public static let teal = Accent(
            accent: DSShade(light: "#0F766E", dark: "#2DD4BF", lightHC: "#115E59", darkHC: "#5EEAD4"),
            accentStrong: DSShade(light: "#0F766E", dark: "#0F766E", lightHC: "#115E59", darkHC: "#115E59"),
            link: DSShade(light: "#0F766E", dark: "#5EEAD4", lightHC: "#115E59", darkHC: "#99F6E4"),
            selection: DSShade(light: "#0F766E21", dark: "#2DD4BF47", lightHC: "#115E5921", darkHC: "#5EEAD447"))
    }

    /// Semantische Farben als Hex (gleich für alle Apps).
    public enum Shade {
        /// Zufluss, Erfolg, erledigt
        public static let positive = DSShade(light: "#047857", dark: "#34D399", lightHC: "#065F46", darkHC: "#6EE7B7")
        /// Negativer Saldo, Fehler, zerstörende Aktion. Nicht für jede Ausgabe.
        public static let negative = DSShade(light: "#B91C1C", dark: "#F87171", lightHC: "#991B1B", darkHC: "#FCA5A5")
        /// Warnung, Handlungsbedarf
        public static let warning = DSShade(light: "#B45309", dark: "#F59E0B", lightHC: "#92400E", darkHC: "#FBBF24")
        /// Bewusst neutral, z. B. Kredite, inaktive Zustände
        public static let neutral = DSShade(light: "#64748B", dark: "#94A3B8", lightHC: "#334155", darkHC: "#CBD5E1")
        /// Badge-Fläche zu positive
        public static let positiveSoft = DSShade(light: "#ECFDF5", dark: "#064E3B", lightHC: "#D1FAE5", darkHC: "#022C22")
        /// Badge-Fläche zu negative
        public static let negativeSoft = DSShade(light: "#FEF2F2", dark: "#5B1B1B", lightHC: "#FEE2E2", darkHC: "#450A0A")
        /// Badge-Fläche zu warning
        public static let warningSoft = DSShade(light: "#FFFBEB", dark: "#451A03", lightHC: "#FEF3C7", darkHC: "#2A1002")
        public static let chart: [DSShade] = [
            DSShade(light: "#2563EB", dark: "#60A5FA", lightHC: "#2563EB", darkHC: "#60A5FA"), // blue
            DSShade(light: "#0D9488", dark: "#2DD4BF", lightHC: "#0D9488", darkHC: "#2DD4BF"), // teal
            DSShade(light: "#C2410C", dark: "#FBBF24", lightHC: "#C2410C", darkHC: "#FBBF24"), // amber
            DSShade(light: "#7C3AED", dark: "#A78BFA", lightHC: "#7C3AED", darkHC: "#A78BFA"), // violet
            DSShade(light: "#E11D48", dark: "#FB7185", lightHC: "#E11D48", darkHC: "#FB7185"), // rose
            DSShade(light: "#15803D", dark: "#4ADE80", lightHC: "#15803D", darkHC: "#4ADE80"), // green
            DSShade(light: "#0369A1", dark: "#38BDF8", lightHC: "#0369A1", darkHC: "#38BDF8"), // sky
            DSShade(light: "#64748B", dark: "#94A3B8", lightHC: "#64748B", darkHC: "#94A3B8"), // slate
        ]
    }

    public enum Color {
        public static var canvas: SwiftUI.Color { theme.neutral.canvas.color }
        public static var card: SwiftUI.Color { theme.neutral.card.color }
        public static var sidebar: SwiftUI.Color { theme.neutral.sidebar.color }
        public static var hover: SwiftUI.Color { theme.neutral.hover.color }
        public static var fill: SwiftUI.Color { theme.neutral.fill.color }
        public static var border: SwiftUI.Color { theme.neutral.border.color }
        public static var text: SwiftUI.Color { theme.neutral.text.color }
        public static var textSecondary: SwiftUI.Color { theme.neutral.textSecondary.color }
        public static var textTertiary: SwiftUI.Color { theme.neutral.textTertiary.color }
        public static let positive = Shade.positive.color
        public static let negative = Shade.negative.color
        public static let warning = Shade.warning.color
        public static let neutral = Shade.neutral.color
        public static let positiveSoft = Shade.positiveSoft.color
        public static let negativeSoft = Shade.negativeSoft.color
        public static let warningSoft = Shade.warningSoft.color
        public static var accent: SwiftUI.Color { theme.accent.accent.color }
        public static var accentStrong: SwiftUI.Color { theme.accent.accentStrong.color }
        public static var link: SwiftUI.Color { theme.accent.link.color }
        public static var selection: SwiftUI.Color { theme.accent.selection.color }
        public static let onAccent = SwiftUI.Color(dsHex: "#FFFFFF")
        public static let chart: [SwiftUI.Color] = Shade.chart.map(\.color)
        /// Fläche unter Verlaufslinien – die einzige erlaubte Verlaufsfläche.
        public static var chartAreaFill: LinearGradient {
            LinearGradient(colors: [accent.opacity(0.14), accent.opacity(0.01)], startPoint: .top, endPoint: .bottom)
        }
        #if os(macOS)
        public static let systemBackground = SwiftUI.Color(nsColor: .windowBackgroundColor)
        public static let systemSurface = SwiftUI.Color(nsColor: .controlBackgroundColor)
        public static let systemSeparator = SwiftUI.Color(nsColor: .separatorColor)
        #else
        public static let systemBackground = SwiftUI.Color(uiColor: .systemBackground)
        public static let systemSurface = SwiftUI.Color(uiColor: .secondarySystemBackground)
        public static let systemSeparator = SwiftUI.Color(uiColor: .separator)
        #endif
    }

    /// Schriftstufen über die Systemtextstile, damit Dynamic Type / Textgröße greifen.
    /// Titelstufen nutzen bei `typeface == .serif` New York (`design: .serif`).
    public enum Font {
        /// Hervorgehobener Einzelwert (Betrag im Inspektor) – 26 pt bei Standardgröße
        public static var largeTitle: SwiftUI.Font {
            if theme.typeface == .serif { return SwiftUI.Font.system(.largeTitle, design: .serif).weight(.semibold) }
            return SwiftUI.Font.system(.largeTitle, design: .rounded).weight(.semibold)
        }
        /// Seiten- und Dialogtitel – 17 pt bei Standardgröße
        public static var title2: SwiftUI.Font {
            if theme.typeface == .serif { return SwiftUI.Font.system(.title2, design: .serif).weight(.semibold) }
            return SwiftUI.Font.system(.title2).weight(.semibold)
        }
        /// Name im Kopf eines Inspektors – 15 pt bei Standardgröße
        public static var title3: SwiftUI.Font {
            if theme.typeface == .serif { return SwiftUI.Font.system(.title3, design: .serif).weight(.semibold) }
            return SwiftUI.Font.system(.title3).weight(.semibold)
        }
        /// Abschnitts- und Hinweisüberschriften – 13 pt bei Standardgröße
        public static let headline = SwiftUI.Font.system(.headline).weight(.semibold)
        /// Listeninhalte, Fließtext – 13 pt bei Standardgröße
        public static let body = SwiftUI.Font.system(.body).weight(.regular)
        /// Erklärtexte, Verwendungszweck – 12 pt bei Standardgröße
        public static let callout = SwiftUI.Font.system(.callout).weight(.regular)
        /// Werte in der Seitenleiste, Kartentitel – 11 pt bei Standardgröße
        public static let subheadline = SwiftUI.Font.system(.subheadline).weight(.regular)
        /// Datum, Metadaten, kleine Aktionen – 10 pt bei Standardgröße
        public static let caption = SwiftUI.Font.system(.caption).weight(.regular)
    }
    /// Punktgrößen bei Standardgröße (nur für Maße, die mit dem Text wachsen müssen).
    public enum FontSize {
        public static let largeTitle: CGFloat = 26
        public static let title2: CGFloat = 17
        public static let title3: CGFloat = 15
        public static let headline: CGFloat = 13
        public static let body: CGFloat = 13
        public static let callout: CGFloat = 12
        public static let subheadline: CGFloat = 11
        public static let caption: CGFloat = 10
    }

    public enum Space {
        public static let xxs: CGFloat = 2
        public static let xs: CGFloat = 4
        public static let sm: CGFloat = 8
        public static let md: CGFloat = 12
        public static let lg: CGFloat = 16
        public static let xl: CGFloat = 24
        public static let xxl: CGFloat = 32
    }
    public enum Layout {
        public static let sectionInset: CGFloat = 12
        public static let sectionPadding: CGFloat = 8
        public static let sectionSpacing: CGFloat = 4
        public static let cardGap: CGFloat = 4
        public static let cardSpacing: CGFloat = 8
        public static let cardPaddingCompact: CGFloat = 12
        public static let cardPadding: CGFloat = 16
        public static let blockSpacing: CGFloat = 16
        public static let hairline: CGFloat = 1
        public static let rowMin: CGFloat = 34
        public static let touchMin: CGFloat = 44
        public static let iconSmall: CGFloat = 12
        public static let icon: CGFloat = 16
        public static let iconLarge: CGFloat = 20
    }
    public enum Radius {
        public static let inset: CGFloat = 6
        public static let control: CGFloat = 8
        public static let card: CGFloat = 12
        public static let pill: CGFloat = 999
    }
    public enum Motion {
        public static let fast: Double = 0.15
        public static let standard: Double = 0.25
        /// `nil` bei „Bewegung reduzieren“: Änderung erscheint sofort.
        public static func animation(_ duration: Double = standard, reduceMotion: Bool) -> Animation? {
            reduceMotion ? nil : .easeInOut(duration: duration)
        }
    }
    /// SF-Symbol-Namen der gemeinsamen Symbole.
    public enum Icon {
        public static let add = "plus"
        public static let remove = "minus"
        public static let delete = "trash"
        public static let edit = "pencil"
        public static let search = "magnifyingglass"
        public static let settings = "gearshape"
        public static let filter = "line.3.horizontal.decrease.circle"
        public static let sort = "arrow.up.arrow.down"
        public static let share = "square.and.arrow.up"
        public static let `import` = "square.and.arrow.down"
        public static let export = "square.and.arrow.up"
        public static let sync = "arrow.triangle.2.circlepath"
        public static let refresh = "arrow.clockwise"
        public static let info = "info.circle"
        public static let warning = "exclamationmark.triangle"
        public static let error = "xmark.octagon"
        public static let success = "checkmark.circle"
        public static let check = "checkmark"
        public static let close = "xmark"
        public static let back = "chevron.backward"
        public static let forward = "chevron.forward"
        public static let disclosure = "chevron.right"
        public static let expand = "chevron.down"
        public static let collapse = "chevron.up"
        public static let more = "ellipsis.circle"
        public static let calendar = "calendar"
        public static let clock = "clock"
        public static let person = "person"
        public static let people = "person.2"
        public static let home = "house"
        public static let folder = "folder"
        public static let `open` = "folder.badge.plus"
        public static let document = "doc.text"
        public static let save = "square.and.arrow.down"
        public static let print = "printer"
        public static let copy = "doc.on.doc"
        public static let undo = "arrow.uturn.backward"
        public static let redo = "arrow.uturn.forward"
        public static let download = "arrow.down.circle"
        public static let upload = "arrow.up.circle"
        public static let favorite = "star"
        public static let favoriteFill = "star.fill"
        public static let lock = "lock"
        public static let show = "eye"
        public static let hide = "eye.slash"
        public static let sidebar = "sidebar.left"
        public static let grid = "square.grid.2x2"
        public static let list = "list.bullet"
        public static let link = "link"
        public static let tag = "tag"
        public static let mail = "envelope"
        public static let photo = "photo"
        public static let camera = "camera"
        public static let phone = "iphone"
        public static let location = "mappin"
        public static let globe = "globe"
        public static let cloud = "icloud"
        public static let library = "books.vertical"
        public static let chart = "chart.bar"
        public static let chartLine = "chart.xyaxis.line"
        public static let bank = "building.columns"
        public static let help = "questionmark.circle"
        public static let play = "play.fill"
        public static let pause = "pause.fill"
    }
}

// MARK: - Bausteine

public extension View {
    /// Flacher Abschnitt der Hauptspalten: kein Hintergrund, kein Rahmen; Abschnitte durch `Divider()` trennen.
    func dsFlatSection() -> some View {
        padding(.horizontal, DS.Layout.sectionInset).padding(.vertical, DS.Layout.sectionPadding)
    }
    /// Karte für Ansichten außerhalb der Hauptspalten. Nie Karte in Karte.
    func dsCard(padding: CGFloat = DS.Layout.cardPadding) -> some View {
        self.padding(padding)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(RoundedRectangle(cornerRadius: DS.Radius.card, style: .continuous).fill(DS.Color.card))
            .overlay(RoundedRectangle(cornerRadius: DS.Radius.card, style: .continuous).strokeBorder(DS.Color.border, lineWidth: DS.Layout.hairline))
    }
    /// Betrag/Wert: gleich breite Ziffern, nie abschneiden.
    func dsValue() -> some View { monospacedDigit().fixedSize() }
}

// MARK: - Farbaufbau

public extension SwiftUI.Color {
    init(dsHex hex: String) {
        let (r, g, b, a) = DSHex.rgba(hex)
        self.init(.sRGB, red: r, green: g, blue: b, opacity: a)
    }
    init(dsShade s: DSShade) {
        #if canImport(AppKit) && !targetEnvironment(macCatalyst)
        self.init(nsColor: NSColor(name: nil) { appearance in
            switch appearance.bestMatch(from: [.aqua, .darkAqua, .accessibilityHighContrastAqua, .accessibilityHighContrastDarkAqua]) {
            case .darkAqua?: return DSHex.ns(s.dark)
            case .accessibilityHighContrastAqua?: return DSHex.ns(s.lightHC)
            case .accessibilityHighContrastDarkAqua?: return DSHex.ns(s.darkHC)
            default: return DSHex.ns(s.light)
            }
        })
        #else
        self.init(uiColor: UIColor { t in
            let dark = t.userInterfaceStyle == .dark, high = t.accessibilityContrast == .high
            return DSHex.ui(dark ? (high ? s.darkHC : s.dark) : (high ? s.lightHC : s.light))
        })
        #endif
    }
}

enum DSHex {
    static func rgba(_ hex: String) -> (Double, Double, Double, Double) {
        var s = hex.hasPrefix("#") ? String(hex.dropFirst()) : hex
        if s.count == 6 { s += "FF" }
        let v = UInt64(s, radix: 16) ?? 0
        return (Double((v >> 24) & 0xFF) / 255, Double((v >> 16) & 0xFF) / 255, Double((v >> 8) & 0xFF) / 255, Double(v & 0xFF) / 255)
    }
    #if canImport(AppKit) && !targetEnvironment(macCatalyst)
    static func ns(_ hex: String) -> NSColor { let (r, g, b, a) = rgba(hex); return NSColor(srgbRed: r, green: g, blue: b, alpha: a) }
    #else
    static func ui(_ hex: String) -> UIColor { let (r, g, b, a) = rgba(hex); return UIColor(red: r, green: g, blue: b, alpha: a) }
    #endif
}
