/// The JSON object key used to mark a field as "to be randomly generated".
///
/// Any `serde_json::Value::Object` containing `"__random": true` at any position
/// in a `DynamicInterchange` is treated as a random sentinel by `generate()`.
pub const SENTINEL_KEY: &str = "__random";

/// Recursively walk `value` and return the dot-path of the first
/// `{"__random": true}` object found, or `None` if the tree is clean.
///
/// Path format: `"nachrichten[0].transaktionen[0].prozessdaten.vorgangId"`
pub fn find_random(value: &serde_json::Value) -> Option<String> {
    find_random_inner(value, String::new())
}

fn find_random_inner(value: &serde_json::Value, path: String) -> Option<String> {
    match value {
        serde_json::Value::Object(map) => {
            if map.get(SENTINEL_KEY) == Some(&serde_json::Value::Bool(true)) {
                return Some(if path.is_empty() {
                    SENTINEL_KEY.to_string()
                } else {
                    path
                });
            }
            for (key, child) in map {
                let child_path = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                if let Some(found) = find_random_inner(child, child_path) {
                    return Some(found);
                }
            }
            None
        }
        serde_json::Value::Array(arr) => {
            for (i, child) in arr.iter().enumerate() {
                let child_path = format!("{path}[{i}]");
                if let Some(found) = find_random_inner(child, child_path) {
                    return Some(found);
                }
            }
            None
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_sentinel_found_at_leaf() {
        let v = json!({ "a": { "__random": true } });
        assert_eq!(find_random(&v), Some("a".to_string()));
    }

    #[test]
    fn test_sentinel_found_nested() {
        let v = json!({ "outer": { "inner": { "__random": true } } });
        assert_eq!(find_random(&v), Some("outer.inner".to_string()));
    }

    #[test]
    fn test_sentinel_found_in_array() {
        let v = json!({ "items": [{ "x": 1 }, { "__random": true }] });
        assert_eq!(find_random(&v), Some("items[1]".to_string()));
    }

    #[test]
    fn test_sentinel_found_inside_array_object() {
        let v = json!({ "items": [{ "field": { "__random": true } }] });
        assert_eq!(find_random(&v), Some("items[0].field".to_string()));
    }

    #[test]
    fn test_no_sentinel_clean_tree() {
        let v = json!({ "a": "hello", "b": { "c": 42 } });
        assert_eq!(find_random(&v), None);
    }

    #[test]
    fn test_string_value_does_not_trigger() {
        let v = json!({ "a": "__random" });
        assert_eq!(find_random(&v), None);
    }

    #[test]
    fn test_random_false_does_not_trigger() {
        let v = json!({ "a": { "__random": false } });
        assert_eq!(find_random(&v), None);
    }

    #[test]
    fn test_empty_object_does_not_trigger() {
        let v = json!({});
        assert_eq!(find_random(&v), None);
    }

    #[test]
    fn test_scalar_does_not_trigger() {
        assert_eq!(find_random(&json!(42)), None);
        assert_eq!(find_random(&json!(null)), None);
        assert_eq!(find_random(&json!(true)), None);
    }
}
