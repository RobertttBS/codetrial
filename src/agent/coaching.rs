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

/// Returns a private per-turn reminder for the live model when English coaching
/// is active and the interview is not ending.
pub(crate) fn coaching_reminder(state: &RuntimeState) -> Option<String> {
    if !state.english_coach_enabled || state.end_requested || state.ended {
        return None;
    }
    let text = if active_coaching_target(state).is_some() {
        "[SYSTEM EVENT] Private context, do not reply to it now. A coaching item is open. If the candidate's next speech is a repeat attempt, call `english_coaching` with action `passed` or `retry`; if they want to move on, call `skip`."
    } else {
        "[SYSTEM EVENT] Private context, do not reply to it now. When the candidate next finishes speaking, check their English before continuing the interview. If they spoke several sentences, check each one, including the middle ones; a long or technically interesting turn is not a reason to skip this. If it has a grammar error, Chinglish phrasing, or a wrong technical phrase, call `english_coaching` with action `show` for the single worst sentence, say the better sentence, and ask them to repeat it before any interview question. If words are unclear, ask what they meant; never agree with words you did not understand. If it is natural, too short to judge, or only an article or plural slip, continue the interview."
    };
    Some(text.to_string())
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
