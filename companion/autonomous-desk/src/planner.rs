use crate::desk::{Desk, Policy, Result};
use adk_graph::{
    ExecutionConfig, State,
    definition::{WorkflowDefinition, WorkflowRegistry},
};
use adk_model::{ScriptedLlm, ScriptedResponse};
use rusqlite::params;
use serde_json::json;
use std::sync::Arc;

/// Reserve the model call in persistent state before execution. A crash uses up this attempt.
pub async fn propose(desk: &Desk, id: &str, reply: &str, policy: &Policy) -> Result<()> {
    let reserved = desk.db.execute(
        "UPDATE work SET calls=calls+1 WHERE id=? AND state='new' AND calls<?",
        params![id, policy.planner_calls],
    )?;
    if reserved == 0 {
        desk.hold(id)?;
        return Ok(());
    }
    let model = ScriptedLlm::new(
        "recorded-supplier-choice",
        [ScriptedResponse::text(reply.to_owned())],
    );
    let registry = WorkflowRegistry::new().model("fixture/planner", Arc::new(model));
    let spec = WorkflowDefinition::from_yaml_str(include_str!("../planner.yaml"))?;
    let graph = spec.build(&registry).await?;
    let input = State::from([(
        "input".into(),
        json!(
            "SEAL-6 shortage. The primary supplier has no stock. Backup quotes 11000 cents for the order."
        ),
    )]);
    let answer = graph.invoke(input, ExecutionConfig::new(id)).await?;
    match answer["candidate"].as_str() {
        Some("backup") => desk.prepare(id, "backup", 11000, policy)?,
        _ => desk.hold(id)?,
    }
    Ok(())
}
