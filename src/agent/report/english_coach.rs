//! Post-session English Coach report schema, `minorSlips` extraction, and
//! `englishCoachingNotes` assembly.

use serde_json::{Value, json};

use super::{JUDGMENT_RULES, refused_judgments};
use crate::agent::{
    CoachingItem, CoachingStatus, Problem, bounded_model_text, names_published_problem,
};

pub(super) const MAX_MINOR_SLIPS: usize = 8;
const MAX_COACHING_NOTE_TEXT_CHARS: usize = 240;

const STATUS_PRACTICED_LIVE: &str = "Practiced live";
const STATUS_NEEDS_PRACTICE: &str = "Needs practice";
const STATUS_MINOR_SLIP: &str = "Minor slip (post-session note)";

pub(super) fn attach_minor_slips_schema(schema: &mut Value) {
    let Some(root) = schema.as_object_mut() else {
        return;
    };
    for list_key in ["propertyOrdering", "required"] {
        if let Some(items) = root.get_mut(list_key).and_then(Value::as_array_mut) {
            items.push(json!("minorSlips"));
        }
    }
    if let Some(properties) = root.get_mut("properties").and_then(Value::as_object_mut) {
        properties.insert("minorSlips".to_string(), minor_slips_schema());
    }
}

fn minor_slips_schema() -> Value {
    let text = || json!({ "type": "STRING" });
    json!({
        "type": "ARRAY",
        "minItems": 0,
        "maxItems": MAX_MINOR_SLIPS,
        "items": {
            "type": "OBJECT",
            "propertyOrdering": ["said", "phrasing", "note"],
            "properties": {
                "said": text(),
                "phrasing": text(),
                "note": text(),
            },
            "required": ["said", "phrasing", "note"]
        }
    })
}

/// Removes `minorSlips` before `exact_keys` and the observable-judgment /
/// published-name scans inspect the report, and normalizes any well-formed
/// items. Missing or malformed `minorSlips` values yield an empty list so they
/// never fail the report.
pub(super) fn strip_minor_slips(raw: &Value) -> (Value, Vec<Value>) {
    let Some(object) = raw.as_object() else {
        return (raw.clone(), Vec::new());
    };
    let mut stripped = object.clone();
    let slips = stripped
        .remove("minorSlips")
        .as_ref()
        .map(normalize_minor_slips)
        .unwrap_or_default();
    (Value::Object(stripped), slips)
}

fn normalize_minor_slips(value: &Value) -> Vec<Value> {
    let Some(items) = value.as_array() else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(normalize_minor_slip)
        .take(MAX_MINOR_SLIPS)
        .collect()
}

fn normalize_minor_slip(item: &Value) -> Option<Value> {
    let object = item.as_object()?;
    let said = bounded_non_empty(object.get("said")?)?;
    let phrasing = bounded_non_empty(object.get("phrasing")?)?;
    let note = bounded_non_empty(object.get("note")?)?;
    Some(json!({
        "said": said,
        "phrasing": phrasing,
        "note": note,
    }))
}

fn bounded_non_empty(value: &Value) -> Option<String> {
    let raw = value.as_str()?.trim();
    if raw.is_empty() {
        return None;
    }
    let bounded = bounded_model_text(raw, MAX_COACHING_NOTE_TEXT_CHARS);
    let trimmed = bounded.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// Whether one row may reach the candidate. The rows skip the report
/// validator, so a refused one is dropped here rather than spending a repair.
/// `said` quotes the candidate, so only the problem's name is refused in it,
/// and the two language rules do not apply to notes about their English.
fn publishable(title: &str, said: &str, phrasing: &str, note: &str) -> bool {
    let named = [said, phrasing, note]
        .iter()
        .any(|text| names_published_problem(title, text));
    let judged = [phrasing, note].iter().any(|text| {
        refused_judgments(text, false)
            .iter()
            .any(|(reason, _)| *reason == JUDGMENT_RULES[0].reason)
    });
    !named && !judged
}

/// Builds the server-owned `englishCoachingNotes` array: live coaching items
/// first (with Mandarin prefix and live status), followed by the minor slips
/// `strip_minor_slips` already normalized.
fn build_english_coaching_notes(
    coaching_items: &[CoachingItem],
    minor_slips: &[Value],
    title: &str,
) -> Value {
    let mut notes = Vec::with_capacity(coaching_items.len() + minor_slips.len());
    for item in coaching_items {
        if !publishable(title, &item.said, &item.target, &item.note) {
            continue;
        }
        let said = if item.asked_in_mandarin {
            format!("(Asked in Mandarin: {})", item.said)
        } else {
            item.said.clone()
        };
        let status = match item.status {
            CoachingStatus::Practiced => STATUS_PRACTICED_LIVE,
            CoachingStatus::NeedsPractice | CoachingStatus::Active => STATUS_NEEDS_PRACTICE,
        };
        notes.push(json!({
            "said": said,
            "phrasing": item.target,
            "note": item.note,
            "status": status,
        }));
    }
    for slip in minor_slips {
        let field = |key: &str| slip[key].as_str().unwrap_or_default();
        if !publishable(title, field("said"), field("phrasing"), field("note")) {
            continue;
        }
        notes.push(json!({
            "said": slip["said"],
            "phrasing": slip["phrasing"],
            "note": slip["note"],
            "status": STATUS_MINOR_SLIP,
        }));
    }
    Value::Array(notes)
}

pub(super) fn attach_english_coaching_notes(
    report: &mut Value,
    coaching_items: &[CoachingItem],
    problem: &Problem,
) {
    let Some(object) = report.as_object_mut() else {
        return;
    };
    let slips = object
        .remove("minorSlips")
        .and_then(|value| value.as_array().cloned())
        .unwrap_or_default();
    object.insert(
        "englishCoachingNotes".to_string(),
        build_english_coaching_notes(coaching_items, &slips, problem.source_title().unwrap_or("")),
    );
}
