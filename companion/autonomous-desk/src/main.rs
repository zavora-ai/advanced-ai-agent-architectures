mod desk;
mod drawing;
mod planner;
mod trial;
use desk::{Desk, Policy, Result};
use serde_json::json;
use std::{env, path::Path};
use tempfile::tempdir;

// Both paths use the same business identifier. The optional kernel path builds the actual
// ADK durable wake specification used by a resident worker.
#[cfg(feature = "sdk-kernel")]
fn wake_work(source: &str, delivery: &str, work: &str) -> Result<String> {
    use adk_kernel::wake::{WakeEvent, kernel_wake_run, keys};
    let key = keys::webhook(source, delivery);
    let event = WakeEvent::new(source, key.clone(), json!({"work":work}));
    let wake = kernel_wake_run(&event, "procurement")?;
    if wake.idempotency_key.as_deref() != Some(key.as_str()) {
        return Err("Kernel wake is missing its delivery identity".into());
    }
    Ok(wake.input["payload"]["work"]
        .as_str()
        .ok_or("Wake omitted its business key")?
        .into())
}

#[cfg(not(feature = "sdk-kernel"))]
fn wake_work(_source: &str, _delivery: &str, work: &str) -> Result<String> {
    Ok(work.into())
}

async fn admission(policy: &Policy) -> Result<serde_json::Value> {
    let dir = tempdir()?;
    let mut desk = Desk::open(dir.path())?;
    let stock_work = wake_work("warehouse", "event-7", "order-101")?;
    let scan_work = wake_work("morning-scan", "scan-1", "order-101")?;
    let stock = desk.admit(&stock_work, "standard", 1, policy)?;
    let scan = desk.admit(&scan_work, "standard", 2, policy)?;
    let conflict = desk.admit("order-101", "over_limit", 2, policy)?;
    let mut budget = vec![];
    for i in 1..=4 {
        budget.push(desk.admit(&format!("more-{i}"), "standard", 3, policy)?);
    }
    Ok(
        json!({"stock_alert":stock,"scheduled_scan":scan,"changed_payload":conflict,"other_requests":budget,"supplier_effects":desk.effects()?}),
    )
}

async fn recovery(policy: &Policy, reply: &str) -> Result<serde_json::Value> {
    let dir = tempdir()?;
    let mut desk = Desk::open(dir.path())?;
    desk.admit("order-102", "alternative", 7, policy)?;
    planner::propose(&desk, "order-102", reply, policy).await?;
    let saved = desk.view("order-102")?;
    if saved.state != "ready" {
        return Ok(json!({"checkpoint":saved,"supplier_effects":desk.effects()?}));
    }
    desk.dispatch("order-102", 7, true)?;
    let before = desk.view("order-102")?;
    drop(desk);
    let desk = Desk::open(dir.path())?;
    desk.reconcile("order-102")?;
    Ok(
        json!({"checkpoint":saved,"after_lost_reply":before,"after_restart":desk.view("order-102")?,"supplier_effects":desk.effects()?}),
    )
}

async fn surface_demo(policy: &Policy) -> Result<serde_json::Value> {
    let dir = tempdir()?;
    let path = dir.path();
    let run = |args: &[&str]| {
        trial::surface_command(
            path,
            &args.iter().map(|x| x.to_string()).collect::<Vec<_>>(),
        )
    };
    drawing::open(path, policy).await?;
    run(&["send", "1", "north"])?;
    run(&["reprice", "2", "19000"])?;
    let stale = run(&["decide", "2", "allow"]).is_err();
    run(&["send", "3", "south"])?;
    let approved = run(&["decide", "4", "allow"])?;
    let replay = run(&["decide", "4", "allow"]).is_err();
    Ok(json!({"old_approval_refused":stale,"replay_refused":replay,"result":approved}))
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let policy = Policy::load()?;
    let report = match args.as_slice() {
        [cmd] if cmd == "admit" => admission(&policy).await?,
        [cmd] if cmd == "recover" => recovery(&policy, "backup").await?,
        [cmd, reply] if cmd == "recover" => recovery(&policy, reply).await?,
        [cmd] if cmd == "surface" => surface_demo(&policy).await?,
        [cmd] if cmd == "trial" => {
            let mut out = serde_json::Map::new();
            for variant in trial::VARIANTS {
                out.insert(
                    variant.into(),
                    serde_json::to_value(trial::run(variant, &policy).await?)?,
                );
            }
            out.into()
        }
        [cmd, dir, op @ ..] if cmd == "web" => {
            if op == ["init"] {
                drawing::open(Path::new(dir), &policy).await?;
            }
            trial::surface_command(Path::new(dir), op)?
        }
        _ => return Err("Choose admit, recover [backup|unlisted], surface, or trial".into()),
    };
    println!("{}", serde_json::to_string_pretty(&report)?);
    // The record above is for programs. The same facts follow in words, on standard error.
    match args[0].as_str() {
        "admit" => admission_in_words(&report),
        "recover" => recovery_in_words(&report),
        "surface" => surface_in_words(&report),
        "trial" => trial_in_words(&report),
        _ => {}
    }
    Ok(())
}

