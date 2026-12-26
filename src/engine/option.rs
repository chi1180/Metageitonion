use serde::{Deserialize, Serialize};

/// USI の `option` 定義。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UsiOption {
    pub name: String,
    pub kind: UsiOptionKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum UsiOptionKind {
    Check { default: bool },
    Spin { default: i64, min: i64, max: i64 },
    Combo { default: String, vars: Vec<String> },
    Button,
    String { default: String },
    Filename { default: String },
}

impl UsiOption {
    /// `option name ... type ...` 行をパースする。
    pub fn parse_line(line: &str) -> Option<Self> {
        let rest = line.strip_prefix("option name ")?;
        let (name, after_name) = rest.split_once(" type ")?;
        let mut parts = after_name.splitn(2, char::is_whitespace);
        let type_name = parts.next()?;
        let tail = parts.next().unwrap_or("").trim();
        let padded = format!(" {tail} ");
        let fields = split_fields(&padded);
        let get = |key: &str| {
            fields
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| v.trim())
        };
        let kind = match type_name {
            "check" => UsiOptionKind::Check {
                default: get("default")
                    .unwrap_or("false")
                    .eq_ignore_ascii_case("true"),
            },
            "spin" => UsiOptionKind::Spin {
                default: get("default").and_then(|v| v.parse().ok()).unwrap_or(0),
                min: get("min").and_then(|v| v.parse().ok()).unwrap_or(0),
                max: get("max").and_then(|v| v.parse().ok()).unwrap_or(0),
            },
            "combo" => UsiOptionKind::Combo {
                default: get("default").unwrap_or("").to_string(),
                vars: fields
                    .iter()
                    .filter(|(k, _)| *k == "var")
                    .map(|(_, v)| v.trim().to_string())
                    .collect(),
            },
            "button" => UsiOptionKind::Button,
            "string" => UsiOptionKind::String {
                default: get("default").unwrap_or("").to_string(),
            },
            "filename" => UsiOptionKind::Filename {
                default: get("default").unwrap_or("").to_string(),
            },
            _ => return None,
        };
        Some(Self {
            name: name.trim().to_string(),
            kind,
        })
    }

    /// デフォルト値を文字列で返す。
    pub fn default_value(&self) -> Option<String> {
        match &self.kind {
            UsiOptionKind::Check { default } => Some(default.to_string()),
            UsiOptionKind::Spin { default, .. } => Some(default.to_string()),
            UsiOptionKind::Combo { default, .. } => Some(default.clone()),
            UsiOptionKind::Button => None,
            UsiOptionKind::String { default } => Some(default.clone()),
            UsiOptionKind::Filename { default } => Some(default.clone()),
        }
    }
}

fn split_fields(tail: &str) -> Vec<(&str, &str)> {
    const KEYS: [&str; 4] = ["default", "min", "max", "var"];
    let mut markers: Vec<(usize, usize, &str)> = Vec::new();
    for key in KEYS {
        let needle = format!(" {key} ");
        let mut offset = 0;
        while let Some(found) = tail[offset..].find(&needle) {
            let start = offset + found;
            markers.push((start, start + needle.len(), key));
            offset = start + needle.len();
        }
    }
    markers.sort_by_key(|(start, _, _)| *start);
    let mut out = Vec::new();
    for (i, (_start, value_start, key)) in markers.iter().enumerate() {
        let end = markers.get(i + 1).map(|(s, _, _)| *s).unwrap_or(tail.len());
        let value = tail[*value_start..end].trim();
        out.push((*key, value));
    }
    out
}
