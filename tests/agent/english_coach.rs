//! What English Coach changes, and that a session without it is untouched.

use super::*;
use codetrial::runtime::RuntimeOptions;

#[test]
fn coaching_rules_and_the_wider_reply_cap_follow_the_setting() {
    let problem = get_problem(Some("two-sum"));
    for interview_mode in [InterviewMode::default(), InterviewMode::Whiteboard] {
        let build = |english_coach_enabled| {
            let options = RuntimeOptions {
                interview_mode,
                english_coach_enabled,
                ..Default::default()
            };
            build_instructions_for_plan(problem, 45, &options)
        };
        let off = build(false);
        assert!(off.contains("at most 3 short sentences"));
        assert!(!off.contains("ENGLISH COACH"));
        assert!(!off.contains("english_coaching"));

        let on = build(true);
        assert!(on.contains("at most 4 short sentences"));
        let (base, policy) = on.split_once("\n\nENGLISH COACH").unwrap();
        assert_eq!(base.replace("at most 4 short", "at most 3 short"), off);
        for action in [
            "`show`",
            "`passed`",
            "`retry`",
            "`skip`",
            "`askedInMandarin`",
            "Coaching comes first",
            "checked sentence by sentence",
            "wait me a second",
            "Give me a second.",
            "I'll define a deque and use it as a queue.",
            "How can I submit my answer?",
        ] {
            assert!(policy.contains(action), "{action}");
        }
    }
}

fn coach_rounds() -> ReportRounds {
    ReportRounds {
        behavioral_opened: true,
        follow_up_release: codetrial::agent::FollowUpRelease::All,
        communication_evidence: CommunicationEvidence::Sufficient,
    }
}

fn sample_coaching_items() -> Vec<CoachingItem> {
    vec![
        CoachingItem {
            said: "open a hash map to count number".to_string(),
            target: "Let's initialize a hash map to count the frequency of each value.".to_string(),
            note: "Use \"initialize\" instead of \"open\" for data structures.".to_string(),
            asked_in_mandarin: false,
            failed_attempts: 0,
            status: CoachingStatus::Practiced,
        },
        CoachingItem {
            said: "\u{628A}\u{53F3}\u{6307}\u{6A19}\u{5F80}\u{53F3}\u{79FB}\u{4E00}\u{683C}"
                .to_string(),
            target: "Next, I advance the right pointer by one step to expand the window."
                .to_string(),
            note: "Use \"advance the pointer\" when describing sliding windows.".to_string(),
            asked_in_mandarin: true,
            failed_attempts: 2,
            status: CoachingStatus::NeedsPractice,
        },
        CoachingItem {
            said: "it take O of n time".to_string(),
            target: "It takes O(n) time.".to_string(),
            note: String::new(),
            asked_in_mandarin: false,
            failed_attempts: 1,
            status: CoachingStatus::Active,
        },
    ]
}

#[test]
fn report_schema_and_system_instruction_toggle_cleanly_for_english_coach() {
    for assessed in [true, false] {
        assert_eq!(
            report_response_schema_for_coach(assessed, false),
            report_response_schema(assessed)
        );
        let on = report_response_schema_for_coach(assessed, true);
        let required = on["required"].as_array().unwrap();
        assert!(required.contains(&json!("minorSlips")));
        let ordering = on["propertyOrdering"].as_array().unwrap();
        assert!(ordering.contains(&json!("minorSlips")));
        let minor_slips = &on["properties"]["minorSlips"];
        assert_eq!(minor_slips["type"], "ARRAY");
        assert_eq!(minor_slips["minItems"], 0);
        assert_eq!(minor_slips["maxItems"], 8);
        assert_eq!(
            minor_slips["items"]["propertyOrdering"],
            json!(["said", "phrasing", "note"])
        );
        assert_eq!(
            minor_slips["items"]["required"],
            json!(["said", "phrasing", "note"])
        );
        for key in ["said", "phrasing", "note"] {
            assert_eq!(minor_slips["items"]["properties"][key]["type"], "STRING");
        }
    }

    for mode in [InterviewMode::Coding, InterviewMode::Whiteboard] {
        assert_eq!(
            report_system_instruction_for_coach(mode, false, false),
            report_system_instruction(mode)
        );
        assert_eq!(
            report_system_instruction_for_coach(mode, true, false),
            report_system_instruction_for_examples(mode, true)
        );
        let off = report_system_instruction(mode);
        let on = report_system_instruction_for_coach(mode, false, true);
        let (prefix, policy) = on.split_once("\n\nENGLISH COACH REPORT RULES:").unwrap();
        assert_eq!(prefix, off);
        for needle in [
            "minorSlips",
            "speech-recognition errors",
            "already coached live",
            "codingScore",
            "communicationScore",
            "decision",
            "frameworkAssessment",
            "Repeating a sentence that Jim supplied",
            "never comment on the candidate's English",
        ] {
            assert!(policy.contains(needle), "{needle}");
        }
    }
}

