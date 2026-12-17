//! Live coaching card publication to the candidate's browser.

use crate::agent::coaching::coaching_reminder;
use crate::agent::{RuntimeState, active_coaching_target};
use crate::gemini::GeminiLiveSession;
use crate::runtime::TOPIC_CONTROL;

use super::{RoomLink, browser_packet};

/// The coaching card state the page has not been shown yet, if any.
///
/// Mirrors `framework_progress_unpublished`: compares against what the page was
/// last told, so failed sends retry and rejoined pages receive any active card.
/// Returns `None` when coaching is disabled so flag-off sessions publish
/// nothing.
pub(in crate::livekit) fn coaching_card_unpublished(
    state: &RuntimeState,
) -> Option<Option<String>> {
    if !state.english_coach_enabled {
        return None;
    }
    let current = active_coaching_target(state);
    (current != state.coaching_published.as_deref()).then(|| current.map(str::to_string))
}

pub(in crate::livekit) fn coaching_card_message(target: Option<&str>) -> serde_json::Value {
    serde_json::json!({
        "type": "coaching_card",
        "target": target,
    })
}

pub(in crate::livekit) async fn flush_coaching_card(room: &RoomLink, state: &mut RuntimeState) {
    let Some(target) = coaching_card_unpublished(state) else {
        return;
    };
    match publish_coaching_card(room, target.as_deref()).await {
        Ok(()) => state.coaching_published = target,
        Err(error) => {
            eprintln!("Coaching card publish failed ({error}); retrying on the next tick");
        }
    }
}

async fn publish_coaching_card(
    room: &RoomLink,
    target: Option<&str>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    room.publish_data_within_notice_limit(browser_packet(
        TOPIC_CONTROL,
        &coaching_card_message(target),
    )?)
    .await?;
    Ok(())
}

pub(in crate::livekit) async fn send_coaching_reminder(
    gemini: &mut GeminiLiveSession,
    state: &mut RuntimeState,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let Some(reminder) = coaching_reminder(state) else {
        return Ok(());
    };
    if let Err(error) = super::send_plain_context(gemini, state, &reminder).await {
        eprintln!("Coaching reminder send failed ({error}); continuing");
    }
    Ok(())
}
