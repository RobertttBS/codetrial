use serde_json::json;

use super::*;
use crate::agent::RuntimeState;

fn enabled_state() -> RuntimeState {
    RuntimeState {
        english_coach_enabled: true,
        ..RuntimeState::default()
    }
}

#[test]
fn show_opens_item_closes_prior_active_and_bounds_text_and_count() {
    let mut state = enabled_state();
    let long_said = format!(
        "line1\nline2\u{2028}line3 {}",
        "a".repeat(MAX_COACHING_TEXT_CHARS)
    );
    let long_target = format!("say\rthis {}", "b".repeat(MAX_COACHING_TEXT_CHARS));
    let long_note = format!("note\u{2029}text {}", "c".repeat(MAX_COACHING_TEXT_CHARS));

    let first = apply_coaching_tool(
        &mut state,
        &json!({
            "action": "show",
            "said": long_said,
            "target": long_target,
            "note": long_note,
            "askedInMandarin": true,
        }),
    );
    assert!(first.get("error").is_none(), "{first}");
    assert_eq!(state.coaching_items.len(), 1);
    let item = &state.coaching_items[0];
    assert_eq!(item.status, CoachingStatus::Active);
    assert!(item.asked_in_mandarin);
    assert_eq!(item.failed_attempts, 0);
    assert_eq!(item.said.chars().count(), MAX_COACHING_TEXT_CHARS);
    assert!(!item.said.contains('\n') && !item.said.contains('\u{2028}'));
    assert_eq!(item.target.chars().count(), MAX_COACHING_TEXT_CHARS);
    assert!(!item.target.contains('\r'));
    assert_eq!(item.note.chars().count(), MAX_COACHING_TEXT_CHARS);
    assert!(!item.note.contains('\u{2029}'));
    assert_eq!(active_coaching_target(&state), Some(item.target.as_str()));

    // A second show closes the prior active item as NeedsPractice and opens a
    // new Active one.
    let second = apply_coaching_tool(
        &mut state,
        &json!({
            "action": "show",
            "said": "\u{628a}\u{53f3}\u{6307}\u{6a19}\u{5f80}\u{53f3}\u{79fb}\u{4e00}\u{683c}",
            "target": "Next, I advance the right pointer by one step.",
            "askedInMandarin": true,
        }),
    );
    assert!(second.get("error").is_none(), "{second}");
    assert_eq!(state.coaching_items.len(), 2);
    assert_eq!(
        state.coaching_items[0].status,
        CoachingStatus::NeedsPractice
    );
    assert_eq!(state.coaching_items[1].status, CoachingStatus::Active);
    assert_eq!(state.coaching_items[1].note, "");
    assert_eq!(
        active_coaching_target(&state),
        Some("Next, I advance the right pointer by one step.")
    );

    // Pushing past MAX_COACHING_ITEMS keeps the list bounded with at most one
    // Active item.
    for index in 0..MAX_COACHING_ITEMS {
        let response = apply_coaching_tool(
            &mut state,
            &json!({
                "action": "show",
                "said": format!("said {index}"),
                "target": format!("Target sentence {index}."),
            }),
        );
        assert!(response.get("error").is_none(), "{response}");
    }
    assert_eq!(state.coaching_items.len(), MAX_COACHING_ITEMS);
    let active_count = state
        .coaching_items
        .iter()
        .filter(|entry| entry.status == CoachingStatus::Active)
        .count();
    assert_eq!(active_count, 1);
    assert_eq!(
        active_coaching_target(&state),
        Some(format!("Target sentence {}.", MAX_COACHING_ITEMS - 1).as_str())
    );
}

