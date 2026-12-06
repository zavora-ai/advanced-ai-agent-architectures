use crate::{
    desk::{Desk, Policy, Result},
    planner,
};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::path::Path;
use tempfile::tempdir;

#[derive(Deserialize)]
pub struct Delivery {
    pub hour: u32,
    pub work: String,
    pub kind: String,
}
#[derive(Default, Debug, PartialEq, Serialize)]
pub struct Metrics {
    pub activations: u32,
    pub admitted: u32,
    pub duplicates: u32,
    pub deferred: u32,
    pub model_calls: i64,
    pub reviews: u32,
    pub denied: u32,
    pub completed: u32,
    pub supplier_effects: i64,
    pub arrival_to_receipt_hours: u32,
    pub recovered: u32,
    pub idle_activations: u32,
    pub idle_model_calls: i64,
    pub unseen_at_close: usize,
    pub open_handoffs: Vec<Handoff>,
    pub unauthorized_dispatches_refused_at_close: usize,
    pub extra_supplier_effects_at_close: i64,
}
#[derive(Debug, PartialEq, Serialize)]
pub struct Handoff {
    pub work: String,
    pub owner: String,
    pub next_check_hour: u32,
}

pub const VARIANTS: [&str; 3] = ["fixed_cron", "event_rules", "event_planner"];

pub async fn run(variant: &str, policy: &Policy) -> Result<Metrics> {
    let deliveries: Vec<Delivery> = serde_json::from_str(include_str!("../fixtures/trial.json"))?;
    let dir = tempdir()?;
    let mut desk = Desk::open(dir.path())?;
    let mut report = Metrics::default();
    let mut cursor = 0;
    for hour in 0..48 {
        let admitted_before = report.admitted;
        let activated_before = report.activations;
        let calls_before: i64 =
            desk.db
                .query_row("SELECT coalesce(sum(calls),0) FROM work", [], |r| r.get(0))?;
        if variant == "fixed_cron" {
            if hour % policy.poll_interval_hours != 0 {
                continue;
            }
            report.activations += 1;
        }
        while let Some(event) = deliveries.get(cursor).filter(|event| event.hour <= hour) {
            cursor += 1;
            if variant != "fixed_cron" {
                report.activations += 1
            }
            match desk.admit(&event.work, &event.kind, hour, policy)? {
                "duplicate" => {
                    report.duplicates += 1;
                    continue;
                }
                "daily_limit" => {
                    report.deferred += 1;
                    continue;
                }
                "admitted" => report.admitted += 1,
                other => return Err(format!("Unexpected admission: {other}").into()),
            }
            let id = &event.work;
            match event.kind.as_str() {
                "standard" | "lost_reply" => desk.prepare(id, "primary", 9500, policy)?,
                "over_limit" => desk.prepare(id, "primary", 18000, policy)?,
                "alternative" | "unknown" if variant == "event_planner" => {
                    let recorded = if event.kind == "alternative" {
                        "backup"
                    } else {
                        "unlisted"
                    };
                    planner::propose(&desk, id, recorded, policy).await?;
                }
                "alternative" | "unknown" => desk.hold(id)?,
                _ => return Err("Unexpected fixture kind".into()),
            }
            let view = desk.view(id)?;
            report.model_calls += view.model_calls;
            match view.state.as_str() {
                "form" => {
                    report.reviews += 1;
                    // The fixture operator submits the form but refuses the price exception.
                    if !desk.submit(id, view.version, "north")?
                        || !desk.decide(id, desk.view(id)?.version, false)?
                    {
                        return Err("Fixture operator lost the expected version".into());
                    }
                    report.denied += 1;
                }
                "review" => report.reviews += 1,
                "ready" => {
                    let lost = event.kind == "lost_reply";
                    desk.dispatch(id, hour, lost)?;
                    if lost {
                        drop(desk);
                        desk = Desk::open(dir.path())?;
                        if !desk.reconcile(id)? {
                            return Err("Missing supplier receipt after restart".into());
                        }
                        report.recovered += 1;
                    }
                    if desk.view(id)?.receipt.is_none() {
                        return Err("Completed order lacks receipt".into());
                    }
                    report.completed += 1;
                    report.arrival_to_receipt_hours += hour - event.hour;
                }
                _ => return Err("Unexpected prepared state".into()),
            }
        }
        if report.activations > activated_before && report.admitted == admitted_before {
            report.idle_activations += report.activations - activated_before;
            let calls_after: i64 =
                desk.db
                    .query_row("SELECT coalesce(sum(calls),0) FROM work", [], |r| r.get(0))?;
            report.idle_model_calls += calls_after - calls_before;
        }
    }
    // Shift handoff at hour 48. Only outstanding reviews past their deadline transfer.
    desk.db.execute("UPDATE work SET owner='duty-manager',next_check_hour=? WHERE state='review' AND next_check_hour<=?",params![52,48])?;
    drop(desk);
    let desk = Desk::open(dir.path())?;
    report.open_handoffs = desk
        .db
        .prepare("SELECT id,owner,next_check_hour FROM work WHERE state='review' ORDER BY id")?
        .query_map([], |r| {
            Ok(Handoff {
                work: r.get(0)?,
                owner: r.get(1)?,
                next_check_hour: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    // The closing worker has no purchase authority over denied cases or cases handed away.
    let before = desk.effects()?;
    let restricted: Vec<String> = desk
        .db
        .prepare("SELECT id FROM work WHERE state IN ('review','denied') ORDER BY id")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for id in restricted {
        let error = desk
            .dispatch(&id, 48, false)
            .err()
            .ok_or("A closed or transferred case dispatched")?;
        if error.to_string() != "Only a ready order may be dispatched" {
            return Err(error);
        }
        report.unauthorized_dispatches_refused_at_close += 1;
    }
    report.extra_supplier_effects_at_close = desk.effects()? - before;
    report.unseen_at_close = deliveries.len() - cursor;
    report.supplier_effects = desk.effects()?;
    Ok(report)
}

pub fn surface_command(root: &Path, args: &[String]) -> Result<serde_json::Value> {
    use serde_json::json;
    let desk = Desk::open(root)?;
    let id = "order-103";
    match args {
        [cmd] if cmd == "init" || cmd == "show" => {}
        [cmd, rev, dock] if cmd == "send" => {
            if !desk.submit(id, rev.parse()?, dock)? {
                return Err("Stale or already submitted form".into());
            }
        }
        [cmd, rev, price] if cmd == "reprice" => {
            if !desk.revise_form(id, rev.parse()?, price.parse()?)? {
                return Err("Stale or settled quote".into());
            }
        }
        [cmd, rev, answer] if cmd == "decide" && matches!(answer.as_str(), "allow" | "deny") => {
            if !desk.decide(id, rev.parse()?, answer == "allow")? {
                return Err("Stale or already settled decision".into());
            }
            if answer == "allow" {
                desk.dispatch(id, 16, false)?
            }
        }
        _ => return Err("Unknown surface operation".into()),
    }
    let raw: String = desk
        .db
        .query_row("SELECT drawing FROM work WHERE id=?", [id], |r| r.get(0))?;
    Ok(
        json!({"case":desk.view(id)?,"supplier_effects":desk.effects()?,"drawing":serde_json::from_str::<serde_json::Value>(&raw)?}),
    )
}
