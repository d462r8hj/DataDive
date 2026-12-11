//! C interface (core/include/datadive.h) for SwiftUI and WinUI 3.

use std::ffi::{c_char, CStr, CString};

/// Handle one JSON request (UTF-8). Free the answer with `dd_free`.
///
/// # Safety
/// `request` must be a valid, NUL-terminated UTF-8 string or null.
#[no_mangle]
pub unsafe extern "C" fn dd_call(request: *const c_char) -> *mut c_char {
    let text = if request.is_null() { String::new() } else { CStr::from_ptr(request).to_string_lossy().into_owned() };
    let reply = crate::api::call(&text);
    CString::new(reply).unwrap_or_else(|_| CString::new(r#"{"ok":false,"error":"NUL in reply"}"#).unwrap()).into_raw()
}

/// Release a string returned by `dd_call`.
///
/// # Safety
/// `reply` must come from `dd_call` and be freed only once.
#[no_mangle]
pub unsafe extern "C" fn dd_free(reply: *mut c_char) {
    if !reply.is_null() {
        drop(CString::from_raw(reply));
    }
}
