//! WebAssembly entry points. JSON in, JSON out: the browser passes the
//! instance and timetable exactly as the API returns them.
//!
//! Build: `pnpm --filter @edt/validator-wasm build` (wasm32 target + wasm-bindgen).

use edt_domain::{Instance, Timetable};
use wasm_bindgen::prelude::*;

/// Validates `timetable_json` against `instance_json`; returns the JSON array
/// of hard-constraint violations (empty array = valid).
pub fn validate_json(instance_json: &str, timetable_json: &str) -> Result<String, String> {
    let instance: Instance =
        serde_json::from_str(instance_json).map_err(|e| format!("instance: {e}"))?;
    let timetable: Timetable =
        serde_json::from_str(timetable_json).map_err(|e| format!("timetable: {e}"))?;
    let violations = edt_validator::validate(&instance, &timetable);
    serde_json::to_string(&violations).map_err(|e| e.to_string())
}

#[wasm_bindgen]
pub fn validate(instance_json: &str, timetable_json: &str) -> Result<String, JsError> {
    validate_json(instance_json, timetable_json).map_err(|e| JsError::new(&e))
}

/// Version of the validator, to check the browser and the server agree.
#[wasm_bindgen]
pub fn validator_version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_violations_as_json() {
        let instance = r#"{"teachers":[],"rooms":[],"classes":[],"subjects":[],
            "lessons":[{"id":1,"class":1,"subject":1,"teacher":1,"duration":1}],"constraints":[]}"#;
        let out = validate_json(instance, r#"{"placements":[]}"#).unwrap();
        assert_eq!(out, r#"[{"type":"NotPlaced","lesson":1}]"#);
        assert!(
            validate_json("{}", "{}")
                .unwrap_err()
                .starts_with("instance")
        );
    }
}
