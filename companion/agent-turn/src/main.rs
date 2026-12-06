//! Follow one shop question through the ADK runner, tool dispatcher and session.
use adk_agent::LlmAgentBuilder;
use adk_core::{Content, DeclarativePolicy, Llm, Part, SessionId, UserId};
use adk_model::{
    ScriptedLlm, ScriptedResponse,
    openai::{OpenAIClient, OpenAIConfig},
};
use adk_runner::Runner;
use adk_session::{CreateRequest, GetRequest, InMemorySessionService, SessionService};
use adk_tool::FunctionTool;
use anyhow::{Context, Result, bail, ensure};
use futures::StreamExt;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    env,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

const QUESTION: &str = "My side gate is 51 cm wide. How wide is the Fieldway E2 with both child seats and the passenger rail fitted?";
const TOOL: &str = "equipped_width";

#[derive(Serialize, Deserialize, JsonSchema)]
struct Lookup {
    /// Catalog model, for example Fieldway E2.
    model: String,
}

#[derive(Deserialize)]
struct BuildSheet {
    model: String,
    revision: String,
    components: Vec<Component>,
}

#[derive(Deserialize)]
struct Component {
    name: String,
    width_mm: i64,
}

fn fitted_width(args: Value) -> Result<Value> {
    let lookup: Lookup = serde_json::from_value(args)?;
    let sheet: BuildSheet = serde_json::from_str(include_str!("../fixtures/longtail.json"))?;
    ensure!(lookup.model == sheet.model, "No build sheet for {}", lookup.model);
    let widest =
        sheet.components.iter().max_by_key(|part| part.width_mm).context("Empty build sheet")?;
    Ok(
        json!({"model": sheet.model, "revision": sheet.revision, "part": widest.name, "width_mm": widest.width_mm}),
    )
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let mode = env::args().nth(1).unwrap_or_else(|| "trace".to_string());
    let (model, script): (Arc<dyn Llm>, Option<Arc<ScriptedLlm>>) = match mode.as_str() {
        "trace" | "deny" | "followup" => {
            let last = if mode == "deny" {
                "I could not read the build sheet."
            } else {
                "Could you measure the other entrance at its narrowest point?"
            };
            let fixture = Arc::new(ScriptedLlm::new(
                "fixture",
                [
                    ScriptedResponse::function_call(TOOL, json!({"model":"Fieldway E2"})),
                    ScriptedResponse::text(last),
                ],
            ));
            (fixture.clone(), Some(fixture))
        }
        "live" => {
            let key = env::var("OPENAI_API_KEY").context("Live mode needs OPENAI_API_KEY")?;
            let model = env::var("SHOP_MODEL")
                .context("Set SHOP_MODEL to a tool-capable model available to your account")?;
            (Arc::new(OpenAIClient::new(OpenAIConfig::new(&key, &model))?), None)
        }
        _ => bail!("Choose trace, followup, deny or live"),
    };
    let executions = Arc::new(AtomicUsize::new(0));
    let counted = executions.clone();
    let lookup = FunctionTool::new(
        TOOL,
        "Return the widest part of the equipped school-run bike in millimetres",
        move |_, args| {
            counted.fetch_add(1, Ordering::Relaxed);
            async move { fitted_width(args).map_err(|e| adk_core::AdkError::tool(e.to_string())) }
        },
    )
    .with_parameters_schema::<Lookup>()
    .with_read_only(true);
    let adviser = LlmAgentBuilder::new("mechanic")
        .model(model).tool(Arc::new(lookup))
        .instruction("Use equipped_width to answer a width question. Compare the tape reading with the tool result. If the lookup fails, tell the parent.").build()?;
    let sessions = Arc::new(InMemorySessionService::new());
    sessions
        .create(CreateRequest {
            app_name: "spokes".into(),
            user_id: "parent".into(),
            session_id: Some("gate".into()),
            state: Default::default(),
        })
        .await?;
    let mut builder = Runner::builder()
        .app_name("spokes")
        .agent(Arc::new(adviser))
        .session_service(sessions.clone());
    if mode == "deny" {
        builder = builder.tool_policy(Arc::new(DeclarativePolicy::builder().build()));
    }
    let runner = builder.build()?;
    println!("Parent: {QUESTION}");
    let mut stream = runner
        .run(
            UserId::new("parent")?,
            SessionId::new("gate")?,
            Content::new("user").with_text(QUESTION),
        )
        .await?;
    let mut tool_reply = None;
    while let Some(event) = stream.next().await {
        let event = event?;
        if let Some(content) = event.content() {
            for part in &content.parts {
                match part {
                    Part::FunctionCall { name, args, .. } => {
                        println!("Tool requested: {name} {args}")
                    }
                    Part::FunctionResponse { function_response, .. } => {
                        println!("Tool result: {}", function_response.response);
                        tool_reply = Some(function_response.response.clone());
                    }
                    Part::Text { text } => println!("{}: {text}", event.author),
                    _ => {}
                }
            }
        }
    }
    let ran = executions.load(Ordering::Relaxed);
    println!("Rust tool executions: {ran}");
    if let Some(script) = script {
        let requests = script.requests();
        ensure!(
            requests.len() == 2 && requests[0].tools.get(TOOL).is_some(),
            "Expected two model requests and a declared tool"
        );
        let reply = tool_reply.context("The run did not return a tool response")?;
        let received =
            requests[1].contents.iter().flat_map(|message| &message.parts).find_map(|part| {
                if let Part::FunctionResponse { function_response, .. } = part {
                    Some(&function_response.response)
                } else {
                    None
                }
            });
        ensure!(received == Some(&reply), "The second model request lost the tool response");
        if mode != "deny" {
            ensure!(reply["width_mm"].is_i64(), "Expected a measurement from the build sheet");
        } else {
            ensure!(reply["error"].is_string(), "Expected the policy decision");
        }
        ensure!(ran == usize::from(mode != "deny"), "Unexpected tool execution count");
        println!("Model calls: 2 (the second received the tool result)");
        if mode == "followup" {
            let question = "Why did you choose the passenger rail?";
            script.push(ScriptedResponse::text("It is the widest fitted part on the build sheet."));
            println!("Parent: {question}");
            let mut next = runner
                .run(
                    UserId::new("parent")?,
                    SessionId::new("gate")?,
                    Content::new("user").with_text(question),
                )
                .await?;
            while let Some(event) = next.next().await {
                let event = event?;
                if let Some(reply) = event.content() {
                    for part in &reply.parts {
                        if let Part::Text { text } = part {
                            println!("{}: {text}", event.author);
                        }
                    }
                }
            }
            let last = script.last_request().context("Missing follow-up model request")?;
            let questions: Vec<_> = last
                .contents
                .iter()
                .filter(|c| c.role == "user")
                .flat_map(|c| &c.parts)
                .filter_map(Part::text)
                .collect();
            ensure!(
                questions.contains(&QUESTION) && questions.contains(&question),
                "Missing question in the second user turn"
            );
            println!("Questions visible to the model on turn two: {}", questions.len());
        }
    }
    let saved = sessions
        .get(GetRequest {
            app_name: "spokes".into(),
            user_id: "parent".into(),
            session_id: "gate".into(),
            num_recent_events: None,
            after: None,
        })
        .await?;
    let authors: Vec<_> = saved
        .events()
        .all()
        .into_iter()
        .filter(|event| event.content().is_some())
        .map(|event| event.author)
        .collect();
    println!("Session event authors: {}", authors.join(" → "));
    Ok(())
}
