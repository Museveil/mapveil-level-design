//! Token, substring, and fuzzy subsequence scoring helpers.

use super::SearchScope;
use crate::fields::FieldValue;

/// Computes a match score for a single lowercase token against `text_lower`.
/// Returns `None` when the token does not match even as a subsequence.
fn score_token(token: &str, text_lower: &str) -> Option<i32> {
    if token.is_empty() {
        return Some(0);
    }
    if text_lower == token {
        return Some(120);
    }
    if text_lower.starts_with(token) {
        return Some(90);
    }
    if let Some(pos) = text_lower.find(token) {
        let boundary = pos == 0
            || text_lower
                .as_bytes()
                .get(pos.saturating_sub(1))
                .is_some_and(|b| !b.is_ascii_alphanumeric());
        let base = if boundary { 75 } else { 55 };
        return Some((base - (pos as i32).min(25)).max(20));
    }

    // Ordered fuzzy subsequence fallback.
    let mut t_chars = text_lower.chars().enumerate();
    let mut score = 0;
    let mut last_idx: Option<usize> = None;
    for ch in token.chars() {
        let found = t_chars.find(|(_, tc)| *tc == ch);
        let (idx, _) = found?;
        if let Some(prev) = last_idx {
            let gap = idx.saturating_sub(prev + 1);
            score += if gap == 0 {
                10
            } else {
                (6 - gap as i32).max(1)
            };
        } else {
            score += 8 - (idx as i32).min(6);
        }
        last_idx = Some(idx);
    }
    Some(score.max(1))
}

/// Scores a multi-token query against primary `title` and secondary `extra` text.
/// Every whitespace-separated token must match either `title` or `extra`.
pub fn score_match(query_lower: &str, title: &str, extra: &str) -> Option<i32> {
    if query_lower.is_empty() {
        return Some(10);
    }
    let title_l = title.to_lowercase();
    let extra_l = extra.to_lowercase();
    let mut total = 0;
    let mut saw_token = false;
    for token in query_lower.split_whitespace() {
        saw_token = true;
        let t_score = score_token(token, &title_l);
        let e_score = score_token(token, &extra_l).map(|s| s / 2);
        let best = match (t_score, e_score) {
            (Some(a), Some(b)) => a.max(b),
            (Some(a), None) => a,
            (None, Some(b)) => b,
            (None, None) => return None,
        };
        total += best;
    }
    saw_token.then_some(total)
}

pub(super) fn field_value_text(value: &FieldValue) -> Option<String> {
    match value {
        FieldValue::String(s) | FieldValue::Multilines(s) | FieldValue::FilePath(s) => {
            (!s.is_empty()).then(|| s.clone())
        }
        FieldValue::Enum(s) => (!s.is_empty()).then(|| s.clone()),
        FieldValue::Int(i) => Some(i.to_string()),
        FieldValue::Array(items) => {
            let parts: Vec<String> = items.iter().filter_map(field_value_text).collect();
            (!parts.is_empty()).then(|| parts.join(" "))
        }
        _ => None,
    }
}

/// Parses optional leading filter prefixes (`#` levels/worlds, `@` entities, `:` defs).
pub(super) fn parse_prefix(raw: &str, default_scope: SearchScope) -> (SearchScope, &str) {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix('#') {
        (SearchScope::LevelsAndWorlds, rest.trim())
    } else if let Some(rest) = trimmed.strip_prefix('@') {
        (default_scope, rest.trim())
    } else if let Some(rest) = trimmed.strip_prefix(':') {
        (SearchScope::Definitions, rest.trim())
    } else {
        (default_scope, trimmed)
    }
}
