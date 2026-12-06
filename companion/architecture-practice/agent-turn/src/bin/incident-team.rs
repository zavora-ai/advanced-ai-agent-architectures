//! Three ADK agents consult independent read-only sources before a deterministic allocation.
use adk_agent::{LlmAgentBuilder, ParallelAgent};
use adk_core::{Agent, Content, Part, SessionId, UserId};
use adk_model::{ScriptedLlm, ScriptedResponse};
use adk_runner::Runner;
use adk_session::{CreateRequest, InMemorySessionService, SessionService};
use adk_tool::FunctionTool;
use anyhow::{Context, Result, ensure};
use futures::StreamExt;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::HashMap, env, sync::Arc};

#[derive(Deserialize)]
struct Incident {
    orders: Vec<(String, i64)>,
    replacement_stock: usize,
    revised_dispatch_day: i64,
}

fn specialist(
    role: &'static str,
    tool_name: &'static str,
    evidence: Value,
) -> Result<Arc<dyn Agent>> {
    let tool = FunctionTool::new(tool_name, "Read this specialist's fixture", move |_, _| {
        let evidence = evidence.clone();
        async move { Ok(evidence) }
    })
    .with_read_only(true);
    let model = ScriptedLlm::new(
        role,
        vec![
            ScriptedResponse::function_call(tool_name, json!({})),
            ScriptedResponse::text("Evidence returned."),
        ],
    );
    Ok(Arc::new(
        LlmAgentBuilder::new(role)
            .description("Read-only shop incident specialist")
            .instruction("Read the assigned shop record.")
            .model(Arc::new(model))
            .tool(Arc::new(tool))
            .build()?,
    ))
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let incident: Incident = serde_json::from_str(include_str!("../../fixtures/incident.json"))?;
    let sold = env::args().nth(1).map(|arg| arg.parse::<usize>()).transpose()?.unwrap_or(0);
    let available =
        incident.replacement_stock.checked_sub(sold).context("Sold count exceeds opening stock")?;
    let team = ParallelAgent::new(
        "operations",
        vec![
            specialist("commitments", "read_orders", json!({"orders":incident.orders}))?,
            specialist("inventory", "read_stock", json!({"stock":available}))?,
            specialist("planning", "read_schedule", json!({"day":incident.revised_dispatch_day}))?,
        ],
    );
    let sessions = Arc::new(InMemorySessionService::new());
    sessions
        .create(CreateRequest {
            app_name: "operations".into(),
            user_id: "founder".into(),
            session_id: Some("incident".into()),
            state: HashMap::new(),
        })
        .await?;
    let runner = Runner::builder()
        .app_name("operations")
        .agent(Arc::new(team))
        .session_service(sessions)
        .build()?;
    let mut events = runner
        .run(
            UserId::new("founder")?,
            SessionId::new("incident")?,
            Content::new("user").with_text("Assess the late hub"),
        )
        .await?;
    let mut facts = HashMap::new();
    while let Some(event) = events.next().await {
        let event = event?;
        if let Some(content) = event.content() {
            for part in &content.parts {
                if let Part::FunctionResponse { function_response, .. } = part {
                    println!(
                        "{} -> {} {}",
                        event.author, function_response.name, function_response.response
                    );
                    facts
                        .insert(function_response.name.clone(), function_response.response.clone());
                }
            }
        }
    }
    ensure!(facts.len() == 3, "Incomplete evidence; escalate to the founder");
    let rows: Vec<(String, i64)> = serde_json::from_value(facts["read_orders"]["orders"].clone())?;
    let day = facts["read_schedule"]["day"].as_i64().context("Missing revised day")?;
    let stock = facts["read_stock"]["stock"].as_u64().context("Missing stock")? as usize;
    let mut risks: Vec<_> = rows.into_iter().filter(|(_, due)| *due < day).collect();
    risks.sort_by_key(|(id, due)| (*due, id.clone()));
    let ids: Vec<_> = risks.into_iter().map(|(id, _)| id).collect();
    let (offers, calls) = ids.split_at(stock.min(ids.len()));
    println!("{}", json!({"offer_subject_to_consent":offers,"contact_about_new_date":calls}));
    Ok(())
}
