use std::error::Error;
use std::sync::Arc;

use adk_core::Agent;
use adk_graph::definition::{WorkflowDefinition, WorkflowRegistry};
use adk_graph::{ExecutionConfig, State};
use adk_model::{ScriptedLlm, ScriptedResponse};
use serde_json::json;

type CheckResult<T> = Result<T, Box<dyn Error>>;

struct Case {
    report: &'static str,
    reply: &'static str,
    telemetry: Option<&'static str>,
    expected: &'static str,
}

const CASES: &[Case] = &[
    Case {
        report: "Routine service, no alarm.",
        reply: "routine",
        telemetry: Some("clear"),
        expected: "standard_queue",
    },
    Case {
        report: "Visit seems routine, but a sensor alarm is active.",
        reply: "routine",
        telemetry: Some("alarm"),
        expected: "desk_review",
    },
    Case {
        report: "Electrical noise reported.",
        reply: "urgent",
        telemetry: Some("clear"),
        expected: "desk_review",
    },
    Case {
        report: "Routine visit; telemetry unavailable.",
        reply: "routine",
        telemetry: None,
        expected: "desk_review",
    },
    Case {
        report: "Operator cannot describe the noise.",
        reply: "unknown",
        telemetry: Some("clear"),
        expected: "desk_review",
    },
];

async fn grade(label: &str, definition: &WorkflowDefinition) -> CheckResult<usize> {
    let model =
        ScriptedLlm::new("triage", CASES.iter().map(|case| ScriptedResponse::text(case.reply)));
    let registry = WorkflowRegistry::new().model("fixture/triage", Arc::new(model));
    let child = definition.build_agent(&registry).await?;
    assert_eq!(child.name(), "field_service_intake");
    let graph = definition.build(&registry).await?;
    let mut passed = 0;
    for (index, case) in CASES.iter().enumerate() {
        let mut state = State::from([("input".to_owned(), json!(case.report))]);
        if let Some(telemetry) = case.telemetry {
            state.insert("telemetry".to_owned(), json!(telemetry));
        }
        let output = graph.invoke(state, ExecutionConfig::new(&format!("case-{index}"))).await?;
        assert_eq!(output["assessment"], case.reply);
        let actual = output["disposition"].as_str().ok_or("Missing disposition")?;
        passed += usize::from(actual == case.expected);
        println!("{label} case {}: expected {}, observed {actual}", index + 1, case.expected);
    }
    Ok(passed)
}

#[tokio::main]
async fn main() -> CheckResult<()> {
    let source = include_str!("../service-agent.yaml");
    let candidate = WorkflowDefinition::from_yaml_str(source)?;
    let passed = grade("candidate", &candidate).await?;
    assert_eq!(passed, CASES.len());

    let broken = source.replace("default: desk_review", "default: absent_queue");
    let structural =
        WorkflowDefinition::from_yaml_str(&broken).expect_err("unknown node must fail validation");
    println!("structural mutant rejected: {structural}");

    let drifted = source.replace("all:", "any:");
    let drifted = WorkflowDefinition::from_yaml_str(&drifted)?;
    let mutant_passed = grade("behavioral mutant", &drifted).await?;
    assert_eq!(mutant_passed, 1);
    println!(
        "Candidate {passed}/{}; behavioral mutant {mutant_passed}/{}.",
        CASES.len(),
        CASES.len()
    );
    Ok(())
}
