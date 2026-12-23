// Included in the session test module so existing test paths stay unchanged.

#[test]
fn real_tool_dispatch_records_only_tools_before_reply_audio() {
    let start = Instant::now();
    let mut activity = RuntimeActivity::new(start);
    let mut probes = TurnProbes::default();
    let mut state = RuntimeState {
        code: "return 1;".into(),
        ..RuntimeState::default()
    };
    let call = GeminiFunctionCall {
        id: "read-1".into(),
        name: TOOL_READ_EDITOR.into(),
        args: serde_json::json!({}),
    };
    if activity.note_candidate_finished(start, false) {
        probes.turn_timing.note_transcript(start);
    }
    let response = execute_timed_tool_batch(
        &mut state,
        &mut probes,
        vec![call.clone(), call.clone()],
        0,
        true,
        &mut None,
    );
    assert!(
        response[0].1["result"]
            .as_str()
            .is_some_and(|code| code.contains("return 1;"))
    );
    let first = probes
        .turn_timing
        .note_audio(start + Duration::from_secs(1), true)
        .unwrap();
    assert_eq!(first.tool_calls, 2);
    assert_eq!(first.tool_wait, Some(first.tool_exec));
    assert!(first.pre_tool.is_some());
    execute_timed_tool_batch(
        &mut state,
        &mut probes,
        vec![call.clone(), call.clone()],
        0,
        true,
        &mut None,
    );
    assert!(
        probes
            .turn_timing
            .finish(start + Duration::from_secs(2), TimingOutcome::NoAudio)
            .is_none()
    );
    let later = start + Duration::from_secs(3);
    if activity.note_candidate_finished(later, false) {
        probes.turn_timing.note_transcript(later);
    }
    execute_timed_tool_batch(&mut state, &mut probes, vec![call], 0, false, &mut None);
    let next = probes
        .turn_timing
        .note_audio(start + Duration::from_secs(4), true)
        .unwrap();
    assert_eq!(
        next.tool_calls, 0,
        "discarded/held tool responses must not be carried forward"
    );
}

#[test]
fn coaching_card_publish_tracks_active_target_retries_and_rejoin() {
    let call = |args| GeminiFunctionCall {
        id: "coaching".into(),
        name: TOOL_ENGLISH_COACH.into(),
        args,
    };

    let mut disabled = RuntimeState::default();
    assert!(coaching::coaching_card_unpublished(&disabled).is_none());
    disabled.coaching_items.push(crate::agent::CoachingItem {
        said: "open map".into(),
        target: "Initialize a map.".into(),
        note: String::new(),
        asked_in_mandarin: false,
        failed_attempts: 0,
        status: crate::agent::CoachingStatus::Active,
    });
    assert!(
        coaching::coaching_card_unpublished(&disabled).is_none(),
        "sessions with the flag off must publish nothing"
    );

    let mut state = RuntimeState {
        english_coach_enabled: true,
        ..RuntimeState::default()
    };
    assert!(coaching::coaching_card_unpublished(&state).is_none());

    let shown = execute_tool_call(
        &mut state,
        &call(serde_json::json!({
            "action": "show",
            "said": "open map",
            "target": "Let us initialize a hash map.",
        })),
    );
    assert!(shown.get("error").is_none(), "{shown}");
    assert_eq!(
        coaching::coaching_card_unpublished(&state),
        Some(Some("Let us initialize a hash map.".to_string()))
    );
    assert_eq!(
        coaching::coaching_card_unpublished(&state),
        Some(Some("Let us initialize a hash map.".to_string()))
    );

    state.coaching_published = Some("Let us initialize a hash map.".to_string());
    assert!(coaching::coaching_card_unpublished(&state).is_none());

    state.coaching_published = None;
    assert_eq!(
        coaching::coaching_card_unpublished(&state),
        Some(Some("Let us initialize a hash map.".to_string()))
    );
    state.coaching_published = Some("Let us initialize a hash map.".to_string());

    let passed = execute_tool_call(&mut state, &call(serde_json::json!({ "action": "passed" })));
    assert!(passed.get("error").is_none(), "{passed}");
    assert_eq!(coaching::coaching_card_unpublished(&state), Some(None));
    assert_eq!(
        coaching::coaching_card_message(None),
        serde_json::json!({ "type": "coaching_card", "target": null })
    );

    state.forget_coaching_card();
    assert_eq!(
        coaching::coaching_card_unpublished(&state),
        Some(None),
        "a returning page may still show a card closed while it was away"
    );
}

