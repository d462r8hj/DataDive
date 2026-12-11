/* DataDive core – C interface shared by the native front ends.
 *
 *   macOS   SwiftUI     links libdatadive_core.a
 *   Windows WinUI 3/C#  P/Invoke datadive_core.dll
 *   Linux   GTK 4       uses the Rust crate directly (datadive_core::call)
 *
 * One call in, one JSON answer out:
 *   request  {"cmd": "page", "index": 0}
 *   answer   {"ok": true, "data": {...}}   or   {"ok": false, "error": "..."}
 * One project per process, with undo/redo; calls are serialised internally. Commands: docs/core-api.md.
 */
#ifndef DATADIVE_H
#define DATADIVE_H

#ifdef __cplusplus
extern "C" {
#endif

char *dd_call(const char *request_json);
void dd_free(char *reply);

#ifdef __cplusplus
}
#endif

#endif