#[test]
fn coaching_notes_merge_statuses_mandarin_prefix_and_minor_slip_bounds() {
    let problem = get_problem(Some("two-sum"));
    let items = sample_coaching_items();
    let mut raw = valid_strict_report();
    let long = "x".repeat(260);
    let mut slips = vec![
        json!({
            "said": "  time complexity is O of n square  ",
            "phrasing": "  The time complexity is O of n squared.  ",
            "note": "  Say \"n squared\" (with -ed) rather than \"n square\".  ",
        }),
        json!("not an object"),
        json!({"said": "missing note", "phrasing": "x"}),
        json!({"said": "   ", "phrasing": "x", "note": "y"}),
        json!({"said": 123, "phrasing": "x", "note": "y"}),
        json!({
            "said": format!("  {long}  "),
            "phrasing": format!("{long}y"),
            "note": format!("note-{long}"),
        }),
    ];
    for idx in 0..8 {
        slips.push(json!({
            "said": format!("slip {idx}"),
            "phrasing": format!("phrased {idx}"),
            "note": format!("reason {idx}"),
        }));
    }
    raw["minorSlips"] = Value::Array(slips);

    let card = final_report_with_coach(
        Some(&raw),
        1,
        None,
        problem,
        coach_rounds(),
        InterviewMode::Coding,
        false,
        true,
        &items,
    );
    assert!(card.get("incomplete").is_none(), "{card}");
    assert!(card.get("minorSlips").is_none(), "{card}");

    let notes = card["englishCoachingNotes"].as_array().unwrap();
    // 3 live items + capped 8 minor slips = 11
    assert_eq!(notes.len(), 11, "{notes:?}");
    assert_eq!(
        notes[0],
        json!({
            "said": "open a hash map to count number",
            "phrasing": "Let's initialize a hash map to count the frequency of each value.",
            "note": "Use \"initialize\" instead of \"open\" for data structures.",
            "status": "Practiced live",
        })
    );
    assert_eq!(
        notes[1],
        json!({
            "said": format!("(Asked in Mandarin: {})", items[1].said),
            "phrasing": "Next, I advance the right pointer by one step to expand the window.",
            "note": "Use \"advance the pointer\" when describing sliding windows.",
            "status": "Needs practice",
        })
    );
    assert_eq!(
        notes[2],
        json!({
            "said": "it take O of n time",
            "phrasing": "It takes O(n) time.",
            "note": "",
            "status": "Needs practice",
        })
    );
    assert_eq!(
        notes[3],
        json!({
            "said": "time complexity is O of n square",
            "phrasing": "The time complexity is O of n squared.",
            "note": "Say \"n squared\" (with -ed) rather than \"n square\".",
            "status": "Minor slip (post-session note)",
        })
    );
    assert_eq!(notes[4]["said"].as_str().unwrap().chars().count(), 240);
    assert_eq!(notes[4]["phrasing"].as_str().unwrap().chars().count(), 240);
    assert_eq!(notes[4]["note"].as_str().unwrap().chars().count(), 240);
    assert_eq!(notes[4]["status"], "Minor slip (post-session note)");
    assert_eq!(notes[10]["said"], "slip 5");

    // Missing or non-array minorSlips never fails the report.
    for bad_slips in [None, Some(json!(null)), Some(json!("bad")), Some(json!({}))] {
        let mut candidate = valid_strict_report();
        if let Some(value) = bad_slips {
            candidate["minorSlips"] = value;
        }
        let result = final_report_with_coach(
            Some(&candidate),
            0,
            None,
            problem,
            coach_rounds(),
            InterviewMode::Coding,
            false,
            true,
            &[],
        );
        assert!(result.get("incomplete").is_none(), "{result}");
        assert_eq!(result["englishCoachingNotes"], json!([]));
    }
}

#[test]
fn fairness_checks_still_guard_narrative_fields_while_exempting_minor_slips() {
    let problem = get_problem(Some("two-sum"));
    let mut allowed = valid_strict_report();
    allowed["minorSlips"] = json!([
        {
            "said": "Two Sum problem pronunciation in Mandarin made me nervous",
            "phrasing": "pronunciation of Two Sum",
            "note": "Practice pronunciation instead of speaking in Mandarin.",
        }
    ]);
    let ok = validate_report_for_round_with_coach(
        &allowed,
        problem,
        coach_rounds(),
        InterviewMode::Coding,
        false,
        true,
    );
    assert!(ok.is_ok(), "{ok:?}");

    let mut bad_summary = valid_strict_report();
    bad_summary["summary"] = json!("Your broken English and accent made the explanation unclear.");
    assert!(
        validate_report_for_round_with_coach(
            &bad_summary,
            problem,
            coach_rounds(),
            InterviewMode::Coding,
            false,
            true,
        )
        .is_err()
    );

    let mut bad_improvement = valid_strict_report();
    bad_improvement["codingFeedback"]["improvements"][0] =
        json!("Improve your pronunciation when explaining complexity.");
    bad_improvement["improvementPlan"][0]["weakness"] =
        json!("Improve your pronunciation when explaining complexity.");
    assert!(
        validate_report_for_round_with_coach(
            &bad_improvement,
            problem,
            coach_rounds(),
            InterviewMode::Coding,
            false,
            true,
        )
        .is_err()
    );
}

