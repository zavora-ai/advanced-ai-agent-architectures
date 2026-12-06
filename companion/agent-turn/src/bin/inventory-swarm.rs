//! Chapter 21. ADK schedules speakers. Their evidence creates the work queue.
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::sync::Arc;

use adk_agent::{BlackboardPolicy, BlackboardSchedule, BlackboardSpec, TeamTerminationPolicy};
use adk_core::{
    AdkError, Agent, Content, Event, EventStream, InvocationContext, SessionId, UserId,
};
use adk_runner::Runner;
use adk_session::{CreateRequest, InMemorySessionService, SessionService};
use anyhow::{Context, Result, ensure};
use async_trait::async_trait;
use futures::{StreamExt, stream};
use serde::{Deserialize, Serialize};
use serde_json::json;

const BOARD: &str = "inventory_board";
const DECISION: &str = "dispatch_decision";

#[derive(Deserialize)]
struct Fixture {
    open_orders: Vec<String>,
    evidence: Evidence,
    dispatch_register: Register,
}

#[derive(Deserialize)]
struct Evidence {
    orders: BTreeMap<String, Order>,
    carrier_board: BTreeMap<String, u32>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Order {
    due_day: u32,
    slot: String,
}

// Only the dispatch owner receives the independent register.
#[derive(Deserialize)]
struct Register {
    available_crates: u32,
    bookable_slots: BTreeMap<String, u32>,
}

#[derive(Debug, Clone, Ord, PartialOrd, Eq, PartialEq, Serialize, Deserialize)]
enum Key {
    Order(String),
    Slot(String),
}

#[derive(Default, Serialize, Deserialize)]
struct Board {
    queue: VecDeque<Key>,
    seen: BTreeSet<Key>,
    requested_by: BTreeMap<String, String>,
    orders: BTreeMap<String, Order>,
    slots: BTreeMap<String, u32>,
    reads: usize,
    duplicates: usize,
}

impl Board {
    fn request(&mut self, key: Key) -> bool {
        if self.seen.insert(key.clone()) {
            self.queue.push_back(key);
            true
        } else {
            self.duplicates += 1;
            false
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
struct Decision {
    status: String,
    confirmed: Vec<String>,
    held: Vec<String>,
    reason: String,
    owner_reads: usize,
}

enum Role {
    Peer {
        evidence: Arc<Evidence>,
        share_referrals: bool,
    },
    Owner {
        register: Register,
        opening: Vec<String>,
    },
}

struct Member {
    name: &'static str,
    role: Role,
    read_cap: usize,
}

fn investigate(
    board: &mut Board,
    evidence: &Evidence,
    cap: usize,
    peer: &str,
    share_referrals: bool,
) -> adk_core::Result<String> {
    if board.reads >= cap {
        return Ok("read cap reached".into());
    }
    if share_referrals
        && let Some(Key::Slot(slot)) = board.queue.front()
        && board
            .requested_by
            .get(slot)
            .is_some_and(|author| author == peer)
    {
        return Ok(format!("leaving slot {slot} for the other peer"));
    }
    let Some(key) = board.queue.pop_front() else {
        return Ok("queue empty".into());
    };
    board.reads += 1;
    match key {
        Key::Order(id) => {
            let order = evidence
                .orders
                .get(&id)
                .ok_or_else(|| AdkError::agent(format!("missing order {id}")))?;
            board.orders.insert(id.clone(), order.clone());
            let slot = &order.slot;
            let new = board.request(Key::Slot(slot.clone()));
            let action = if new {
                board.requested_by.insert(slot.clone(), peer.into());
                "requested"
            } else {
                "already requested"
            };
            Ok(format!("read order {id}, slot {slot} {action}"))
        }
        Key::Slot(id) => {
            let slots = evidence
                .carrier_board
                .get(&id)
                .ok_or_else(|| AdkError::agent(format!("missing carrier board {id}")))?;
            board.slots.insert(id.clone(), *slots);
            Ok(format!("read carrier board {id}, capacity {slots}"))
        }
    }
}

// One in-memory allocation from one register snapshot. Every order needs one crate and one slot.
fn verify(board: &Board, register: &Register, opening: &[String], cap: usize) -> Option<Decision> {
    if !board.queue.is_empty() && board.reads < cap {
        return None;
    }
    let mut decision = Decision {
        status: "partial".into(),
        confirmed: vec![],
        held: opening.to_vec(),
        reason: "dispatch register unread".into(),
        owner_reads: 0,
    };
    if !board.queue.is_empty() {
        decision.reason = format!("pending {:?}", board.queue);
        return Some(decision);
    }
    if board.reads >= cap {
        return Some(decision);
    }
    decision.owner_reads = 1;
    for (slot, seen) in &board.slots {
        let verified = register.bookable_slots.get(slot).copied();
        if verified != Some(*seen) {
            decision.status = "conflict".into();
            let value = verified.map_or("missing".into(), |n| n.to_string());
            decision.reason =
                format!("carrier board {slot}={seen}, dispatch register {slot}={value}");
            return Some(decision);
        }
    }
    let mut stock = register.available_crates;
    let mut capacity = register.bookable_slots.clone();
    let mut orders: Vec<_> = board.orders.iter().collect();
    orders.sort_by_key(|(id, order)| (order.due_day, *id));
    decision.held.clear();
    for (id, order) in orders {
        let remaining = capacity
            .get_mut(&order.slot)
            .expect("verified carrier slot");
        if stock > 0 && *remaining > 0 {
            stock -= 1;
            *remaining -= 1;
            decision.confirmed.push(id.clone());
        } else {
            decision.held.push(id.clone());
        }
    }
    decision.status = "verified".into();
    decision.reason = "allocated by due day, then order ID".into();
    Some(decision)
}

#[async_trait]
impl Agent for Member {
    fn name(&self) -> &str {
        self.name
    }
    fn description(&self) -> &str {
        "Distributor disruption team member"
    }
    fn sub_agents(&self) -> &[Arc<dyn Agent>] {
        &[]
    }

    async fn run(&self, ctx: Arc<dyn InvocationContext>) -> adk_core::Result<EventStream> {
        // Each turn reads the preceding speaker's persisted ADK session state.
        let value = ctx
            .session()
            .state()
            .get(BOARD)
            .ok_or_else(|| AdkError::agent("inventory board missing"))?;
        let mut board: Board = serde_json::from_value(value)
            .map_err(|e| AdkError::agent(format!("invalid inventory board: {e}")))?;
        let mut event = Event::new(ctx.invocation_id());
        event.author = self.name.into();
        let message = match &self.role {
            Role::Peer {
                evidence,
                share_referrals,
            } => {
                let message = investigate(
                    &mut board,
                    evidence,
                    self.read_cap,
                    self.name,
                    *share_referrals,
                )?;
                event.actions.state_delta.insert(BOARD.into(), json!(board));
                message
            }
            Role::Owner { register, opening } => {
                match verify(&board, register, opening, self.read_cap) {
                    Some(decision) => {
                        event
                            .actions
                            .state_delta
                            .insert(DECISION.into(), json!(decision));
                        format!("decision ready: {} ({})", decision.status, decision.reason)
                    }
                    None => "waiting for evidence".into(),
                }
            }
        };
        event.set_content(Content::new("model").with_text(message));
        Ok(Box::pin(stream::iter([Ok(event)])))
    }
}

struct Receipt {
    turns: usize,
    rounds: usize,
    reads: usize,
    duplicates: usize,
    trace: Vec<String>,
    decision: Decision,
}

async fn replay(peers: &[&'static str], cap: usize, disputed: bool) -> Result<Receipt> {
    let mut fixture: Fixture =
        serde_json::from_str(include_str!("../../fixtures/disruption.json"))?;
    if disputed {
        fixture
            .dispatch_register
            .bookable_slots
            .insert("C7".into(), 0);
    }
    let mut board = Board::default();
    for id in &fixture.open_orders {
        board.request(Key::Order(id.clone()));
    }
    let evidence = Arc::new(fixture.evidence);
    let mut members: Vec<Arc<dyn Agent>> = peers
        .iter()
        .map(|name| {
            Arc::new(Member {
                name,
                role: Role::Peer {
                    evidence: evidence.clone(),
                    share_referrals: peers.len() > 1,
                },
                read_cap: cap,
            }) as Arc<dyn Agent>
        })
        .collect();
    members.push(Arc::new(Member {
        name: "dispatch_owner",
        role: Role::Owner {
            register: fixture.dispatch_register,
            opening: fixture.open_orders,
        },
        read_cap: cap,
    }));
    let team = BlackboardSpec {
        name: "disruption".into(),
        description: "Investigate a missing delivery".into(),
        members: members.iter().map(|agent| agent.name().into()).collect(),
        schedule: BlackboardSchedule::RoundRobin,
        transitions: vec![],
        policy: BlackboardPolicy {
            max_rounds: 4,
            termination: TeamTerminationPolicy {
                text_markers: vec!["decision ready:".into()],
                ..Default::default()
            },
            ..Default::default()
        },
    }
    .compile(members)?;
    let sessions = Arc::new(InMemorySessionService::new());
    sessions
        .create(CreateRequest {
            app_name: "dispatch".into(),
            user_id: "distributor".into(),
            session_id: Some("morning".into()),
            state: HashMap::from([(BOARD.into(), json!(board))]),
        })
        .await?;
    let runner = Runner::builder()
        .app_name("dispatch")
        .agent(Arc::new(team))
        .session_service(sessions)
        .build()?;
    let mut events = runner
        .run(
            UserId::new("distributor")?,
            SessionId::new("morning")?,
            Content::new("user").with_text("Investigate the delayed crate delivery."),
        )
        .await?;
    let mut trace = vec![];
    let mut rounds = 0;
    let mut decision: Option<Decision> = None;
    while let Some(event) = events.next().await {
        let event = event?;
        if let Some(value) = event.actions.state_delta.get(BOARD) {
            board = serde_json::from_value(value.clone())?;
        }
        if let Some(value) = event.actions.state_delta.get(DECISION) {
            ensure!(
                event.author == "dispatch_owner" && decision.is_none(),
                "invalid commitment author or duplicate decision"
            );
            decision = Some(serde_json::from_value(value.clone())?);
        }
        if let Some(content) = event.content() {
            for part in &content.parts {
                if let adk_core::Part::Text { text } = part {
                    trace.push(format!("{} -> {text}", event.author));
                    if event.author == "dispatch_owner" {
                        rounds += 1;
                    }
                }
            }
        }
    }
    let decision = decision.context("round limit reached before owner decision")?;
    Ok(Receipt {
        turns: trace.len(),
        rounds,
        reads: board.reads + decision.owner_reads,
        duplicates: board.duplicates,
        trace,
        decision,
    })
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let cap = args
        .next()
        .map(|arg| arg.parse::<usize>())
        .transpose()?
        .unwrap_or(4);
    let disputed = match args.next().as_deref() {
        None => false,
        Some("--disputed") => true,
        Some(_) => anyhow::bail!("usage: inventory-swarm [read_cap] [--disputed]"),
    };
    ensure!(
        args.next().is_none(),
        "usage: inventory-swarm [read_cap] [--disputed]"
    );
    for (label, peers) in [
        ("swarm", &["peer_a", "peer_b"][..]),
        ("single", &["investigator"][..]),
    ] {
        let receipt = replay(peers, cap, disputed).await?;
        for line in &receipt.trace {
            println!("{line}");
        }
        let d = &receipt.decision;
        println!(
            "{label}: status={} confirmed={:?} held={:?} reads={} duplicate_keys={} speaker_turns={} rounds={}",
            d.status,
            d.confirmed,
            d.held,
            receipt.reads,
            receipt.duplicates,
            receipt.turns,
            receipt.rounds
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn shared_slot_is_discovered_twice_read_once_and_allocated_once() -> Result<()> {
        let swarm = replay(&["peer_a", "peer_b"], 4, false).await?;
        let single = replay(&["investigator"], 4, false).await?;
        assert_eq!(swarm.decision, single.decision);
        assert_eq!(
            swarm.decision,
            Decision {
                status: "verified".into(),
                confirmed: vec!["East".into()],
                held: vec!["West".into()],
                reason: "allocated by due day, then order ID".into(),
                owner_reads: 1,
            }
        );
        for receipt in [&swarm, &single] {
            assert_eq!((receipt.reads, receipt.duplicates), (4, 1));
            assert_eq!(
                receipt
                    .trace
                    .iter()
                    .filter(|line| line.contains("read carrier board C7"))
                    .count(),
                1
            );
            assert_eq!(
                receipt
                    .trace
                    .iter()
                    .filter(|line| line.contains("decision ready:"))
                    .count(),
                1
            );
        }
        assert!(
            swarm
                .trace
                .iter()
                .any(|s| s == "peer_b -> read order West, slot C7 already requested")
        );
        assert!(
            swarm
                .trace
                .iter()
                .any(|s| s == "peer_b -> read carrier board C7, capacity 1")
        );
        assert_eq!((swarm.turns, single.turns), (6, 6));
        assert_eq!((swarm.rounds, single.rounds), (2, 3));
        Ok(())
    }

    #[tokio::test]
    async fn contradictory_register_holds_both_and_names_the_evidence() -> Result<()> {
        for peers in [&["peer_a", "peer_b"][..], &["investigator"][..]] {
            let result = replay(peers, 4, true).await?;
            assert_eq!(
                result.decision,
                Decision {
                    status: "conflict".into(),
                    confirmed: vec![],
                    held: vec!["East".into(), "West".into()],
                    reason: "carrier board C7=1, dispatch register C7=0".into(),
                    owner_reads: 1,
                }
            );
            assert_eq!(result.reads, 4);
        }
        Ok(())
    }

    #[tokio::test]
    async fn insufficient_reads_never_authorize_a_commitment() -> Result<()> {
        for cap in 0..4 {
            for peers in [&["peer_a", "peer_b"][..], &["investigator"][..]] {
                let result = replay(peers, cap, false).await?;
                assert_eq!(result.reads, cap);
                assert_eq!(result.decision.status, "partial");
                assert_eq!(result.decision.held, ["East", "West"]);
                assert!(result.decision.confirmed.is_empty());
                assert_eq!(result.decision.owner_reads, 0);
                if cap == 3 {
                    assert_eq!(result.decision.reason, "dispatch register unread");
                }
            }
        }
        Ok(())
    }
}
