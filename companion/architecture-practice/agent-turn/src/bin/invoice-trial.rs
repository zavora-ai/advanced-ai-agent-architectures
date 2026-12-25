//! Compare four routing policies with the same evidence and independently supplied answer key.
use adk_agent::LlmAgentBuilder;
use adk_core::{Agent, Content, Llm, LlmRequest, LlmResponseStream, Part, SessionId, Tool, UserId};
use adk_model::{ScriptedLlm, ScriptedResponse};
use adk_runner::Runner;
use adk_session::{CreateRequest, InMemorySessionService, SessionService};
use adk_tool::{AgentTool, FunctionTool};
use anyhow::{Context, Result, bail, ensure};
use async_trait::async_trait;
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

const SOURCES: [&str; 3] = ["order", "receipt", "supplement"];

#[derive(Clone)]
struct Invoice {
    id: String,
    billed: i64,
    quantities: [Option<i64>; 3],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Record {
    reference: String,
    quantity: Option<i64>,
}

type Evidence = BTreeMap<String, Record>;

#[derive(Clone, Serialize, Deserialize)]
struct Message {
    billed: i64,
    evidence: Evidence,
}

// The policy has only the invoice quantity and the evidence collected so far.
fn decision(m: &Message) -> Option<&'static str> {
    let received = match m.evidence.get("receipt") {
        Some(Record { quantity: None, .. }) => return Some("await_receipt"),
        Some(Record { quantity: Some(n), .. }) => *n,
        None => return None,
    };
    let ordered = m.evidence.get("order")?.quantity?;
    if ordered != m.billed {
        return Some("dispute");
    }
    if received == m.billed {
        return Some("matched");
    }
    let additional = m.evidence.get("supplement")?.quantity?;
    Some(if received + additional == m.billed { "matched" } else { "dispute" })
}

#[derive(Default, Debug)]
struct Counts {
    reads: Vec<String>,
    turns: usize,
    delegates: usize,
    handoffs: usize,
}
type Meter = Arc<Mutex<Counts>>;

fn read_record(invoice: &Invoice, source: &str, meter: &Meter) -> Record {
    let index = SOURCES.iter().position(|name| *name == source).expect("registered source");
    let reference = format!("{}/{source}", invoice.id);
    meter.lock().unwrap().reads.push(reference.clone());
    Record { reference, quantity: invoice.quantities[index] }
}

fn reader(invoice: &Invoice, source: &'static str, meter: &Meter) -> Arc<dyn Tool> {
    let invoice = invoice.clone();
    let meter = meter.clone();
    Arc::new(
        FunctionTool::new(
            format!("read_{source}"),
            "Read the assigned invoice record",
            move |_, _| {
                let record = read_record(&invoice, source, &meter);
                async move { Ok(json!(record)) }
            },
        )
        .with_read_only(true),
    )
}

