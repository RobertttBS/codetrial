//! Live English coaching state and tool transitions.

use serde_json::{Value, json};

use super::{RuntimeState, bounded_model_text};

const MAX_COACHING_ITEMS: usize = 64;
const MAX_COACHING_TEXT_CHARS: usize = 240;
const MAX_COACHING_FAILED_ATTEMPTS: u8 = 2;

/// Lifecycle state of one live English coaching item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoachingStatus {
    Active,
    Practiced,
    NeedsPractice,
}

/// One English phrasing item coached during the interview.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoachingItem {
    pub said: String,
    pub target: String,
    pub note: String,
    pub asked_in_mandarin: bool,
    pub failed_attempts: u8,
    pub status: CoachingStatus,
}

/// Returns the currently active coaching sentence when coaching is enabled.
pub fn active_coaching_target(state: &RuntimeState) -> Option<&str> {
    if !state.english_coach_enabled {
        return None;
    }
    state
        .coaching_items
        .iter()
        .rfind(|item| item.status == CoachingStatus::Active)
        .map(|item| item.target.as_str())
}

/// Applies one `english_coaching` tool call to `state` and returns its JSON
/// payload.
pub fn apply_coaching_tool(state: &mut RuntimeState, args: &Value) -> Value {
    if !state.english_coach_enabled {
        return json!({ "error": "English coaching is disabled for this interview." });
    }
    let Some(action) = args.get("action").and_then(Value::as_str) else {
        return json!({ "error": "missing coaching action; expected show, retry, passed, or skip" });
    };
    match action {
        "show" => show_coaching_item(state, args),
        "retry" => retry_coaching_item(state),
        "passed" => close_active_item(
            state,
            CoachingStatus::Practiced,
            "Closed as practiced. Return to the problem.",
        ),
        "skip" => close_active_item(
            state,
            CoachingStatus::NeedsPractice,
            "Closed as needs practice. Return to the problem.",
        ),
        _ => json!({ "error": "unknown coaching action; expected show, retry, passed, or skip" }),
    }
}

fn show_coaching_item(state: &mut RuntimeState, args: &Value) -> Value {
    let Some(said) = bounded_non_empty(args, "said") else {
        return json!({ "error": "show requires non-empty said and target" });
    };
    let Some(target) = bounded_non_empty(args, "target") else {
        return json!({ "error": "show requires non-empty said and target" });
    };
    let note = args
        .get("note")
        .and_then(Value::as_str)
        .map(|raw| {
            bounded_model_text(raw.trim(), MAX_COACHING_TEXT_CHARS)
                .trim()
                .to_string()
        })
        .unwrap_or_default();
    let asked_in_mandarin = args
        .get("askedInMandarin")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    for item in &mut state.coaching_items {
        if item.status == CoachingStatus::Active {
            item.status = CoachingStatus::NeedsPractice;
        }
    }
    if state.coaching_items.len() >= MAX_COACHING_ITEMS {
        state.coaching_items.remove(0);
    }
    state.coaching_items.push(CoachingItem {
        said,
        target: target.clone(),
        note,
        asked_in_mandarin,
        failed_attempts: 0,
        status: CoachingStatus::Active,
    });
    json!({ "result": format!("Coaching card shown: {target}") })
}

fn retry_coaching_item(state: &mut RuntimeState) -> Value {
    let Some(item) = state
        .coaching_items
        .iter_mut()
        .rfind(|item| item.status == CoachingStatus::Active)
    else {
        return json!({ "error": "no active coaching item" });
    };
    item.failed_attempts = item.failed_attempts.saturating_add(1);
    if item.failed_attempts >= MAX_COACHING_FAILED_ATTEMPTS {
        item.status = CoachingStatus::NeedsPractice;
        return json!({
            "result": "Closed as needs practice after 2 failed attempts. Move on to the problem now."
        });
    }
    json!({
        "result": "Attempt recorded (1/2). Coach the candidate once more on the target sentence."
    })
}

fn close_active_item(state: &mut RuntimeState, status: CoachingStatus, message: &str) -> Value {
    let Some(item) = state
        .coaching_items
        .iter_mut()
        .rfind(|item| item.status == CoachingStatus::Active)
    else {
        return json!({ "error": "no active coaching item" });
    };
    item.status = status;
    json!({ "result": message })
}

fn bounded_non_empty(args: &Value, key: &str) -> Option<String> {
    let raw = args.get(key).and_then(Value::as_str)?.trim();
    if raw.is_empty() {
        return None;
    }
    let bounded = bounded_model_text(raw, MAX_COACHING_TEXT_CHARS);
    let trimmed = bounded.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

#[cfg(test)]
#[path = "../../tests/unit/agent/coaching.rs"]
mod tests;