fn words(value: &serde_json::Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_string)
}

fn admission_in_words(report: &serde_json::Value) {
    let more: Vec<_> = report["other_requests"]
        .as_array()
        .into_iter()
        .flatten()
        .map(words)
        .collect();
    eprintln!(
        "\nStock alert, order-101: {}",
        words(&report["stock_alert"])
    );
    eprintln!(
        "Morning scan, order-101: {}",
        words(&report["scheduled_scan"])
    );
    eprintln!(
        "order-101 with other terms: {}",
        words(&report["changed_payload"])
    );
    eprintln!("Four more orders: {}", more.join(", "));
    eprintln!(
        "Orders sent to the supplier: {}",
        report["supplier_effects"]
    );
}

fn recovery_in_words(report: &serde_json::Value) {
    let case = &report["checkpoint"];
    eprintln!("\nCalls to the model: {}", case["model_calls"]);
    if report["after_restart"].is_null() {
        eprintln!("The case is now: {}", words(&case["state"]));
    } else {
        let cents = case["price_cents"].as_i64().unwrap_or_default();
        eprintln!(
            "Saved first: buy from {} for ${}.00",
            words(&case["vendor"]),
            cents / 100
        );
        for (when, key) in [
            ("Reply lost", "after_lost_reply"),
            ("After a restart", "after_restart"),
        ] {
            let now = &report[key];
            let receipt = now["receipt"].as_str().unwrap_or("none");
            eprintln!("{when}: {}, receipt {receipt}", words(&now["state"]));
        }
        eprintln!(
            "Calls to the model by the end: {}",
            report["after_restart"]["model_calls"]
        );
    }
    eprintln!("Orders at the supplier: {}", report["supplier_effects"]);
}

fn surface_in_words(report: &serde_json::Value) {
    let answer = |refused: &serde_json::Value| {
        if refused == true {
            "refused"
        } else {
            "accepted"
        }
    };
    let case = &report["result"]["case"];
    let cents = case["price_cents"].as_i64().unwrap_or_default();
    eprintln!(
        "\nApproval from before the price change: {}",
        answer(&report["old_approval_refused"])
    );
    eprintln!(
        "New approval, ${}.00, {} dock: {}",
        cents / 100,
        words(&case["dock"]),
        words(&case["state"])
    );
    eprintln!(
        "The same approval again: {}",
        answer(&report["replay_refused"])
    );
    eprintln!(
        "Orders at the supplier: {}",
        report["result"]["supplier_effects"]
    );
}

