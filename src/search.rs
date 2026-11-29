//! Search helpers shared by the core.

use serde_json::Value;

/// Query-string encoding for search URLs (`%s`).
pub fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Suggestion responses: OpenSearch `["q", ["a", "b"]]` or `[{"phrase": "a"}]`.
pub fn parse_suggestions(body: &str) -> Vec<String> {
    let Ok(v) = serde_json::from_str::<Value>(body) else { return Vec::new() };
    let list = match &v {
        Value::Array(a) if a.len() >= 2 && a[1].is_array() => a[1].as_array().cloned().unwrap_or_default(),
        Value::Array(a) => a.clone(),
        _ => Vec::new(),
    };
    list.iter()
        .filter_map(|x| x.as_str().map(String::from).or_else(|| x.get("phrase").and_then(Value::as_str).map(String::from)))
        .take(6)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_queries() {
        assert_eq!(encode("котики 2026"), "%D0%BA%D0%BE%D1%82%D0%B8%D0%BA%D0%B8+2026");
        assert_eq!(encode("a&b=c"), "a%26b%3Dc");
    }

    #[test]
    fn parses_suggestion_formats() {
        assert_eq!(parse_suggestions(r#"["cat",["cats","cat videos"]]"#), vec!["cats", "cat videos"]);
        assert_eq!(parse_suggestions(r#"[{"phrase":"duck"},{"phrase":"duck go"}]"#), vec!["duck", "duck go"]);
        assert!(parse_suggestions("<html>").is_empty());
    }
}
