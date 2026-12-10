# Design-Gap: DataDive

Abgleich mit dem gemeinsamen Designsystem (`~/Projects/DesignSystem`, Quelle `tokens/tokens.json`, Übersicht `out/TOKENS.md`). Stand 09.12.2026. Hier steht nur, was sich ändern müsste. Code ist noch nicht umgebaut.

**Akzent-Set:** `teal` (Petrol). Werte: `accent #0F766E` / `#2DD4BF`, `link` dunkel `#5EEAD4`, `accentStrong #0F766E`. Der bisherige helle Akzent `#119A8A` erreicht auf Weiß nur 3,5:1 und reicht für Text nicht.

## Ist-Stand

| Bereich | Heute | Designsystem |
|---|---|---|
| Oberflächen | nur egui 0.38 (`src/app.rs`, `panels.rs`, `charts.rs`) | SwiftUI, WinUI 3, GTK 4; egui nur Übergang |
| Erscheinung | Hell und dunkel per eigenem Schalter (`dark_ui`, Standard **dunkel**), unabhängig vom System | folgt dem System; ein eigener Schalter darf bleiben, wenn er standardmäßig „System“ ist |
| App-Farben | `ui_colors()`: `bg`, `panel`, `ribbon`, `text`, `sub`, `line`, `hover`, Akzent `#1FB5A3`/`#119A8A` | `canvas`, `card`, `sidebar`, `text`, `textSecondary`, `border`, `hover`, Set `teal` |
| Berichtsfarben | `charts::page_theme()` mit eigener hell/dunkel-Palette für die Berichtsfläche | Diagrammfarben `chart` (8), `chartAreaFill`; Berichtsfläche als `card` auf `canvas` |
| Fehlerfarbe | fest `#E5586E` in `panels.rs` | `negative` |
| Schrift | Ad-hoc-Größen 7–13,5 direkt in `FontId::proportional(...)` | Schriftstufen `font::*`; nichts unter `caption` (10) außer in Achsenbeschriftungen |
| Radien und Abstände | ohne zentrale Tokens | `radius::*`, `space::*` |
| Symbole | Text statt Symbolen (`"fx"`, `"#"`, `"a"`, `"*"`) | egui-phosphor über `design_system_icons.rs` |
| Anmutung | Power-BI-artiges Menüband (`ribbon`) | Plattform-native Werkzeugleisten; ein Menüband passt nur auf Windows |

## Was sich ändern müsste

### egui (heute die einzige Oberfläche)
1. `design_system.rs` übernehmen und `ui_colors()` auf `palette()` + `accent()` abbilden: `bg` wird `canvas`, `panel` wird `card`, `ribbon` wird `sidebar`, `sub` wird `text_secondary`, `line` wird `border`. `apply(ctx, AccentSet::Teal)` ersetzt den eigenen `set_visuals`-Block.
2. `dark_ui` durch eine Einstellung mit dem Standard „System“ ersetzen (`ThemePreference::System`).
3. Die Diagrammfarben (`charts.rs`, 13 Stellen) auf `palette().chart` umstellen und die Reihenfolge übernehmen. Die Farben aus der `.pbix`-Datei (Berichtsdesign) haben Vorrang, wenn die Datei welche mitbringt.
4. Für Symbole egui-phosphor ergänzen und die Textkürzel ersetzen. Ausnahme ist `fx` für Formeln, das ist üblich.
5. Schriftgrößen auf `font::*` umstellen. Tabellen und Zahlen werden rechtsbündig gesetzt, weil egui keine tabellarischen Ziffern kann.

### Native Oberflächen (neu)
- DataDive hat noch keine native Oberfläche. Wird eine gebaut, kommt sie direkt auf `DesignSystem.swift`, `DesignSystem.xaml` (+ `Accent.Teal`) bzw. `out/gtk/` (+ `accent-teal/`).
- Diagramme: Swift Charts auf Apple. Auf Windows und Linux braucht es eine eigene Zeichenlösung. Das ist eine Architekturfrage für den Rust-Kern, zum Beispiel Diagramme als Vektordaten aus dem Kern.

## Reihenfolge
1. egui auf Tokens umstellen. Das ist überschaubar, weil die Farben schon zentral in `ui_colors()` liegen.
2. Die offenen Produktfragen (Craft-Projekt) klären, danach die native Strategie festlegen.

## Offene Fragen
- Ist Petrol als Akzent gesetzt, oder soll DataDive wie die meisten Apps blau sein?
- Soll das Menüband bleiben (Power-BI-Nähe) oder einer schlichten Werkzeugleiste weichen?
