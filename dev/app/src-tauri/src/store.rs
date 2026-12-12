//! 차트 그림 저장 (sfm_portfolio.drawings_get / drawings_set 을 옮김) - config\drawings\<key>.json
use crate::engine;
use crate::py::*;
use serde_json::{json, Value};
use std::path::PathBuf;

fn dpath(key: &Value) -> PathBuf {
    let k: String = vstr(key)
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() || "_.-".contains(ch) { ch } else { '_' })
        .collect();
    engine::root().join("config").join("drawings").join(format!("{k}.json"))
}

pub fn drawings_get(key: &Value) -> Value {
    let p = dpath(key);
    std::fs::read_to_string(&p)
        .ok()
        .and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok())
        .unwrap_or_else(|| json!([]))
}

pub fn drawings_set(key: &Value, items: &Value) -> Result<Value, String> {
    let p = dpath(key);
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("OSError: {e}"))?;
    }
    let items: Vec<Value> = items.as_array().cloned().unwrap_or_default().into_iter().take(500).collect();
    if items.is_empty() && p.exists() {
        std::fs::remove_file(&p).map_err(|e| format!("OSError: {e}"))?;
        return Ok(json!(0));
    }
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string(&items).unwrap_or_default()).map_err(|e| format!("OSError: {e}"))?;
    std::fs::rename(&tmp, &p).map_err(|e| format!("OSError: {e}"))?;
    Ok(json!(items.len()))
}