#[test]
fn disabled_coach_rejects_minor_slips_and_omits_coaching_notes_and_fallback_keeps_live_items() {
    let problem = get_problem(Some("two-sum"));
    let items = sample_coaching_items();
    let mut with_slips = valid_strict_report();
    with_slips["minorSlips"] = json!([]);

    let off_rejected = validate_report_for_round_with_coach(
        &with_slips,
        problem,
        coach_rounds(),
        InterviewMode::Coding,
        false,
        false,
    );
    assert!(off_rejected.is_err());

    let off_valid = final_report_with_coach(
        Some(&valid_strict_report()),
        0,
        None,
        problem,
        coach_rounds(),
        InterviewMode::Coding,
        false,
        false,
        &items,
    );
    assert!(off_valid.get("englishCoachingNotes").is_none());

    let off_fallback = final_report_with_coach(
        None,
        0,
        Some("timeout"),
        problem,
        coach_rounds(),
        InterviewMode::Coding,
        false,
        false,
        &items,
    );
    assert_eq!(off_fallback["incomplete"], true);
    assert!(off_fallback.get("englishCoachingNotes").is_none());

    let on_fallback = final_report_with_coach(
        None,
        2,
        Some("timeout"),
        problem,
        coach_rounds(),
        InterviewMode::Coding,
        false,
        true,
        &items,
    );
    assert_eq!(on_fallback["incomplete"], true);
    assert_eq!(on_fallback["hintsUsed"], 2);
    let notes = on_fallback["englishCoachingNotes"].as_array().unwrap();
    assert_eq!(notes.len(), 3);
    assert_eq!(notes[0]["status"], "Practiced live");
    assert_eq!(notes[1]["status"], "Needs practice");
    assert_eq!(notes[2]["status"], "Needs practice");
}

#[test]
fn coaching_note_rows_drop_problem_names_and_personality_judgments() {
    let problem = get_problem(Some("two-sum"));
    let slip = |said: &str, phrasing: &str, note: &str| json!({ "said": said, "phrasing": phrasing, "note": note });
    let item = |said: &str, note: &str| CoachingItem {
        said: said.to_string(),
        target: "It takes linear time.".to_string(),
        note: note.to_string(),
        asked_in_mandarin: false,
        failed_attempts: 0,
        status: CoachingStatus::Practiced,
    };
    let mut raw = valid_strict_report();
    raw["minorSlips"] = json!([
        slip("this is two sum", "This is Two Sum.", "Capitalize it."),
        slip("Two Sum is easy", "It is easy.", "Add a subject."),
        slip("i loop", "I loop.", "You sounded nervous here."),
        slip("i loop", "I am nervous.", "Add a verb."),
        slip(
            "i am nervous about overflow",
            "I'm worried about overflow.",
            "Use worried."
        ),
        slip("lenght", "length", "Pronunciation: not the Mandarin sound."),
    ]);
    let items = [
        item("it take linear", "Add the s."),
        item("it take linear", "You seemed confident but rushed."),
    ];
    for (raw, note, expected) in [
        (
            Some(&raw),
            None,
            vec!["it take linear", "i am nervous about overflow", "lenght"],
        ),
        (None, Some("timed out"), vec!["it take linear"]),
    ] {
        let card = final_report_with_coach(
            raw,
            0,
            note,
            problem,
            coach_rounds(),
            InterviewMode::Coding,
            false,
            true,
            &items,
        );
        assert_eq!(card.get("incomplete").is_some(), raw.is_none(), "{card}");
        let said = card["englishCoachingNotes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["said"].as_str().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(said, expected);
    }
}

/// The page drops rows past its own cap in silence, so it has to hold every
/// live item and every minor slip the agent can send.
#[test]
fn the_page_keeps_every_coaching_note_the_agent_can_send() {
    let browser = std::fs::read_to_string("web/lib.js").expect("web/lib.js is readable");
    let (_, rest) = browser
        .split_once("export const MAX_COACHING_NOTES = ")
        .expect("web/lib.js declares MAX_COACHING_NOTES");
    let cap: usize = rest
        .split_once(';')
        .and_then(|(number, _)| number.trim().parse().ok())
        .expect("MAX_COACHING_NOTES is a number");

    let mut state = RuntimeState {
        english_coach_enabled: true,
        ..RuntimeState::default()
    };
    let mut raw = valid_strict_report();
    raw["minorSlips"] = Value::Array(
        (0..=cap)
            .map(|at| {
                codetrial::agent::apply_coaching_tool(
                    &mut state,
                    &json!({ "action": "show", "said": "x", "target": format!("Sentence {at}.") }),
                );
                json!({ "said": format!("slip {at}"), "phrasing": "x", "note": "y" })
            })
            .collect(),
    );
    let card = final_report_with_coach(
        Some(&raw),
        0,
        None,
        get_problem(Some("two-sum")),
        coach_rounds(),
        InterviewMode::Coding,
        false,
        true,
        &state.coaching_items,
    );
    assert_eq!(card["englishCoachingNotes"].as_array().unwrap().len(), cap);
}
