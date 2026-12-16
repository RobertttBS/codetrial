/// Only a literal true carries the English Coach setting, the same rule
/// `token_carries_candidate_led_only_when_true` holds `candidateLed` to.
#[test]
fn token_carries_english_coach_only_when_true() {
    let config = TokenConfig {
        api_key: "key",
        api_secret: "secret",
        server_url: "wss://example.test",
        recording_max_min: None,
        default_duration_min: DEFAULT_DURATION_MIN,
    };
    let metadata = |body: &[u8]| -> Value {
        let response = token_response(&config, body, "room", "candidate", 2_000).unwrap();
        serde_json::from_str(claims(&response.token)["metadata"].as_str().unwrap()).unwrap()
    };

    let enabled = metadata(br#"{"englishCoach":true}"#);
    assert_eq!(enabled["englishCoach"], true);
    assert!(
        codetrial::agent::parse_participant_metadata(Some(&enabled.to_string()))
            .english_coach_enabled
    );
    let whiteboard = metadata(br#"{"englishCoach":true,"interviewMode":"whiteboard"}"#);
    assert_eq!(whiteboard["englishCoach"], true);

    for body in [
        br#"{}"#.as_slice(),
        br#"{"englishCoach":false}"#.as_slice(),
        br#"{"englishCoach":"true"}"#.as_slice(),
        br#"{"englishCoach":1}"#.as_slice(),
    ] {
        assert!(metadata(body).get("englishCoach").is_none());
    }
}
