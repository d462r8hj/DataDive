# DataDive

An open source desktop app for exploring data and building interactive reports.
Built with Rust and egui (eframe); Windows first, Linux and macOS use the same code.

- Load CSV tables (Home > Get data), link them with relationships (Model view).
- Write measures with a small formula language (`SUM(Sales[Revenue])`, `DIVIDE([Profit], [Total Revenue])`).
- Build report pages from column, bar, line, area and donut charts, cards, tables, slicers and text boxes.
  Click a chart value to filter the other visuals on the page.
- Save/open `.dive` project files; import the page layout of `.pbix` report files (layout only).
- `datadive --screenshot out.png [--page N] [--view report|data|model] [--select N]` saves a picture of the window and exits.

| Platform | Front end | Build |
|---|---|---|
| macOS | SwiftUI + Swift Charts (`macos/`) | `bash macos/build.sh` → `dist-mac/DataDive.app`, `dist-mac/DataDive.dmg` |
| Windows | WinUI 3 (`windows/`) | `powershell -File windows\build.ps1` (core DLL + .NET 8 project; `-Publish` for a self-contained folder) |
| Linux | GTK 4 / libadwaita (`linux/`) | `cargo build -p datadive-gtk --release` (needs `gtk4` and `libadwaita` dev packages) |
| all | egui (`src/`) | `cargo build --release` |

The Mac, Windows and Linux apps have the same test mode: `<app> --screenshot out.png` with
`DATADIVE_VIEW` (report, data, model, measure, fields), `DATADIVE_PAGE` and `DATADIVE_SELECT`.

Structure: `core/` (`datadive-core`) holds the model, CSV import, formula engine, `.pbix` import, number
formats and a JSON interface for the native front ends (`dd_call`, see `docs/core-api.md`); `src/` is
the egui app on top of it.
