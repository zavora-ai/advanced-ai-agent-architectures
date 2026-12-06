use crate::desk::{Desk, Policy, Result};
use adk_graph::{
    ExecutionConfig, State,
    definition::{WorkflowDefinition, WorkflowRegistry},
};
use adk_model::{ScriptedLlm, ScriptedResponse};
use rusqlite::params;
use serde_json::{Value, json};
use std::{path::Path, sync::Arc};

/// The fixture model emits the same document on every machine. Persist only a supported drawing.
pub async fn open(root: &Path, policy: &Policy) -> Result<()> {
    let mut desk = Desk::open(root)?;
    let id = "order-103";
    if desk.admit(id, "over_limit", 16, policy)? == "admitted" {
        desk.prepare(id, "primary", 18000, policy)?;
    }
    let published: bool = desk.db.query_row(
        "SELECT drawing IS NOT NULL FROM work WHERE id=?",
        [id],
        |r| r.get(0),
    )?;
    if published {
        return Ok(());
    }
    let reply = include_str!("../fixtures/dock-form.json");
    let model = ScriptedLlm::new("recorded-procurement-form", [ScriptedResponse::text(reply)]);
    let registry = WorkflowRegistry::new().model("fixture/drawing", Arc::new(model));
    let graph = WorkflowDefinition::from_yaml_str(include_str!("../draw.yaml"))?
        .build(&registry)
        .await?;
    let state = State::from([(
        "input".into(),
        json!("Order order-103 is missing its receiving dock."),
    )]);
    let output = graph
        .invoke(state, ExecutionConfig::new("draw-order-103"))
        .await?;
    let document: Value = serde_json::from_str(
        output["drawing"]
            .as_str()
            .ok_or("Drawing must be JSON text")?,
    )?;
    // The small local renderer implements exactly this reviewed layout.
    // A real model can submit arbitrary candidates. This chapter accepts only its pinned fixture.
    if document != serde_json::from_str::<Value>(reply)? {
        return Err("Unsupported purchasing drawing".into());
    }
    #[cfg(feature = "sdk-ui")]
    {
        let draft: adk_surface::genui::SurfaceDraft = serde_json::from_value(document.clone())?;
        adk_surface::genui::Validator::forms()
            .validate(&draft)
            .map_err(|e| format!("ADK refused purchasing drawing: {e:?}"))?;
    }
    desk.db.execute(
        "UPDATE work SET drawing=? WHERE id=? AND drawing IS NULL",
        params![document.to_string(), id],
    )?;
    Ok(())
}
