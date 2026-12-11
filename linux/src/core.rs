//! Calls into datadive-core and small helpers for its JSON answers.

use serde_json::{json, Value};

/// Run one core command. `args` is an object (or null).
pub fn call(cmd: &str, args: Value) -> Result<Value, String> {
    let mut req = if args.is_object() { args } else { json!({}) };
    req["cmd"] = json!(cmd);
    let reply: Value = serde_json::from_str(&datadive_core::call(&req.to_string())).map_err(|e| e.to_string())?;
    if reply["ok"].as_bool() == Some(true) {
        Ok(reply["data"].clone())
    } else {
        Err(reply["error"].as_str().unwrap_or("?").to_string())
    }
}

/// Short readers for JSON values from the core.
pub trait J {
    fn s(&self, k: &str) -> String;
    fn b(&self, k: &str) -> bool;
    fn n(&self, k: &str) -> f64;
    fn a(&self, k: &str) -> Vec<Value>;
}

impl J for Value {
    fn s(&self, k: &str) -> String {
        match &self[k] {
            Value::String(s) => s.clone(),
            Value::Number(n) => n.to_string(),
            _ => String::new(),
        }
    }
    fn b(&self, k: &str) -> bool {
        self[k].as_bool().unwrap_or(false)
    }
    fn n(&self, k: &str) -> f64 {
        self[k].as_f64().unwrap_or(0.0)
    }
    fn a(&self, k: &str) -> Vec<Value> {
        self[k].as_array().cloned().unwrap_or_default()
    }
}

/// "#RRGGBB" → (r, g, b) in 0..1
pub fn rgb(hex: &str) -> (f64, f64, f64) {
    let v = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0);
    (((v >> 16) & 0xFF) as f64 / 255.0, ((v >> 8) & 0xFF) as f64 / 255.0, (v & 0xFF) as f64 / 255.0)
}