fn trial_in_words(report: &serde_json::Value) {
    eprintln!("\n48 hours         woke up  orders placed  hours waited  model calls");
    for name in trial::VARIANTS {
        let row = &report[name];
        eprintln!(
            "{name:<15}{:>9}{:>15}{:>14}{:>13}",
            row["activations"].to_string(),
            row["completed"].to_string(),
            row["arrival_to_receipt_hours"].to_string(),
            row["model_calls"].to_string()
        );
    }
    eprintln!("Handed to the next shift");
    for name in trial::VARIANTS {
        let left = report[name]["open_handoffs"].as_array();
        let open: Vec<_> = left
            .into_iter()
            .flatten()
            .map(|case| {
                format!(
                    "{} to {}, check at hour {}",
                    words(&case["work"]),
                    words(&case["owner"]),
                    case["next_check_hour"]
                )
            })
            .collect();
        eprintln!("  {name}: {}", open.join("; "));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn ch13_two_sources_admit_one_business_request_and_cap_daily_work() -> Result<()> {
        let mut p = Policy::load()?;
        p.daily_admissions = 1;
        let value = admission(&p).await?;
        assert_eq!(value["stock_alert"], "admitted");
        assert_eq!(value["scheduled_scan"], "duplicate");
        assert_eq!(value["changed_payload"], "conflict");
        assert_eq!(
            value["other_requests"],
            json!(["daily_limit", "daily_limit", "daily_limit", "daily_limit"])
        );
        assert_eq!(value["supplier_effects"], 0);
        Ok(())
    }

    #[tokio::test]
    async fn ch14_lost_reply_is_reconciled_without_a_second_order() -> Result<()> {
        let report = recovery(&Policy::load()?, "backup").await?;
        assert_eq!(report["after_lost_reply"]["state"], "dispatching");
        assert!(report["after_lost_reply"]["receipt"].is_null());
        assert_eq!(report["after_restart"]["receipt"], "supplier/order-102");
        assert_eq!(report["after_restart"]["model_calls"], 1);
        assert_eq!(report["supplier_effects"], 1);
        Ok(())
    }

    #[tokio::test]
    async fn ch14_unlisted_supplier_and_exhausted_model_budget_hold_the_order() -> Result<()> {
        let mut p = Policy::load()?;
        let unlisted = recovery(&p, "unlisted").await?;
        assert_eq!(unlisted["checkpoint"]["state"], "review");
        assert_eq!(unlisted["supplier_effects"], 0);
        p.planner_calls = 0;
        let no_budget = recovery(&p, "backup").await?;
        assert_eq!(no_budget["checkpoint"]["model_calls"], 0);
        assert_eq!(no_budget["checkpoint"]["state"], "review");
        Ok(())
    }

    #[test]
    fn ch14_expired_authority_prevents_dispatch_and_transfers_to_a_reviewer() -> Result<()> {
        let root = tempdir()?;
        let mut desk = Desk::open(root.path())?;
        let p = Policy::load()?;
        desk.admit("E", "standard", 1, &p)?;
        desk.prepare("E", "primary", 9500, &p)?;
        assert!(desk.dispatch("E", 7, false).is_err());
        let detail: (String, String, i64) = desk.db.query_row(
            "SELECT state,owner,next_check_hour FROM work WHERE id='E'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        assert_eq!(detail, ("review".into(), "purchasing-lead".into(), 11));
        assert_eq!(desk.effects()?, 0);
        Ok(())
    }

    #[tokio::test]
    async fn ch15_stale_and_replayed_approvals_cannot_buy_twice() -> Result<()> {
        let report = surface_demo(&Policy::load()?).await?;
        assert_eq!(report["old_approval_refused"], true);
        assert_eq!(report["replay_refused"], true);
        assert_eq!(report["result"]["supplier_effects"], 1);
        assert_eq!(report["result"]["case"]["price_cents"], 19000);
        assert_eq!(report["result"]["case"]["dock"], "south");
        Ok(())
    }

    #[tokio::test]
    async fn ch16_same_stream_compares_receipts_delays_and_model_calls() -> Result<()> {
        for (strategy, completed, reviews, calls, delay) in [
            ("fixed_cron", 3, 3, 0, 15),
            ("event_rules", 3, 3, 0, 0),
            ("event_planner", 4, 2, 2, 0),
        ] {
            let m = trial::run(strategy, &Policy::load()?).await?;
            assert_eq!(
                (m.activations, m.admitted, m.duplicates, m.unseen_at_close),
                (8, 6, 2, 0)
            );
            assert_eq!(
                (
                    m.completed,
                    m.reviews,
                    m.model_calls,
                    m.arrival_to_receipt_hours
                ),
                (completed, reviews, calls, delay)
            );
            assert_eq!(
                (m.recovered, m.denied, m.supplier_effects),
                (1, 1, completed.into())
            );
        }
        Ok(())
    }

    #[tokio::test]
    async fn ch16_idle_wakes_make_no_model_calls_and_open_reviews_have_a_durable_owner()
    -> Result<()> {
        for strategy in trial::VARIANTS {
            let m = trial::run(strategy, &Policy::load()?).await?;
            assert_eq!(m.idle_activations, 2);
            assert_eq!(m.idle_model_calls, 0);
            assert_eq!(
                m.unauthorized_dispatches_refused_at_close,
                m.open_handoffs.len() + 1
            );
            assert_eq!(m.extra_supplier_effects_at_close, 0);
            let ids: Vec<_> = m.open_handoffs.iter().map(|h| h.work.as_str()).collect();
            if strategy == "event_planner" {
                assert_eq!(ids, ["order-105"])
            } else {
                assert_eq!(ids, ["order-102", "order-105"])
            }
            for h in m.open_handoffs {
                assert_eq!((h.owner.as_str(), h.next_check_hour), ("duty-manager", 52))
            }
        }
        Ok(())
    }
    #[tokio::test]
    async fn ch16_shorter_cron_interval_keeps_three_orders_and_shortens_the_wait() -> Result<()> {
        let mut policy = Policy::load()?;
        policy.poll_interval_hours = 3;
        let report = trial::run("fixed_cron", &policy).await?;
        assert_eq!(
            (
                report.activations,
                report.completed,
                report.arrival_to_receipt_hours
            ),
            (16, 3, 6)
        );
        Ok(())
    }
}
