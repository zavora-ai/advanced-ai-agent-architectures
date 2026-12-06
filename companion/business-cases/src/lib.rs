//! Applied ADK Graph exercises. The practice feature selects the learner's implementation.
use adk_graph::{
    DeferredNodeConfig, StateGraph,
    edge::{END, START},
    error::GraphError,
    node::{ExecutionConfig, NodeOutput},
    state::State,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicU64, Ordering};

#[cfg(not(feature = "practice"))]
#[path = "solutions.rs"]
mod answers;
#[cfg(feature = "practice")]
#[path = "practice.rs"]
mod answers;

/// A bag from the storefront's sample catalog.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bag {
    /// Human-readable name.
    pub name: String,
    /// The inner compartment width in millimetres.
    pub width_mm: u32,
    /// Bag price in US dollars.
    pub price: u32,
    /// Latest available inventory count.
    pub stock: u32,
}

/// Inputs independently varied in the six hands-on exercises.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "lesson", rename_all = "snake_case")]
pub enum Exercise {
    /// Choose a stocked bag, returning a quote for the bag and its rack.
    Bag { sleeve_mm: u32, rack_price: u32, bags: Vec<Bag> },
    /// Evaluate the measured entrance against the equipped bike.
    Gate { opening_mm: u32, fitted_mm: u32, allowance_mm: u32, turn_known: bool },
    /// Check the routes in a proposed living arrangement.
    Routes { boots: Vec<String>, guest: Vec<String>, kitchen_preserved: bool },
    /// Join revision-scoped design review and financial review.
    Bid {
        design_revision: String,
        priced_revision: String,
        baseline: u32,
        savings: Vec<u32>,
        ceiling: u32,
        rooms_preserved: bool,
    },
    /// Assess an indoor bench trial using loaded width and receiver availability.
    Receipt { loaded_cm: u32, aisle_cm: u32, bypass_cm: Option<u32>, receiver: bool },
    /// Predict completion and lateness for three simulated ward handoffs.
    Fleet { durations: [u32; 3], deadlines: [u32; 3], offline: bool },
}
impl Exercise {
    fn evaluate(&self) -> Value {
        match self {
            Self::Bag { sleeve_mm, rack_price, bags } => {
                answers::bag(*sleeve_mm, *rack_price, bags)
            }
            Self::Gate { opening_mm, fitted_mm, allowance_mm, turn_known } => {
                answers::gate(*opening_mm, *fitted_mm, *allowance_mm, *turn_known)
            }
            Self::Routes { boots, guest, kitchen_preserved } => {
                answers::routes(boots, guest, *kitchen_preserved)
            }
            Self::Bid {
                design_revision,
                priced_revision,
                baseline,
                savings,
                ceiling,
                rooms_preserved,
            } => answers::bid(
                design_revision,
                priced_revision,
                *baseline,
                savings,
                *ceiling,
                *rooms_preserved,
            ),
            Self::Receipt { loaded_cm, aisle_cm, bypass_cm, receiver } => {
                answers::receipt(*loaded_cm, *aisle_cm, *bypass_cm, *receiver)
            }
            Self::Fleet { durations, deadlines, offline } => {
                answers::fleet(*durations, *deadlines, *offline)
            }
        }
    }
}

/// Run the exercise through a compiled graph. Two independent nodes inspect the
/// same submitted request. The deferred node assembles their evidence once.
///
/// # Example
/// ```no_run
/// # use business_agent_labs::{run, Exercise};
/// # #[tokio::main] async fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let report = run(Exercise::Gate { opening_mm: 510, fitted_mm: 580,
///     allowance_mm: 40, turn_known: true }).await?;
/// assert_eq!(report["result"]["status"], "too_narrow");
/// # Ok(()) }
/// ```
pub async fn run(task: Exercise) -> Result<Value, GraphError> {
    static SEQUENCE: AtomicU64 = AtomicU64::new(1);
    let graph = StateGraph::with_channels(&["request", "result", "kind", "report"])
        .add_node_fn("evaluate", |ctx| async move {
            let request: Exercise = serde_json::from_value(ctx.state["request"].clone())
                .map_err(|e| GraphError::Other(e.to_string()))?;
            Ok(NodeOutput::new().with_update("result", request.evaluate()))
        })
        .add_node_fn("identify", |ctx| async move {
            Ok(NodeOutput::new().with_update("kind", ctx.state["request"]["lesson"].clone()))
        })
        .add_deferred_node_fn(
            "assemble",
            |ctx| async move {
                let result = ctx
                    .get("result")
                    .ok_or_else(|| GraphError::Other("missing evaluation".into()))?;
                let kind =
                    ctx.get("kind").ok_or_else(|| GraphError::Other("missing lesson".into()))?;
                Ok(NodeOutput::new().with_update("report", json!({"lesson":kind,"result":result})))
            },
            DeferredNodeConfig::default(),
        )
        .add_edge(START, "evaluate")
        .add_edge(START, "identify")
        .add_edge("evaluate", "assemble")
        .add_edge("identify", "assemble")
        .add_edge("assemble", END)
        .compile()?;
    let mut state = State::new();
    state.insert("request".into(), json!(task));
    let run_id = format!("lesson-{}", SEQUENCE.fetch_add(1, Ordering::Relaxed));
    graph
        .invoke(state, ExecutionConfig::new(&run_id))
        .await?
        .remove("report")
        .ok_or_else(|| GraphError::Other("missing joined report".into()))
}
