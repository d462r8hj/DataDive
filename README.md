# DataDive

An open source desktop app for exploring data and building interactive reports.
Built with Rust and egui (eframe); Windows first, Linux and macOS use the same code.

- Load CSV tables (Home > Get data), link them with relationships (Model view).
- Write measures with a small formula language (`SUM(Sales[Revenue])`, `DIVIDE([Profit], [Total Revenue])`).
- Build report pages from column, bar, line, area and donut charts, cards, tables, slicers and text boxes.
  Click a chart value to filter the other visuals on the page.
- Save/open `.dive` project files; import the page layout of `.pbix` report files (layout only).
- `datadive --screenshot out.png [--page N] [--view report|data|model] [--select N]` saves a picture of the window and exits.

Build: `cargo build --release`

Structure: `core/` (`datadive-core`) holds the model, CSV import, formula engine, `.pbix` import, number
formats and a JSON interface for the native front ends (`dd_call`, see `docs/core-api.md`); `src/` is
the egui app on top of it.