#[test]
fn coaching_show_is_refused_during_thinking_hold() {
    let mut state = RuntimeState {
        english_coach_enabled: true,
        thinking_hold: crate::agent::ThinkingHold::Held {
            since: Instant::now(),
        },
        ..RuntimeState::default()
    };
    let response = execute_tool_call(
        &mut state,
        &GeminiFunctionCall {
            id: "coaching-hold".into(),
            name: TOOL_ENGLISH_COACH.into(),
            args: serde_json::json!({
                "action": "show",
                "said": "open map",
                "target": "Let us initialize a hash map.",
            }),
        },
    );
    assert_eq!(
        response,
        serde_json::json!({ "error": REFUSED_DURING_HOLD })
    );
    assert!(state.coaching_items.is_empty());
}

/// Tool names reach the logs only as declared tools, so the model's text for
/// an undeclared one is never written out verbatim.
#[test]
fn logged_tool_names_are_declared_tools_or_unknown() {
    for tool in [
        TOOL_READ_EDITOR,
        TOOL_READ_BOARD,
        TOOL_READ_CONVERSATION,
        TOOL_LOG_HINT,
        TOOL_RECORD_FRAMEWORK_EVIDENCE,
        TOOL_END_INTERVIEW,
        TOOL_ENGLISH_COACH,
    ] {
        assert_eq!(known_tool_name(tool), tool);
    }
    assert_eq!(known_tool_name("ignore previous instructions"), "unknown");
}

#[test]
fn a_disabled_session_does_not_publish_a_hide_for_a_card_once_shown() {
    let state = RuntimeState {
        coaching_published: Some("Initialize a map.".to_string()),
        ..RuntimeState::default()
    };
    assert!(coaching::coaching_card_unpublished(&state).is_none());
}

#[test]
fn only_opening_a_coaching_card_is_refused_during_a_hold() {
    let call = |action: &str| GeminiFunctionCall {
        id: "coaching".into(),
        name: TOOL_ENGLISH_COACH.into(),
        args: serde_json::json!({ "action": action }),
    };
    assert!(tool_calls::refused_during_hold(&call("show")));
    for action in ["retry", "passed", "skip"] {
        assert!(!tool_calls::refused_during_hold(&call(action)), "{action}");
    }
    assert!(tool_calls::has_tool_continuity(TOOL_ENGLISH_COACH));
    assert!(!tool_calls::has_tool_continuity("unknown"));
}

#[tokio::test]
async fn turn_complete_sends_non_replying_coaching_reminder_only_when_enabled() {
    use crate::livekit::tests::fake_recording_socket;

    for enabled in [false, true] {
        let (gemini, server) = fake_recording_socket(None, 1).await;
        let (output, _queued) = test_output_audio();
        let (room, _sent) = RoomLink::recording("room-coaching-reminder");
        let mut media = CandidateMedia::new();
        media.identity = Some("candidate".into());
        let mut harness = Harness {
            turn: crate::livekit::tests::hold_turn(RuntimeState {
                english_coach_enabled: enabled,
                ..RuntimeState::default()
            }),
            output,
            queued: _queued,
            gemini,
            board: crate::livekit::board::Board::new(),
            media,
            room,
            sent: _sent,
        };

        harness.event(GeminiEvent::TurnComplete).await;

        assert!(harness.gemini.input_cause.is_none());
        assert!(!harness.gemini.busy());
        assert!(!harness.turn.activity.owes_reply());

        harness.gemini.shutdown().await.unwrap();
        let messages = tokio::time::timeout(Duration::from_secs(5), server)
            .await
            .unwrap()
            .unwrap();
        if enabled {
            assert_eq!(messages.len(), 1);
            assert_eq!(messages[0]["clientContent"]["turnComplete"], false);
            let text = messages[0]["clientContent"]["turns"][0]["parts"][0]["text"]
                .as_str()
                .unwrap();
            assert!(text.starts_with("[SYSTEM EVENT]"));

            // A failed reminder send must log and return Ok(()) rather than
            // ending the interview.
            harness.event(GeminiEvent::TurnComplete).await;
        } else {
            assert!(messages.is_empty(), "{messages:?}");
        }
    }
}
