use serde_json::Value;

/// Parses dimensions (width, height) from a JSON value.
/// Accepts:
/// - Object with "w" and "h" keys
/// - Object with "width" and "height" keys
///
/// Returns None if keys are missing or non-positive.
pub fn parse_dims(value: &Value) -> Option<(u32, u32)> {
    let obj = value.as_object()?;

    let w = obj
        .get("w")
        .or_else(|| obj.get("width"))
        .and_then(|v| v.as_u64())? as u32;

    let h = obj
        .get("h")
        .or_else(|| obj.get("height"))
        .and_then(|v| v.as_u64())? as u32;

    if w > 0 && h > 0 {
        Some((w, h))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn dims_parse_both_key_styles() {
        assert_eq!(
            parse_dims(&json!({"w": 1080, "h": 1920})),
            Some((1080, 1920))
        );
        assert_eq!(
            parse_dims(&json!({"width": 1920, "height": 1080})),
            Some((1920, 1080))
        );
        assert_eq!(
            parse_dims(&json!({"w": 1080, "height": 1080})),
            Some((1080, 1080))
        );
        assert_eq!(parse_dims(&json!({"w": 0, "h": 1920})), None);
        assert_eq!(parse_dims(&json!({"w": "1080", "h": 1920})), None);
        assert_eq!(parse_dims(&json!("junk")), None);
        assert_eq!(parse_dims(&json!([])), None);
    }
}
