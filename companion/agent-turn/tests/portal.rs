use adk_computer_use::*;
use adk_graph::{ExecutionConfig, State};
use async_trait::async_trait;
use chrono::{Duration, Utc};
use serde_json::{Value, json};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

const ORDER: &str = "PO-301";

#[derive(Default)]
struct Supplier {
    submissions: AtomicUsize,
    allocation: Mutex<Option<(String, String, u32)>>,
}

struct Portal {
    expires_before_click: bool,
    receipt_visible: bool,
    supplier: Supplier,
}

#[async_trait]
impl ComputerUseRuntime for Portal {
    async fn discover_capabilities(&self) -> Result<Value> {
        Ok(json!(["submit_allocation"]))
    }

    async fn observe_visual(&self) -> Result<Value> {
        Ok(json!({"page": "allocation", "account": "spares", "order": ORDER}))
    }

    async fn observe_semantic(&self) -> Result<Value> {
        Ok(json!({"button": "Submit allocation", "item": "SEAL-6", "quantity": 6}))
    }

    async fn preview_action(&self, proposed: Value) -> Result<ActionPreview> {
        let allowed = proposed == json!({"order":ORDER,"item":"SEAL-6","quantity":6});
        let now = Utc::now();
        Ok(ActionPreview {
            envelope: ActionEnvelope {
                action_id: ORDER.into(),
                session_id: "supplier".into(),
                execution_group_id: None,
                principal_id: "clerk".into(),
                agent_id: None,
                tool: "submit_allocation".into(),
                operation: "submit_allocation".into(),
                action_class: ActionClass::CommunicateExternal,
                requested_mode: ExecutionMode::Background,
                target: None,
                target_sensitivity: None,
                resource: None,
                provenance: None,
                data_labels: vec![],
                postcondition: Some(ActionPostcondition::UiElement {
                    role: Some("row".into()),
                    label: Some(ORDER.into()),
                    exists: true,
                    value_digest: None,
                }),
                reversible: false,
                external_side_effect: true,
                proposed_at: now.to_rfc3339(),
                expires_at: (now + Duration::minutes(1)).to_rfc3339(),
                args_digest: "fixed-six-unit-request".into(),
            },
            executable: allowed,
            blocker: (!allowed).then(|| "unknown order".into()),
            policy: PolicyDecision {
                decision: if allowed { "allow" } else { "deny" }.into(),
                policy_digest: "fixture-policy".into(),
                reasons: vec![],
                grant_id: None,
            },
            capability: ExecutionCapability {
                app_id: "supplier".into(),
                operation: "submit_allocation".into(),
                backend: "simulated portal".into(),
                supported_modes: vec![ExecutionMode::Background],
                interference: "none".into(),
                confidence: 1.0,
                verified_at: None,
                verification_source: "fixture".into(),
            },
        })
    }

    async fn acquire_lease(&self, action: &ActionEnvelope) -> Result<ControlLease> {
        Ok(ControlLease {
            lease_id: "portal-lease".into(),
            revision: 1,
            session_id: action.session_id.clone(),
            principal_id: action.principal_id.clone(),
            agent_id: None,
            kind: "cooperative".into(),
            execution_mode: action.requested_mode,
            state: "active".into(),
            acquired_at: None,
            expires_at: (Utc::now() + Duration::minutes(1)).to_rfc3339(),
            action_budget: 1,
            actions_used: 0,
            boundaries: LeaseBoundaries::default(),
        })
    }

    async fn execute_action(
        &self,
        action: &ActionEnvelope,
        _: &ControlLease,
        _: Option<&str>,
    ) -> Result<ExecutionReceipt> {
        // Read the control again at dispatch. The fixture can change pages between observations.
        let current = if self.expires_before_click {
            json!({"page":"sign-in","button":"Sign in"})
        } else {
            json!({"page":"allocation","account":"spares","order":ORDER,"item":"SEAL-6","quantity":6,"button":"Submit allocation"})
        };
        let target = json!({"page":"allocation","account":"spares","order":action.action_id,"item":"SEAL-6","quantity":6,"button":"Submit allocation"});
        let status = if current != target {
            ReceiptStatus::Rejected
        } else {
            self.supplier.submissions.fetch_add(1, Ordering::SeqCst);
            *self.supplier.allocation.lock().unwrap() =
                Some((action.action_id.clone(), "SEAL-6".into(), 6));
            ReceiptStatus::Committed
        };
        Ok(ExecutionReceipt {
            receipt_id: "portal-event-1".into(),
            session_id: action.session_id.clone(),
            action_id: action.action_id.clone(),
            action_digest: action.args_digest.clone(),
            attempt: 1,
            status,
            created_at: None,
            updated_at: None,
            result: None,
            error: None,
        })
    }

    async fn verify(
        &self,
        receipt: &ExecutionReceipt,
        expected: Option<&ActionPostcondition>,
    ) -> Result<VerificationOutcome> {
        if receipt.status != ReceiptStatus::Committed {
            return Ok(VerificationOutcome::Failed {
                reason: "The session expired before submission".into(),
            });
        }
        let Some(ActionPostcondition::UiElement { label: Some(order), .. }) = expected else {
            return Ok(VerificationOutcome::CommittedUnverified {
                reason: "Missing allocation reference".into(),
            });
        };
        if !self.receipt_visible {
            return Ok(VerificationOutcome::CommittedUnverified {
                reason: "Supplier records are unavailable".into(),
            });
        }
        if self.supplier.allocation.lock().unwrap().as_ref()
            == Some(&(order.clone(), "SEAL-6".into(), 6))
        {
            Ok(VerificationOutcome::Verified)
        } else {
            Ok(VerificationOutcome::Failed { reason: "Order or quantity differs".into() })
        }
    }
}

#[tokio::test]
async fn a_click_and_a_verified_allocation_have_different_evidence() -> anyhow::Result<()> {
    for (story, expired, visible, expected_count, expected_status) in [
        ("Everything works", false, true, 1, "completed"),
        ("The form expires before the click", true, true, 0, "verification_failed"),
        ("The supplier's record can't be read", false, false, 1, "committed_unverified"),
    ] {
        let portal = Arc::new(Portal {
            expires_before_click: expired,
            receipt_visible: visible,
            supplier: Supplier::default(),
        });
        let scope =
            Arc::new(ScopeAuthorizer::new(["computer:plan", "computer:execute:background"]));
        let graph = build_reference_graph(portal.clone(), scope)?;
        let mut state = State::new();
        state.insert("proposed_action".into(), json!({"order":ORDER,"item":"SEAL-6","quantity":6}));
        let result = graph.invoke(state, ExecutionConfig::new("allocation")).await?;
        println!(
            "{story}\n  forms sent: {}, status: {}, verified: {}",
            portal.supplier.submissions.load(Ordering::SeqCst),
            result["result"]["status"].as_str().unwrap_or("missing"),
            result["verified"]
        );
        assert_eq!(portal.supplier.submissions.load(Ordering::SeqCst), expected_count);
        assert_eq!(result["result"]["status"], expected_status);
        assert_eq!(result["verified"], expected_status == "completed");
    }
    Ok(())
}
