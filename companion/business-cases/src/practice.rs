//! Replace one starting decision at a time, then run the matching lesson test.
use crate::Bag;
use serde_json::{Value, json};

pub(super) fn bag(width: u32, rack: u32, bags: &[Bag]) -> Value {
    // Starter assumes the first item fits. Filter by available stock and width, then choose the cheapest.
    let _ = width;
    match bags.first() {
        Some(b) => {
            json!({"status":"quote","name":b.name,"total":u64::from(rack)+u64::from(b.price)})
        }
        None => json!({"status":"review"}),
    }
}

pub(super) fn gate(opening: u32, fitted: u32, allowance: u32, turn_known: bool) -> Value {
    let clearance = i64::from(opening) - i64::from(fitted);
    // Starter checks the raw dimensions. Add the shop allowance and approach review.
    let _ = (allowance, turn_known);
    json!({"status":if clearance < 0 {"too_narrow"} else {"quote_ready"},"clearanceMm":clearance})
}

pub(super) fn routes(boots: &[String], guest: &[String], kitchen_preserved: bool) -> Value {
    // Check which spaces each person passes through and in which order.
    let _ = (boots, guest);
    json!({"boots":true,"guest":true,"ready":kitchen_preserved})
}

pub(super) fn bid(
    design: &str,
    priced: &str,
    baseline: u32,
    savings: &[u32],
    cap: u32,
    rooms: bool,
) -> Value {
    // Check revision identity, protect the room scope and subtract each permitted change once.
    let _ = (design, priced, savings, rooms);
    json!({"status":"review","estimate":baseline,"margin":i64::from(cap)-i64::from(baseline)})
}

pub(super) fn receipt(load: u32, direct: u32, bypass: Option<u32>, receiver: bool) -> Value {
    // Reaching the receiver and obtaining a receipt are independent facts.
    let _ = (load, direct, bypass);
    json!({"route":"direct","receipts":u8::from(receiver)})
}

pub(super) fn fleet(durations: [u32; 3], deadlines: [u32; 3], offline: bool) -> Value {
    // Two robots start together. In the outage fixture B and C restart after A finishes.
    let _ = (deadlines, offline);
    json!({"arrivals":durations,"late":[0,0,0]})
}