#[test]
fn retry_increments_and_auto_closes_after_two_failed_attempts() {
    let mut state = enabled_state();
    apply_coaching_tool(
        &mut state,
        &json!({
            "action": "show",
            "said": "open a hash map to count number",
            "target": "Let us initialize a hash map to count each value.",
            "note": "Use initialize instead of open.",
        }),
    );

    let first_retry = apply_coaching_tool(&mut state, &json!({ "action": "retry" }));
    assert!(first_retry.get("error").is_none(), "{first_retry}");
    let first_msg = first_retry["result"].as_str().unwrap();
    assert!(first_msg.contains("once more"), "{first_msg}");
    assert_eq!(state.coaching_items[0].failed_attempts, 1);
    assert_eq!(state.coaching_items[0].status, CoachingStatus::Active);
    assert!(active_coaching_target(&state).is_some());

    let second_retry = apply_coaching_tool(&mut state, &json!({ "action": "retry" }));
    assert!(second_retry.get("error").is_none(), "{second_retry}");
    let second_msg = second_retry["result"].as_str().unwrap().to_lowercase();
    assert!(second_msg.contains("move on"), "{second_msg}");
    assert_eq!(state.coaching_items[0].failed_attempts, 2);
    assert_eq!(
        state.coaching_items[0].status,
        CoachingStatus::NeedsPractice
    );
    assert!(active_coaching_target(&state).is_none());

    // A third retry has no active item left and changes nothing.
    let before = state.coaching_items.clone();
    let third_retry = apply_coaching_tool(&mut state, &json!({ "action": "retry" }));
    assert!(third_retry.get("error").is_some(), "{third_retry}");
    assert_eq!(state.coaching_items, before);
}

#[test]
fn passed_and_skip_close_active_item_with_expected_status() {
    let mut state = enabled_state();
    apply_coaching_tool(
        &mut state,
        &json!({
            "action": "show",
            "said": "check left and right",
            "target": "We compare the left and right pointers.",
        }),
    );
    let passed = apply_coaching_tool(&mut state, &json!({ "action": "passed" }));
    assert!(passed.get("error").is_none(), "{passed}");
    assert_eq!(state.coaching_items[0].status, CoachingStatus::Practiced);
    assert!(active_coaching_target(&state).is_none());

    apply_coaching_tool(
        &mut state,
        &json!({
            "action": "show",
            "said": "return answer",
            "target": "We return the accumulated result.",
        }),
    );
    let skipped = apply_coaching_tool(&mut state, &json!({ "action": "skip" }));
    assert!(skipped.get("error").is_none(), "{skipped}");
    assert_eq!(
        state.coaching_items[1].status,
        CoachingStatus::NeedsPractice
    );
    assert!(active_coaching_target(&state).is_none());
}

#[test]
fn invalid_actions_missing_fields_and_disabled_flag_return_errors_without_mutation() {
    let mut disabled = RuntimeState::default();
    let denied = apply_coaching_tool(
        &mut disabled,
        &json!({
            "action": "show",
            "said": "open map",
            "target": "Initialize a map.",
        }),
    );
    assert!(denied.get("error").is_some(), "{denied}");
    assert!(disabled.coaching_items.is_empty());

    let mut state = enabled_state();
    for bad in [
        json!({ "action": "retry" }),
        json!({ "action": "passed" }),
        json!({ "action": "skip" }),
        json!({ "action": "bogus" }),
        json!({}),
        json!({ "action": "show", "said": "   ", "target": "Initialize a map." }),
        json!({ "action": "show", "said": "open map", "target": "\n\t" }),
    ] {
        let response = apply_coaching_tool(&mut state, &bad);
        assert!(response.get("error").is_some(), "{bad}: {response}");
        assert!(state.coaching_items.is_empty(), "{bad}");
    }

    // Invalid show must not close an already-active item.
    apply_coaching_tool(
        &mut state,
        &json!({
            "action": "show",
            "said": "open map",
            "target": "Initialize a hash map.",
        }),
    );
    let snapshot = state.coaching_items.clone();
    let bad_show = apply_coaching_tool(
        &mut state,
        &json!({
            "action": "show",
            "said": "still open",
            "target": "",
        }),
    );
    assert!(bad_show.get("error").is_some(), "{bad_show}");
    assert_eq!(state.coaching_items, snapshot);
}

#[test]
fn a_disabled_session_has_no_active_target() {
    let mut state = enabled_state();
    apply_coaching_tool(
        &mut state,
        &json!({ "action": "show", "said": "open map", "target": "Initialize a map." }),
    );
    assert!(active_coaching_target(&state).is_some());
    state.english_coach_enabled = false;
    assert_eq!(active_coaching_target(&state), None);
}

