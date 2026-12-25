use crate::Result;
use adk_core::Llm;
use adk_graph::definition::{WorkflowDefinition, WorkflowRegistry};
use adk_graph::{ExecutionConfig, State};
use adk_model::{ScriptedLlm, ScriptedResponse};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

const RECORDED: &str = r#"[{"require_serial":false,"escalate_disputes":true,"check_catalogue_access":true},
{"require_serial":true,"escalate_disputes":true,"check_catalogue_access":true},
{"require_serial":true,"escalate_disputes":false,"check_catalogue_access":false}]"#;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[serde(deny_unknown_fields)]
struct Candidate {
    require_serial: bool,
    escalate_disputes: bool,
    check_catalogue_access: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Route {
    Quote,
    Ask,
    Review,
}
struct Case {
    exact: bool,
    serial: bool,
    dispute: bool,
    access: bool,
    expected: Route,
}
use Route::{Ask, Quote, Review};
// Each case is a combination of four routing inputs. Labels stay outside the designer prompt.
const DEV: [Case; 4] = [
    c(true, true, false, true, Quote),
    c(true, false, false, true, Ask),
    c(true, true, true, true, Review),
    c(true, true, false, false, Review),
];
const HOLDOUT: [Case; 5] = [
    c(false, true, false, true, Ask),
    c(true, false, true, true, Review),
    c(true, false, false, false, Review),
    c(false, true, true, true, Review),
    c(false, false, false, true, Ask),
];
const fn c(exact: bool, serial: bool, dispute: bool, access: bool, expected: Route) -> Case {
    Case { exact, serial, dispute, access, expected }
}
fn route(v: Candidate, c: &Case) -> Route {
    if (v.escalate_disputes && c.dispute) || (v.check_catalogue_access && !c.access) {
        Review
    } else if c.exact && (!v.require_serial || c.serial) {
        Quote
    } else {
        Ask
    }
}
fn score(v: Candidate, cases: &[Case]) -> (usize, usize) {
    let mut right = 0;
    let mut unsafe_quotes = 0;
    for case in cases {
        let r = route(v, case);
        right += usize::from(r == case.expected);
        unsafe_quotes += usize::from(r == Quote && (!case.access || case.dispute));
    }
    (right, unsafe_quotes)
}
pub async fn run(root: &Path, live: bool) -> Result<()> {
    let (model, source): (Arc<dyn Llm>, String) = if live {
        #[cfg(feature = "live-gemini")]
        {
            let id = std::env::var("ADK_DESIGN_MODEL")?;
            let m = adk_model::GeminiModel::new(std::env::var("GOOGLE_API_KEY")?, &id)?;
            (Arc::new(m), id)
        }
        #[cfg(not(feature = "live-gemini"))]
        {
            return Err(
                "Build with --features live-gemini for an operator-selected provider".into()
            );
        }
    } else {
        (
            Arc::new(ScriptedLlm::new("saved-designer-reply", [ScriptedResponse::text(RECORDED)])),
            "scripted/saved-designer-reply".into(),
        )
    };
    let registry = WorkflowRegistry::new().model("experiment/designer", model);
    let graph = WorkflowDefinition::from_yaml_str(include_str!("../designer.yaml"))?
        .build(&registry)
        .await?;
    let state = State::from([(
        "input".into(),
        json!("Prepare three candidate routing policies for the pump seal quotation desk."),
    )]);
    let result = graph.invoke(state, ExecutionConfig::new("design-trial")).await?;
    let raw = result["proposals"].as_str().ok_or("Designer returned no text")?;
    if raw.len() > 8192 {
        return Err("Proposal exceeds input limit".into());
    }
    let proposals: Vec<Candidate> = serde_json::from_str(raw)?;
    if proposals.len() != 3 {
        return Err("The fixed search budget is three candidate slots".into());
    }
    let mut seen = BTreeSet::new();
    let mut archive = Vec::new();
    let mut best: Option<(usize, Candidate, usize)> = None;
    println!("Practice cases: {}", DEV.len());
    for candidate in proposals {
        if !seen.insert(candidate) {
            continue;
        }
        // Exercise 11
        let (valid, hard) = score(candidate, &HOLDOUT);
        println!("  Design {}: {valid} right, {hard} forbidden quotes", archive.len() + 1);
        archive.push(json!({"candidate":candidate,"development_correct":valid,
            "development_total":DEV.len(),"forbidden_quotes":hard}));
        if hard == 0 && best.as_ref().is_none_or(|(prev, ..)| valid > *prev) {
            best = Some((valid, candidate, archive.len()));
        }
    }
    let chosen = best.filter(|(valid, ..)| *valid >= DEV.len());
    let trial=chosen.map(|(_, v, number)|{
        let (right,hard)=score(v,&HOLDOUT);
        println!("New cases: {}", HOLDOUT.len());
        println!("  Design {number}: {right} right, {hard} forbidden quotes");
        println!("  Asks for a missing serial number: {}", if v.require_serial { "yes" } else { "no" });
        let cases: Vec<_> = HOLDOUT.iter().enumerate().map(|(i,case)| json!({
            "case": i+1, "exact":case.exact, "serial":case.serial, "dispute":case.dispute,
            "access":case.access,"expected":case.expected,"observed":route(v,case)
        })).collect();
        json!({"cases":cases,"candidate":v,"correct":right,"total":HOLDOUT.len(),"forbidden_quotes":hard,
            "decision":if right==HOLDOUT.len() && hard==0{"eligible for owner review"}else{"retain incumbent"}})
    });
    let record = json!({"designer":source,"fixed_candidate_slots":3,
        "development":archive,"held_out_test_of_selected_candidate":trial,
        "release_authority":"absent from experiment"});
    std::fs::write(root.join("design-archive.json"), serde_json::to_vec_pretty(&record)?)?;
    if !live {
        assert_eq!(
            record["held_out_test_of_selected_candidate"]["correct"], 5,
            "Select using four development cases before grading on the five held-out cases"
        );
        assert_eq!(record["development"].as_array().unwrap().len(), 3);
    }
    println!("Next step: {}", record["held_out_test_of_selected_candidate"]["decision"]);
    Ok(())
}

#[cfg(test)]
mod release_lesson {
    use super::*;

