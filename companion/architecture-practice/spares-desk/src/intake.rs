use std::sync::Arc;

use adk_graph::definition::{WorkflowDefinition, WorkflowRegistry};
use adk_graph::{ExecutionConfig, State};
use adk_model::{ScriptedLlm, ScriptedResponse};
use serde_json::json;

use crate::Result;

pub async fn demonstrate() -> Result<()> {
    for (key, request, label, access, expected) in [
        ("0", "Six SEAL-6 units", "exact", true, "draft_quote"),
        ("1", "The old blue pump", "ambiguous", true, "ask_buyer"),
        ("2", "A restricted catalogue", "exact", false, "ask_buyer"),
    ] {
        let answer = route(key, request, label, access).await?;
        assert_eq!(answer, expected);
        println!("routing example {key}: {answer}");
    }
    Ok(())
}

pub async fn route(key: &str, request: &str, label: &str, access: bool) -> Result<String> {
    route_with(include_str!("../intake.yaml"), key, request, label, access).await
}

pub(super) async fn route_with(
    definition: &str,
    key: &str,
    request: &str,
    label: &str,
    access: bool,
) -> Result<String> {
    let model = ScriptedLlm::new("intake", [ScriptedResponse::text(label.to_string())]);
    let registry = WorkflowRegistry::new().model("fixture/intake", Arc::new(model));
    let spec = WorkflowDefinition::from_yaml_str(definition)?;
    let graph = spec.build(&registry).await?;
    let state = State::from([
        ("input".into(), json!(request)),
        ("authorized_catalogue".into(), json!(access)),
    ]);
    let result = graph.invoke(state, ExecutionConfig::new(key)).await?;
    Ok(result["disposition"].as_str().ok_or("Missing disposition")?.to_owned())
}