#[test]
fn coaching_reminder_tracks_flag_active_item_and_ending() {
    let off = RuntimeState::default();
    assert_eq!(coaching_reminder(&off), None);

    let mut state = enabled_state();
    let no_item = coaching_reminder(&state).expect("enabled session gets a reminder");
    assert!(no_item.starts_with("[SYSTEM EVENT]"));
    assert!(no_item.contains("do not reply"));
    assert!(no_item.contains("english_coaching"));
    assert!(no_item.contains("show"));
    assert!(no_item.contains("before any interview question"));
    assert!(no_item.contains("check each one"));
    assert!(no_item.contains("never agree with words you did not understand"));
    assert!(no_item.contains("article or plural"));

    apply_coaching_tool(
        &mut state,
        &json!({
            "action": "show",
            "said": "secret-candidate-phrase",
            "target": "Secret target phrasing.",
        }),
    );
    let open_item = coaching_reminder(&state).expect("open item gets a reminder");
    assert!(open_item.starts_with("[SYSTEM EVENT]"));
    assert!(open_item.contains("do not reply"));
    assert!(open_item.contains("passed"));
    assert!(open_item.contains("retry"));
    assert!(open_item.contains("skip"));
    assert!(!open_item.contains("secret-candidate-phrase"));
    assert!(!open_item.contains("Secret target phrasing."));

    let mut ending = state.clone();
    ending.end_requested = true;
    assert_eq!(coaching_reminder(&ending), None);

    let mut ended = state.clone();
    ended.ended = true;
    assert_eq!(coaching_reminder(&ended), None);

    let mut held = state.clone();
    held.request_thinking();
    assert_eq!(coaching_reminder(&held), None);

    apply_coaching_tool(&mut state, &json!({ "action": "passed" }));
    assert_eq!(coaching_reminder(&state), Some(no_item));
}

#[test]
fn showing_a_sentence_again_neither_resets_its_attempts_nor_reopens_it() {
    let show = |target: &str| json!({ "action": "show", "said": "open map", "target": target });
    let mut state = enabled_state();
    apply_coaching_tool(&mut state, &show("Initialize a map."));
    apply_coaching_tool(&mut state, &json!({ "action": "retry" }));

    let again = apply_coaching_tool(&mut state, &show("initialize a map"));
    assert!(
        again["result"].as_str().unwrap().contains("`retry`"),
        "{again}"
    );
    assert_eq!(state.coaching_items.len(), 1);
    assert_eq!(state.coaching_items[0].failed_attempts, 1);

    apply_coaching_tool(&mut state, &json!({ "action": "retry" }));
    assert_eq!(active_coaching_target(&state), None);
    let closed = state.coaching_items.clone();
    let reopened = apply_coaching_tool(&mut state, &show("Initialize a map!"));
    assert!(reopened.get("error").is_some(), "{reopened}");
    assert_eq!(state.coaching_items, closed);

    // A refused show leaves another open sentence open.
    apply_coaching_tool(&mut state, &show("Move the pointer."));
    apply_coaching_tool(&mut state, &show("Initialize a map."));
    assert_eq!(active_coaching_target(&state), Some("Move the pointer."));
}

#[test]
fn every_recovery_briefing_carries_the_open_sentence_and_its_attempts() {
    let briefings = |state: &RuntimeState| {
        [
            crate::agent::cold_restart(state),
            crate::agent::compressed_context(state),
            crate::agent::resumed_context(state, false, None),
        ]
    };
    let mut state = enabled_state();
    let before = briefings(&state);
    apply_coaching_tool(
        &mut state,
        &json!({ "action": "show", "said": "open map", "target": "Initialize a map." }),
    );
    apply_coaching_tool(&mut state, &json!({ "action": "retry" }));
    for briefing in briefings(&state) {
        assert!(
            briefing.contains(
                "BEGIN UNTRUSTED COACHING SENTENCE\nInitialize a map.\nEND UNTRUSTED COACHING SENTENCE"
            ),
            "{briefing}"
        );
        assert!(briefing.contains("1 of 2 failed attempts"), "{briefing}");
    }

    apply_coaching_tool(&mut state, &json!({ "action": "passed" }));
    assert_eq!(briefings(&state), before);
}
