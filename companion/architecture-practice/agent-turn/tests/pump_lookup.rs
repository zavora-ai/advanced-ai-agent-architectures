use adk_agent::LlmAgentBuilder;
use adk_core::{Content, Part, SessionId, Tool, UserId};
use adk_model::{ScriptedLlm, ScriptedResponse};
use adk_runner::Runner;
use adk_session::{CreateRequest, InMemorySessionService, SessionService};
use adk_tool::FunctionTool;
use futures::StreamExt;
use serde_json::json;
use std::sync::Arc;

#[tokio::test]
async fn identify_the_pump_before_reading_stock() -> anyhow::Result<()> {
    for (prefix, expected_tools) in [("", vec!["catalogue"]), ("A", vec!["catalogue", "stock"])] {
        let mut replies =
            vec![ScriptedResponse::function_call("catalogue", json!({"prefix":prefix}))];
        if prefix == "A" {
            replies.push(ScriptedResponse::function_call("stock", json!({"part":"PS-40-A"})));
        }
        replies.push(ScriptedResponse::text(if prefix.is_empty() {
            "Which serial prefix is on the pump?"
        } else {
            "Six available at lookup."
        }));
        let search = FunctionTool::new(
            "catalogue",
            "Find blue-pump seals by serial prefix",
            |_, args| async move {
                Ok(if args["prefix"] == "A" {
                    json!(["PS-40-A"])
                } else {
                    json!(["PS-40-A", "PS-40-B"])
                })
            },
        )
        .with_read_only(true);
        let stock = FunctionTool::new(
            "stock",
            "Read the count for the identified part",
            |_, args| async move {
                if args["part"] != "PS-40-A" {
                    return Err(adk_core::AdkError::tool("Unknown part"));
                }
                Ok(json!({"part":"PS-40-A","available":6}))
            },
        )
        .with_read_only(true);
        assert!(stock.is_read_only());
        let agent = LlmAgentBuilder::new("parts")
            .model(Arc::new(ScriptedLlm::new("pump", replies)))
            .instruction("Identify the part before checking stock. Ask if two match.")
            .tool(Arc::new(search))
            // Exercise 03
            // Register the stock lookup here.
            .max_iterations(4)
            .build()?;
        let sessions = Arc::new(InMemorySessionService::new());
        sessions
            .create(CreateRequest {
                app_name: "spares".into(),
                user_id: "buyer".into(),
                session_id: Some("pump".into()),
                state: Default::default(),
            })
            .await?;
        let runner = Runner::builder()
            .app_name("spares")
            .agent(Arc::new(agent))
            .session_service(sessions)
            .build()?;
        let question = if prefix.is_empty() {
            "Seal for a blue pump?"
        } else {
            "Seal for a blue pump, serial prefix A?"
        };
        let mut stream = runner
            .run(
                UserId::new("buyer")?,
                SessionId::new("pump")?,
                Content::new("user").with_text(question),
            )
            .await?;
        let mut results = Vec::new();
        while let Some(event) = stream.next().await {
            if let Some(content) = event?.content() {
                for p in &content.parts {
                    if let Part::FunctionResponse { function_response, .. } = p {
                        results.push((
                            function_response.name.to_string(),
                            function_response.response.clone(),
                        ));
                    }
                }
            }
        }
        assert_eq!(results.iter().map(|v| v.0.as_str()).collect::<Vec<_>>(), expected_tools);
        if prefix.is_empty() {
            assert_eq!(results[0].1, json!(["PS-40-A", "PS-40-B"]));
        } else {
            assert_eq!(results[1].1, json!({"part":"PS-40-A","available":6}));
        }
    }
    Ok(())
}
