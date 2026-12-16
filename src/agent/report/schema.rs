//! The Gemini response schema for the interview report.

use super::RUBRIC_VERSION;
use super::english_coach::attach_minor_slips_schema;

/// The follow-ups the brief numbered, judged at most once each, and never
/// more of them than the problem has.
pub(crate) const MAX_FOLLOW_UPS: usize = 3;

pub(super) const IMPROVEMENT_PHASES: [&str; 10] = [
    "Repeat",
    "Example",
    "Algorithm",
    "Coding",
    "Test",
    "Optimizations",
    "Situation",
    "Task",
    "Action",
    "Result",
];

pub fn report_response_schema(communication_assessed: bool) -> serde_json::Value {
    report_response_schema_for_coach(communication_assessed, false)
}

pub fn report_response_schema_for_coach(
    communication_assessed: bool,
    english_coach_enabled: bool,
) -> serde_json::Value {
    // `responseSchema` accepts only Gemini's OpenAPI subset, which has no
    // `additionalProperties`: sending it fails the whole call with a 400 naming
    // an unknown field, so every report came back as the incomplete fallback.
    // Object closure is enforced on the response instead, by the `unknown
    // field` arm of `validate_report_candidate`. Array and numeric bounds are
    // in the subset and are still sent.
    let text = || serde_json::json!({ "type": "STRING" });
    let strings = |min: u32, max: u32| {
        serde_json::json!({
            "type": "ARRAY", "minItems": min, "maxItems": max,
            "items": { "type": "STRING" }
        })
    };
    let coding_feedback = serde_json::json!({
        "type": "OBJECT",
        "propertyOrdering": ["strengths", "improvements"],
        "properties": { "strengths": strings(2, 4), "improvements": strings(2, 4) },
        "required": ["strengths", "improvements"]
    });
    let communication_max = if communication_assessed { 4 } else { 0 };
    let communication_feedback = serde_json::json!({
        "type": "OBJECT",
        "propertyOrdering": ["strengths", "improvements"],
        "properties": {
            "strengths": strings(0, communication_max),
            "improvements": strings(0, communication_max)
        },
        "required": ["strengths", "improvements"]
    });
    let plan = serde_json::json!({
        "type": "OBJECT",
        "propertyOrdering": ["phase", "weakness", "impact", "frequency", "drill", "durationMin", "successCriterion", "selfReview"],
        "properties": {
            "phase": { "type": "STRING", "enum": IMPROVEMENT_PHASES },
            "weakness": text(), "impact": { "type": "STRING", "enum": ["high", "medium", "low"] },
            "frequency": { "type": "INTEGER", "minimum": 1, "maximum": 99 },
            "drill": text(), "durationMin": { "type": "INTEGER", "minimum": 1, "maximum": 30 },
            "successCriterion": text(), "selfReview": strings(1, 4)
        },
        "required": ["phase", "weakness", "impact", "frequency", "drill", "durationMin", "successCriterion", "selfReview"]
    });

    // No `weaknessTags`: `apply_weakness_tags` derives the row from the plan
    // and overwrote whatever the model wrote, so asking for it bought output
    // tokens, each a repeated improvement, that nothing ever read. `evidence`
    // comes before the score, so the grader names what it saw before it scores,
    // as a human grader would; `final_report` drops it, so the stored row is
    // phase and score as before.
    let assessment_row = serde_json::json!({
        "type": "OBJECT", "propertyOrdering": ["phase", "evidence", "score"],
        "properties": {
            "phase": { "type": "STRING", "enum": IMPROVEMENT_PHASES },
            "evidence": {
                "type": "STRING", "nullable": true,
                "description": "The candidate's own words, code or test run that show this phase, quoted or pointed to; null when nothing shows it."
            },
            "score": { "type": "INTEGER", "minimum": 0, "maximum": 100, "nullable": true }
        },
        "required": ["phase", "evidence", "score"]
    });
    let follow_up = serde_json::json!({
        "type": "OBJECT", "propertyOrdering": ["index", "raised", "assessment"],
        "properties": {
            "index": { "type": "INTEGER", "minimum": 1, "maximum": MAX_FOLLOW_UPS },
            "raised": { "type": "BOOLEAN" },
            "assessment": { "type": "STRING", "nullable": true }
        },
        "required": ["index", "raised", "assessment"]
    });
    let mut schema = serde_json::json!({
        "type": "OBJECT",
        "propertyOrdering": ["codingScore", "communicationScore", "decision", "summary", "codingFeedback", "communicationFeedback", "improvementPlan", "frameworkAssessment", "followUps"],
        "properties": {
            "codingScore": { "type": "INTEGER", "minimum": 0, "maximum": 100 },
            "communicationScore": { "type": "INTEGER", "minimum": 0, "maximum": 100, "nullable": true },
            "decision": { "type": "STRING", "enum": ["HIRE", "NO_HIRE"] },
            "summary": text(), "codingFeedback": coding_feedback, "communicationFeedback": communication_feedback,
            "improvementPlan": { "type": "ARRAY", "minItems": 0, "maxItems": 8, "items": plan },
            "frameworkAssessment": {
                "type": "OBJECT", "propertyOrdering": ["rubricVersion", "phases"],
                "properties": {
                    // No `enum` here. Gemini's subset types `Schema.enum` as
                    // repeated string, so an integer entry fails the whole
                    // request with "Invalid value ... (TYPE_STRING)". The exact
                    // value is pinned on the response by `strict_integer`.
                    "rubricVersion": {
                        "type": "INTEGER",
                        "minimum": RUBRIC_VERSION,
                        "maximum": RUBRIC_VERSION
                    },
                    "phases": { "type": "ARRAY", "minItems": 10, "maxItems": 10, "items": assessment_row }
                },
                "required": ["rubricVersion", "phases"]
            },
            "followUps": { "type": "ARRAY", "minItems": 0, "maxItems": MAX_FOLLOW_UPS, "items": follow_up }
        },
        "required": ["codingScore", "communicationScore", "decision", "summary", "codingFeedback", "communicationFeedback", "improvementPlan", "frameworkAssessment", "followUps"]
    });
    if english_coach_enabled {
        attach_minor_slips_schema(&mut schema);
    }
    schema
}