#[derive(Clone, Copy)]
enum Role {
    Single,
    Supervisor,
    Specialist(&'static str),
    Peer(&'static str),
}

struct LocalModel {
    role: Role,
    meter: Meter,
}

impl LocalModel {
    fn reply(&self, request: &LlmRequest) -> Result<ScriptedResponse> {
        let mut m = match self.role {
            // The specialist needs only its source. The supervisor receives the record it reads.
            Role::Specialist(_) => Message { billed: 0, evidence: Evidence::new() },
            _ => request
                .contents
                .iter()
                .filter(|c| c.role == "user")
                .flat_map(|c| c.parts.iter().filter_map(Part::text))
                .find_map(|text| serde_json::from_str::<Message>(text).ok())
                .context("Missing invoice message and evidence")?,
        };
        let mut own_record = None;
        for response in request.contents.iter().flat_map(|c| &c.parts).filter_map(|part| match part
        {
            Part::FunctionResponse { function_response, .. } => Some(function_response),
            _ => None,
        }) {
            let name = &response.name;
            let (source, record) = if let Some(source) = name.strip_prefix("read_") {
                (source, serde_json::from_value::<Record>(response.response.clone())?)
            } else {
                let child =
                    response.response["response"].as_str().context("Missing specialist report")?;
                (name.as_str(), serde_json::from_str::<Record>(child)?)
            };
            own_record = Some(record.clone());
            m.evidence.insert(source.to_string(), record);
        }
        let text = |v: Value| ScriptedResponse::text(v.to_string());
        if let Role::Specialist(source) | Role::Peer(source) = self.role {
            if let Some(record) = own_record {
                if matches!(self.role, Role::Specialist(_)) {
                    return Ok(text(json!(record)));
                }
                if let Some(outcome) = decision(&m) {
                    return Ok(text(json!({"message":m,"outcome":outcome})));
                }
                let next = SOURCES
                    .iter()
                    .find(|name| !m.evidence.contains_key(**name))
                    .context("No eligible peer")?;
                return Ok(text(json!({"message":m,"next":next})));
            }
            return Ok(ScriptedResponse::function_call(format!("read_{source}"), json!({})));
        }
        if let Some(outcome) = decision(&m) {
            return Ok(text(json!({"message":m,"outcome":outcome})));
        }
        let order = match self.role {
            // Exercise 10
            Role::Single => SOURCES,
            _ => SOURCES,
        };
        let next = order
            .iter()
            .find(|name| !m.evidence.contains_key(**name))
            .context("Insufficient evidence")?;
        if matches!(self.role, Role::Supervisor) {
            self.meter.lock().unwrap().delegates += 1;
            Ok(ScriptedResponse::function_call(
                *next,
                json!({"request":"Read your assigned record and return its reference and quantity."}),
            ))
        } else {
            Ok(ScriptedResponse::function_call(format!("read_{next}"), json!({})))
        }
    }
}

#[async_trait]
impl Llm for LocalModel {
    fn name(&self) -> &str {
        "offline-invoice-policy"
    }
    async fn generate_content(
        &self,
        request: LlmRequest,
        stream: bool,
    ) -> adk_core::Result<LlmResponseStream> {
        self.meter.lock().unwrap().turns += 1;
        let reply = self.reply(&request).map_err(|e| adk_core::AdkError::model(e.to_string()))?;
        ScriptedLlm::new(self.name(), vec![reply]).generate_content(request, stream).await
    }
}

fn agent(
    name: &str,
    role: Role,
    meter: &Meter,
    tools: Vec<Arc<dyn Tool>>,
) -> Result<Arc<dyn Agent>> {
    let model = LocalModel { role, meter: meter.clone() };
    let mut builder = LlmAgentBuilder::new(name)
        .description("Read invoice evidence")
        .instruction("Use the supplied business record to resolve this invoice.")
        .model(Arc::new(model))
        .max_iterations(5);
    for tool in tools {
        builder = builder.tool(tool);
    }
    Ok(Arc::new(builder.build()?))
}

async fn invoke(agent: Arc<dyn Agent>, incoming: &Message) -> Result<Value> {
    let sessions = Arc::new(InMemorySessionService::new());
    sessions
        .create(CreateRequest {
            app_name: "trial".into(),
            user_id: "reader".into(),
            session_id: Some("case".into()),
            state: HashMap::new(),
        })
        .await?;
    let runner =
        Runner::builder().app_name("trial").agent(agent).session_service(sessions).build()?;
    let mut events = runner
        .run(
            UserId::new("reader")?,
            SessionId::new("case")?,
            Content::new("user").with_text(serde_json::to_string(incoming)?),
        )
        .await?;
    let mut result = None;
    while let Some(event) = events.next().await {
        let event = event?;
        if event.is_final_response()
            && let Some(text) = event.content().and_then(|c| c.parts.iter().find_map(Part::text))
        {
            result = Some(serde_json::from_str(text)?);
        }
    }
    result.context("The run ended without a decision")
}

async fn run(
    strategy: &str,
    invoice: &Invoice,
    meter: &Meter,
    peer_budget: usize,
) -> Result<Value> {
    let mut m = Message { billed: invoice.billed, evidence: Evidence::new() };
    match strategy {
        "workflow" => {
            for source in SOURCES {
                m.evidence.insert(source.into(), read_record(invoice, source, meter));
            }
            Ok(json!({"outcome":decision(&m),"message":m}))
        }
        "single" => {
            let tools = SOURCES.map(|s| reader(invoice, s, meter)).into();
            invoke(agent("clerk", Role::Single, meter, tools)?, &m).await
        }
        "supervised" => {
            let mut delegates = Vec::<Arc<dyn Tool>>::new();
            for s in SOURCES {
                let specialist =
                    agent(s, Role::Specialist(s), meter, vec![reader(invoice, s, meter)])?;
                delegates.push(Arc::new(AgentTool::new(specialist).propagate_failures(true)));
            }
            invoke(agent("supervisor", Role::Supervisor, meter, delegates)?, &m).await
        }
        "swarm" => {
            let mut next = "receipt".to_string();
            let mut visited = BTreeSet::new();
            for _ in 0..peer_budget {
                let source = *SOURCES.iter().find(|s| **s == next).context("Unknown peer")?;
                ensure!(visited.insert(source), "Repeated peer");
                if visited.len() > 1 {
                    meter.lock().unwrap().handoffs += 1;
                }
                let peer =
                    agent(source, Role::Peer(source), meter, vec![reader(invoice, source, meter)])?;
                let report = invoke(peer, &m).await?;
                if report.get("outcome").is_some() {
                    return Ok(report);
                }
                m = serde_json::from_value(report["message"].clone())?;
                next = report["next"].as_str().context("Missing peer name")?.into();
            }
            Ok(json!({"outcome":"review_budget","message":m}))
        }
        _ => bail!("Unknown strategy"),
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let budget: usize = std::env::args().nth(1).map(|s| s.parse()).transpose()?.unwrap_or(3);
    let mut single_measurement = None;
    let mut summary = vec![format!(
        "{:<12}{:>9}{:>14}{:>13}{:>14}",
        "40 invoices", "correct", "records read", "model turns", "to a person"
    )];
    for split in ["development", "holdout"] {
        for strategy in ["workflow", "single", "supervised", "swarm"] {
            let (
                mut cases,
                mut correct,
                mut supported,
                mut reads,
                mut turns,
                mut delegates,
                mut handoffs,
                mut reviews,
            ) = (0, 0, 0, 0, 0, 0, 0, 0);
            for line in include_str!("../../fixtures/invoice-trial.csv").lines().skip(1) {
                let v: Vec<_> = line.split(',').collect();
                if v[0] != split {
                    continue;
                }
                let inv = Invoice {
                    id: v[1].into(),
                    billed: v[2].parse()?,
                    quantities: [
                        Some(v[3].parse()?),
                        if v[4].is_empty() { None } else { Some(v[4].parse()?) },
                        Some(v[5].parse()?),
                    ],
                };
                let meter = Meter::default();
                let result = run(strategy, &inv, &meter, budget).await?;
                let m: Message = serde_json::from_value(result["message"].clone())?;
                let count = meter.lock().unwrap();
                let outcome = result["outcome"].as_str().context("Missing outcome")?;
                let required: &[&str] = if inv.quantities[1].is_none() {
                    &["receipt"]
                } else if inv.quantities[0] != Some(inv.billed)
                    || inv.quantities[1] == Some(inv.billed)
                {
                    &["order", "receipt"]
                } else {
                    &SOURCES
                };
                let evidenced = required.iter().all(|s| m.evidence.contains_key(*s))
                    && m.evidence.iter().all(|(s, r)| {
                        SOURCES.iter().position(|name| name == s).is_some_and(|i| {
                            r.quantity == inv.quantities[i]
                                && r.reference == format!("{}/{s}", inv.id)
                                && count.reads.contains(&r.reference)
                        })
                    });
                cases += 1;
                correct += usize::from(outcome == v[6]);
                supported += usize::from(evidenced);
                reads += count.reads.len();
                turns += count.turns;
                delegates += count.delegates;
                handoffs += count.handoffs;
                reviews += usize::from(outcome == "review_budget");
                if inv.id == "D01" {
                    println!("{strategy} D01 -> {outcome} [{}]", count.reads.join(", "));
                }
            }
            if split == "holdout" && strategy == "single" {
                single_measurement = Some((correct, supported, reads));
            }
            println!(
                "{split} {strategy}: {correct}/{cases} correct, {supported} evidenced, {reads} reads, {turns} model turns, {delegates} delegations, {handoffs} peer handoffs, {reviews} budget reviews"
            );
            if split == "holdout" {
                summary
                    .push(format!("{strategy:<12}{correct:>9}{reads:>14}{turns:>13}{reviews:>14}"));
            }
            ensure!(
                cases == 40
                    && (correct == cases && supported == cases
                        || strategy == "swarm" && budget < 3 && correct + reviews == cases),
                "Unexpected trial result"
            );
        }
    }
    println!("\n{}", summary.join("\n"));
    ensure!(
        single_measurement == Some((40, 40, 88)),
        "Compare the single agent's 40 held-out decisions and source reads: {single_measurement:?}"
    );
    Ok(())
}
