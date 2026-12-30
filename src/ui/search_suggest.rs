//! Autocomplete suggestions for the history search entry.
//!
//! Suggests qualifier keys (`result:`), fixed values, engine names from the
//! loaded history, and date prefixes. The module is UI-independent so it can
//! be unit tested.

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Suggestion {
    pub text: String,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Completion {
    /// Byte range of the token being replaced in the search entry.
    pub start_byte: usize,
    pub end_byte: usize,
    pub suggestions: Vec<Suggestion>,
}

const KEYS: &[(&str, &str)] = &[
    ("engine", "Filter by engine name (or none)"),
    ("result", "Filter by human result"),
    ("side", "Filter by human side"),
    ("status", "Filter by game status"),
    ("moves", "Compare move count (>30, <=20, 10..40)"),
    ("date", "Filter by started date prefix (2026-12)"),
];

const RESULTS: &[(&str, &str)] = &[
    ("win", "Human won"),
    ("loss", "Human lost"),
    ("draw", "Draw"),
    ("none", "No result recorded"),
];

const SIDES: &[(&str, &str)] = &[
    ("black", "Human played Black (Sente)"),
    ("white", "Human played White (Gote)"),
];

const STATUSES: &[(&str, &str)] = &[
    ("in_progress", "Game still in progress"),
    ("finished", "Game finished"),
    ("aborted", "Game aborted"),
];

const MOVES: &[(&str, &str)] = &[
    (">20", "More than 20 moves"),
    (">=40", "40 or more moves"),
    ("<20", "Fewer than 20 moves"),
    ("<=40", "At most 40 moves"),
    ("10..40", "Between 10 and 40 moves"),
];

fn token_spans(text: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut start = None;
    let mut in_quotes = false;
    for (index, ch) in text.char_indices() {
        match ch {
            '"' => {
                if start.is_none() {
                    start = Some(index);
                }
                in_quotes = !in_quotes;
            }
            c if c.is_whitespace() && !in_quotes => {
                if let Some(token_start) = start.take() {
                    spans.push((token_start, index));
                }
            }
            _ => {
                if start.is_none() {
                    start = Some(index);
                }
            }
        }
    }
    if let Some(token_start) = start {
        spans.push((token_start, text.len()));
    }
    spans
}

/// Computes suggestions for the token at `cursor_byte`.
pub(crate) fn complete(
    text: &str,
    cursor_byte: usize,
    engines: &[String],
    dates: &[String],
) -> Completion {
    let mut cursor = cursor_byte.min(text.len());
    while cursor > 0 && !text.is_char_boundary(cursor) {
        cursor -= 1;
    }
    let (start, end) = token_spans(text)
        .into_iter()
        .find(|(s, e)| *s <= cursor && cursor <= *e)
        .unwrap_or((cursor, cursor));
    let prefix = &text[start..cursor.min(end)];
    let suggestions = match prefix.split_once(':') {
        None => suggestions_for_key(prefix),
        Some((key, value)) => suggestions_for_value(key, value, engines, dates),
    };
    Completion {
        start_byte: start,
        end_byte: end,
        suggestions,
    }
}

fn suggestions_for_key(prefix: &str) -> Vec<Suggestion> {
    let needle = prefix.to_lowercase();
    KEYS.iter()
        .filter(|(key, _)| key.starts_with(&needle))
        .map(|(key, detail)| Suggestion {
            text: format!("{key}:"),
            detail: (*detail).to_string(),
        })
        .collect()
}

fn suggestions_for_value(
    raw_key: &str,
    raw_value: &str,
    engines: &[String],
    dates: &[String],
) -> Vec<Suggestion> {
    let key = raw_key.to_lowercase();
    let needle = raw_value.to_lowercase();
    match key.as_str() {
        "engine" => {
            let quoted = raw_value.starts_with('"');
            let engine_needle = needle.trim_start_matches('"');
            let mut names: Vec<String> = engines
                .iter()
                .map(|name| name.trim().to_string())
                .filter(|name| !name.is_empty())
                .collect();
            names.sort_by_key(|name| name.to_lowercase());
            names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
            let mut out: Vec<Suggestion> = names
                .into_iter()
                .filter(|name| name.to_lowercase().starts_with(engine_needle))
                .take(8)
                .map(|name| {
                    let formatted = if quoted || name.contains(char::is_whitespace) {
                        format!("engine:\"{name}\"")
                    } else {
                        format!("engine:{name}")
                    };
                    Suggestion {
                        text: formatted,
                        detail: "Engine".to_string(),
                    }
                })
                .chain(("none".starts_with(engine_needle)).then(|| Suggestion {
                    text: "engine:none".to_string(),
                    detail: "No engine".to_string(),
                }))
                .collect();
            if out.len() > 8 {
                out.truncate(8);
            }
            out
        }
        "result" => fixed_suggestions("result", needle.as_str(), RESULTS),
        "side" => fixed_suggestions("side", needle.as_str(), SIDES),
        "status" => fixed_suggestions("status", needle.as_str(), STATUSES),
        "moves" => {
            let value = raw_value.trim_start_matches('=').to_lowercase();
            let needle = if raw_value.starts_with('=') {
                format!("={value}")
            } else {
                value
            };
            MOVES
                .iter()
                .filter(|(value, _)| value.starts_with(&needle))
                .map(|(value, detail)| Suggestion {
                    text: format!("moves:{value}"),
                    detail: (*detail).to_string(),
                })
                .collect()
        }
        "date" => {
            let mut seen = Vec::new();
            let mut matches: Vec<String> = dates
                .iter()
                .map(|date| date.to_lowercase())
                .filter(|date| date.starts_with(&needle))
                .collect();
            matches.sort_by(|a, b| b.cmp(a));
            matches.dedup();
            matches
                .into_iter()
                .filter(|date| {
                    if seen.contains(date) {
                        false
                    } else {
                        seen.push(date.clone());
                        true
                    }
                })
                .take(8)
                .map(|date| Suggestion {
                    text: format!("date:{date}"),
                    detail: "Started".to_string(),
                })
                .collect()
        }
        _ => Vec::new(),
    }
}

fn fixed_suggestions(key: &str, needle: &str, values: &[(&str, &str)]) -> Vec<Suggestion> {
    values
        .iter()
        .filter(|(value, _)| value.starts_with(needle))
        .map(|(value, detail)| Suggestion {
            text: format!("{key}:{value}"),
            detail: (*detail).to_string(),
        })
        .collect()
}

/// Replaces the completion token with `suggestion` and returns the new text
/// and cursor position in characters. A trailing space is added unless the
/// suggestion is a bare qualifier ending in `:`.
pub(crate) fn apply(text: &str, completion: &Completion, suggestion: &str) -> (String, i32) {
    let before = &text[..completion.start_byte];
    let end = completion.end_byte.min(text.len());
    let after = &text[end..];
    let add_space = !suggestion.ends_with(':');
    let after_has_whitespace = after.chars().next().is_some_and(char::is_whitespace);
    let mut new_text = String::with_capacity(text.len() + suggestion.len() + 1);
    new_text.push_str(before);
    new_text.push_str(suggestion);
    let mut cursor_chars = new_text.chars().count();
    if add_space {
        if after_has_whitespace {
            cursor_chars += 1;
        } else {
            new_text.push(' ');
            cursor_chars += 1;
        }
    }
    new_text.push_str(after);
    (new_text, cursor_chars as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggests_keys_and_filters_by_prefix() {
        let empty = complete("", 0, &[], &[]);
        assert_eq!(empty.suggestions.len(), KEYS.len());
        let filtered = complete("res", 3, &[], &[]);
        assert_eq!(filtered.suggestions.len(), 1);
        assert_eq!(filtered.suggestions[0].text, "result:");
    }

    #[test]
    fn suggests_fixed_values() {
        let completion = complete("result:w", 8, &[], &[]);
        assert_eq!(completion.suggestions[0].text, "result:win");
        let side = complete("side:g", 6, &[], &[]);
        assert!(side.suggestions.is_empty());
        let side_black = complete("side:b", 6, &[], &[]);
        assert_eq!(side_black.suggestions[0].text, "side:black");
        let status = complete("status:ab", 9, &[], &[]);
        assert_eq!(status.suggestions[0].text, "status:aborted");
        let moves = complete("moves:>2", 8, &[], &[]);
        assert_eq!(moves.suggestions[0].text, "moves:>20");
    }

    #[test]
    fn suggests_engines_with_quotes() {
        let engines = vec!["YaneuraOu".to_string(), "My Engine".to_string()];
        let plain = complete("engine:yan", 10, &engines, &[]);
        assert_eq!(plain.suggestions[0].text, "engine:YaneuraOu");
        let quoted = complete("engine:\"my e", 12, &engines, &[]);
        assert_eq!(quoted.suggestions[0].text, "engine:\"My Engine\"");
    }

    #[test]
    fn suggests_dates_newest_first() {
        let dates = vec![
            "2025".to_string(),
            "2026-11".to_string(),
            "2026-12".to_string(),
            "2026-12-27".to_string(),
            "2025-01".to_string(),
        ];
        let completion = complete("date:2026-1", 11, &[], &dates);
        let texts: Vec<&str> = completion
            .suggestions
            .iter()
            .map(|s| s.text.as_str())
            .collect();
        assert_eq!(texts[0], "date:2026-12-27");
        assert!(texts.contains(&"date:2026-12"));
        assert!(texts.contains(&"date:2026-11"));
        assert!(!texts.contains(&"date:2025"));
    }

    #[test]
    fn applies_completion_and_cursor() {
        let completion = complete("side:b res", 10, &[], &[]);
        let (text, cursor) = apply("side:b res", &completion, "result:");
        assert_eq!(text, "side:b result:");
        assert_eq!(cursor as usize, text.chars().count());
        let completion = complete("engine:yan result", 10, &["YaneuraOu".to_string()], &[]);
        let (text, cursor) = apply("engine:yan result", &completion, "engine:YaneuraOu");
        assert_eq!(text, "engine:YaneuraOu result");
        assert_eq!(cursor as usize, "engine:YaneuraOu ".chars().count());
    }

    #[test]
    fn handles_token_at_cursor_middle() {
        let completion = complete("res side:b", 3, &[], &[]);
        assert_eq!(completion.start_byte, 0);
        assert_eq!(completion.end_byte, 3);
        let (text, _) = apply("res side:b", &completion, "result:");
        assert_eq!(text, "result: side:b");
    }
}
