use crate::Bag;
use serde_json::{Value, json};

pub(super) fn bag(width: u32, rack: u32, bags: &[Bag]) -> Value {
    let choice = bags
        .iter()
        .filter(|b| b.stock > 0 && b.width_mm >= width)
        .min_by_key(|b| (b.price, b.width_mm, &b.name));
    match choice {
        Some(b) => {
            json!({"status":"quote","name":b.name,"total":u64::from(b.price)+u64::from(rack)})
        }
        None => json!({"status":"review"}),
    }
}

pub(super) fn gate(opening: u32, fitted: u32, allowance: u32, turn_known: bool) -> Value {
    let clearance = i64::from(opening) - i64::from(fitted);
    let status = if clearance < 0 {
        "too_narrow"
    } else if clearance < i64::from(allowance) {
        "tight"
    } else if !turn_known {
        "check_turn"
    } else {
        "quote_ready"
    };
    json!({"status":status,"clearanceMm":clearance})
}

pub(super) fn routes(boots: &[String], guest: &[String], kitchen_preserved: bool) -> Value {
    let before_laundry = boots.iter().position(|room| room == "Laundry");
    let boots_ok = boots.first().is_some_and(|room| room == "Garage")
        && before_laundry.is_some_and(|i| !boots[..i].iter().any(|room| room == "Living"));
    let guest_ok = guest.first().is_some_and(|room| room == "Entry")
        && guest.last().is_some_and(|room| room == "Living")
        && !guest.iter().any(|room| room == "Office");
    json!({"boots":boots_ok,"guest":guest_ok,"ready":boots_ok && guest_ok && kitchen_preserved})
}

pub(super) fn bid(
    design: &str,
    priced: &str,
    baseline: u32,
    savings: &[u32],
    cap: u32,
    rooms: bool,
) -> Value {
    if design != priced {
        return json!({"status":"reprice"});
    }
    let savings: u64 = savings.iter().map(|s| u64::from(*s)).sum();
    let Some(estimate) = u64::from(baseline).checked_sub(savings) else {
        return json!({"status":"reprice"});
    };
    let margin = i64::from(cap) - estimate as i64;
    let status = if !rooms {
        "restore_scope"
    } else if margin < 0 {
        "revise"
    } else {
        "review"
    };
    json!({"status":status,"estimate":estimate,"margin":margin})
}

pub(super) fn receipt(load: u32, direct: u32, bypass: Option<u32>, receiver: bool) -> Value {
    let route = if load <= direct {
        "direct"
    } else if bypass.is_some_and(|w| load <= w) {
        "bypass"
    } else {
        "hold"
    };
    let count = u8::from(route != "hold" && receiver);
    json!({"route":route,"receipts":count})
}

pub(super) fn fleet(durations: [u32; 3], deadlines: [u32; 3], offline: bool) -> Value {
    let [a, b, c] = durations.map(u64::from);
    let baseline = [a, b, a.min(b) + c];
    // The second robot goes offline when A is received. Completed handoffs retain their timestamps.
    let arrivals = if offline && b > a {
        [a, a + b, a + b + c]
    } else if offline && baseline[2] > a {
        [a, b, a + c]
    } else {
        baseline
    };
    let late: Vec<_> = arrivals
        .iter()
        .zip(deadlines)
        .map(|(actual, due)| actual.saturating_sub(u64::from(due)))
        .collect();
    json!({"arrivals":arrivals,"late":late})
}
