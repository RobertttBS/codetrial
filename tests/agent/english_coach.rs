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
        ] {
            assert!(policy.contains(action), "{action}");
        }
    }
}
