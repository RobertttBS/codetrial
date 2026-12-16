// Part of gemini.rs: included in place, so every item here shares that file's
// module.

#[test]
fn every_failing_path_is_named_before_a_second_error_on_one() {
    let mut errors = Vec::new();
    for field in 0..4 {
        for rule in 0..3 {
            errors.push(format!(
                "$.codingFeedback.improvements[{field}]: rule {rule}"
            ));
        }
    }
    errors.push("$.improvementPlan[1].successCriterion: rule 0".to_string());
    let bounded = bounded_errors(&errors);
    assert_eq!(bounded.len(), 12);
    assert!(bounded.contains(&errors[12]), "{bounded:?}");

    // What was dropped is a second or third error on a path already named, and
    // the order validation found them in is kept.
    for field in 0..4 {
        let path = format!("$.codingFeedback.improvements[{field}]:");
        assert!(bounded.iter().any(|error| error.starts_with(&path)));
    }
    let found = bounded
        .iter()
        .map(|error| errors.iter().position(|e| e == error).unwrap())
        .collect::<Vec<_>>();
    assert!(found.is_sorted(), "{found:?}");
}

#[test]
fn english_coach_report_request_toggles_schema_and_system_instruction() {
    let off = generate_report_request("score this", EDITOR, true, GENERATION_SEED);
    assert_eq!(
        off["systemInstruction"]["parts"][0]["text"],
        crate::agent::report_system_instruction(InterviewMode::Coding)
    );
    assert_eq!(
        off["generationConfig"]["responseSchema"],
        crate::agent::report_response_schema(true)
    );

    let on = generate_report_request(
        "score this",
        ReportMaterial {
            english_coach_enabled: true,
            ..EDITOR
        },
        true,
        GENERATION_SEED,
    );
    assert_eq!(
        on["systemInstruction"]["parts"][0]["text"],
        crate::agent::report_system_instruction_for_coach(InterviewMode::Coding, false, true)
    );
    assert_eq!(
        on["generationConfig"]["responseSchema"],
        crate::agent::report_response_schema_for_coach(true, true)
    );
}

#[test]
fn english_coach_repair_and_salvage_preserve_minor_slips_and_still_guard_summary() {
    let mut bad = valid_report();
    bad["summary"] = json!("Your broken English and accent made the explanation unclear.");
    bad["minorSlips"] = json!([
        {
            "said": "open a hash map",
            "phrasing": "initialize a hash map",
            "note": "Check pronunciation of initialize."
        }
    ]);

    let step = ReportAttempts {
        drawing_received: false,
        held: None,
        rounds: rounds(true),
        mode: InterviewMode::Coding,
        english_coach_enabled: true,
    }
    .step("original", &bad.to_string(), 0, report_problem());
    match step {
        ReportStep::Repair(prompt, failure) => {
            let errors_line = prompt
                .split("Invalid response JSON string:")
                .next()
                .unwrap();
            assert!(errors_line.contains("$.summary"), "{errors_line}");
            assert!(!errors_line.contains("minorSlips"), "{errors_line}");
            assert!(!failure.to_string().contains("minorSlips"), "{failure}");
        }
        _ => panic!("expected repair when summary has prohibited phrasing"),
    }

    let mut salvageable = valid_report();
    salvageable["improvementPlan"][0]["selfReview"] =
        json!(["Notice whether you sounded confident."]);
    salvageable["minorSlips"] = json!([
        {
            "said": "O of n square",
            "phrasing": "O of n squared",
            "note": "Use the -ed form squared."
        }
    ]);
    let salvage = salvage_report(
        salvageable,
        0,
        report_problem(),
        rounds(true),
        InterviewMode::Coding,
        false,
        true,
    )
    .expect("minorSlips must survive salvage");
    assert_eq!(salvage.removed.checks, 1);
    assert_eq!(
        salvage.report["minorSlips"],
        json!([
            {
                "said": "O of n square",
                "phrasing": "O of n squared",
                "note": "Use the -ed form squared."
            }
        ])
    );
}