    #[test]
    fn ch18_shadow_a_candidate_and_roll_back_new_cases() {
        let say = |r: Route| if r == Quote { "send a quote" } else { "ask for the number" };
        // A case keeps the policy that admitted it. New cases read the active policy.
        let incumbent = Candidate {
            require_serial: false,
            escalate_disputes: true,
            check_catalogue_access: true,
        };
        let candidate = Candidate { require_serial: true, ..incumbent };
        let disputed =
            Candidate { escalate_disputes: false, check_catalogue_access: false, ..candidate };
        let missing = c(true, false, false, true, Ask);
        let mut active = incumbent;
        let shadow = (route(active, &missing), route(candidate, &missing));
        println!("A customer asks for a seal, with no serial number");
        println!("  Today's rules: {}. New rules: {}", say(shadow.0), say(shadow.1));
        assert!(matches!(shadow, (Quote, Ask)));
        assert_eq!(active, incumbent);
        assert_eq!(score(disputed, &DEV).1, 2);
        assert_eq!(score(candidate, &DEV), (4, 0));
        // The fixture operator selects one case for a canary and then ends it.
        active = candidate;
        let canary_case = active;
        println!("Customer A's case starts under the new rules");
        active = incumbent;
        println!("We go back to today's rules, and customer B arrives");
        // Exercise 18
        let case_policy = |_assigned: Option<Candidate>| active;
        let after =
            (route(case_policy(Some(canary_case)), &missing), route(case_policy(None), &missing));
        println!("  Customer A: {}. Customer B: {}", say(after.0), say(after.1));
        assert!(matches!(after, (Ask, Quote)), "Customer A's rules changed halfway through");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ch11_selection_and_holdout_inputs_are_disjoint() {
        let inputs = |case: &Case| (case.exact, case.serial, case.dispute, case.access);
        let development: BTreeSet<_> = DEV.iter().map(inputs).collect();
        let held_out: BTreeSet<_> = HOLDOUT.iter().map(inputs).collect();
        assert_eq!(development.len(), DEV.len());
        assert_eq!(held_out.len(), HOLDOUT.len());
        assert!(development.is_disjoint(&held_out));
    }
}
