# DataDive core API

All native front ends talk to `datadive-core` with one JSON request per call:

- Rust (egui, GTK): `datadive_core::call(r#"{"cmd":"info"}"#)`
- C (SwiftUI, WinUI 3): `dd_call(json)` / `dd_free(reply)`, see `core/include/datadive.h`

Answer: `{"ok": true, "data": …}` or `{"ok": false, "error": "text for the user"}`.
One project per process (it starts with the sample project). Every changing command is recorded
for undo/redo (the design: pages, visuals, measures, relationships, settings – not the table data).

## Lists and files

| cmd | arguments | data |
|---|---|---|
| `version` | | `{version}` |
| `types` | | `{kinds:[{value,label,w,h}], formats:[{value,label}], palettes:[{name,colors}], page_size:[w,h], aggregations:[{value,label}]}` |
| `info` | | `{name, path, modified, can_undo, can_redo, pages:[{name,visuals}], tables:[{name,rows,pos,columns:[{name,numeric}]}], measures, relationships, dark_page, palette, currency, cross}` |
| `theme` | `dark?` | page colours `{bg, card, border, text, sub, grid}` |
| `format_number` | `value, fmt` | text |
| `new`, `sample` | | info |
| `open` | `path` (.dive) | info |
| `save` | `path?` (empty: the current file) | info |
| `import_csv` | `paths:[…]` | `{added:[table names]}` – relationships are found automatically |
| `import_pbix` | `path` | `{first, message}` – adds the report pages of a `.pbix` (layout only) |
| `undo`, `redo` | | info |

## Report

| cmd | arguments | data |
|---|---|---|
| `page` | `index` | `{index, name, dark, theme, size, visuals:[render]}` |
| `visual` | `page, id` | render |
| `page_add` / `page_duplicate` / `page_rename` / `page_remove` / `page_move` | `index`, `name`, `to` | `{index}` |
| `visual_add` | `page, kind` | `{id}` |
| `visual_update` | `page, visual` (whole object as in render) | |
| `visual_move` | `page, id, x?, y?, w?, h?` (page units, 1280 × 720; clamped) | |
| `visual_duplicate`, `visual_remove`, `visual_order` | `page, id`, `front` | `{id}` |
| `visual_paste` | `page, visual` | `{id}` |
| `field_toggle` | `page, id?, table, column` – what a click in the field list does (no id: new column chart) | `{id}` |
| `measure_toggle` | `page, id?, name` (no id: new card) | `{id}` |
| `value_add` | `page, id, table+column` or `measure` | |
| `value_remove` / `value_agg` | `page, id, value` (index), `agg` (SUM, AVG, …) | |
| `value_info` | `formula` | `{agg, table, column, options}` or null |
| `cross` | `page, id, index` (null: off) – click on a category filters the other visuals | |
| `slicer_toggle` / `slicer_clear` | `page, id, value, only?` | |

A **render** is `{visual, title, title_hint, colors:[8 hex, rotated by the visual's colour], selected,
uses:{fields:[[table,column]], measures:[names]}, data}` with `data = {labels, series:[{name, fmt, values, text}], headers, rows, numeric_cols, choices,
error, total_rows, axis?:{min, max, ticks:[{value,label}]}, card?:{text,label}}`.

## Model

| cmd | arguments | data |
|---|---|---|
| `measure_check` | `formula, fmt?` | `{ok, value, text}` or `{ok:false, error}` |
| `measure_save` | `index?` (edit), `name, formula, fmt` | |
| `measure_remove` | `index` | |
| `relationship_add` | `from_table, from_col, to_table, to_col` (many → one) | |
| `relationship_remove` | `index` | |
| `table_rows` | `table, offset, limit` | `{columns, rows, total, offset}` |
| `table_move` | `table, x, y` (model view) | |
| `table_remove` | `table` | |
| `settings` | `dark_page?, palette?, currency?` | |
