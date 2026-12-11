//! DataDive core: data model, CSV import, formula engine, `.pbix` layout import, number formats and
//! the JSON interface (`api::call`, C: `dd_call` / `dd_free`) used by the native front ends.

pub mod api;
pub mod data;
pub mod edit;
pub mod engine;
pub mod ffi;
pub mod format;
pub mod model;
pub mod pbix;

pub use api::call;
