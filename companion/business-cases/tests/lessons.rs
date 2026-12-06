use business_agent_labs::{Bag, Exercise, run};
use serde_json::{Value, json};

async fn expect(task: Exercise, kind: &str, result: Value) {
    assert_eq!(
        run(task).await.expect("the ADK graph should return evidence"),
        json!({"lesson":kind,"result":result})
    );
}
#[tokio::test]
async fn lesson_01_choose_a_bag() {
    let bags = |wide| {
        vec![
            Bag { name: "City".into(), width_mm: 350, price: 85, stock: 1 },
            Bag { name: "Tour".into(), width_mm: 400, price: 112, stock: wide },
        ]
    };
    for (w, stock, answer) in [
        (330, 1, json!({"status":"quote","name":"City","total":153})),
        (380, 1, json!({"status":"quote","name":"Tour","total":180})),
        (380, 0, json!({"status":"review"})),
        (410, 1, json!({"status":"review"})),
    ] {
        expect(Exercise::Bag { sleeve_mm: w, rack_price: 68, bags: bags(stock) }, "bag", answer)
            .await;
    }
    let mut expensive_first = bags(1);
    expensive_first.reverse();
    expect(
        Exercise::Bag { sleeve_mm: 330, rack_price: 68, bags: expensive_first },
        "bag",
        json!({"status":"quote","name":"City","total":153}),
    )
    .await;
    let mut smaller = bags(1);
    smaller[1].width_mm = 370;
    expect(
        Exercise::Bag { sleeve_mm: 380, rack_price: 68, bags: smaller },
        "bag",
        json!({"status":"review"}),
    )
    .await;
}
#[tokio::test]
async fn lesson_02_gate_boundaries() {
    for (w, known, status, delta) in [
        (510, true, "too_narrow", -70),
        (580, true, "tight", 0),
        (619, true, "tight", 39),
        (620, false, "check_turn", 40),
        (620, true, "quote_ready", 40),
        (700, true, "quote_ready", 120),
    ] {
        expect(
            Exercise::Gate { opening_mm: w, fitted_mm: 580, allowance_mm: 40, turn_known: known },
            "gate",
            json!({"status":status,"clearanceMm":delta}),
        )
        .await;
    }
}
#[tokio::test]
async fn lesson_03_trace_both_routes() {
    for (b, g, k, boots_ok, guest_ok, ready) in [
        (vec!["Garage", "Laundry"], vec!["Entry", "Living"], true, true, true, true),
        (vec!["Garage", "Living", "Laundry"], vec!["Entry", "Living"], true, false, true, false),
        (vec!["Garage", "Laundry"], vec!["Entry", "Office", "Living"], true, true, false, false),
        (vec!["Garage"], vec!["Entry", "Living"], true, false, true, false),
        (vec!["Garage", "Laundry"], vec!["Entry", "Living"], false, true, true, false),
    ] {
        expect(
            Exercise::Routes {
                boots: b.into_iter().map(str::to_string).collect(),
                guest: g.into_iter().map(str::to_string).collect(),
                kitchen_preserved: k,
            },
            "routes",
            json!({"boots":boots_ok,"guest":guest_ok,"ready":ready}),
        )
        .await;
    }
}
#[tokio::test]
async fn lesson_04_join_the_same_revision() {
    for (rev, savings, cap, rooms, answer) in [
        (
            "A",
            vec![20000],
            820000,
            true,
            json!({"status":"revise","estimate":825000,"margin":-5000}),
        ),
        (
            "A",
            vec![20000, 32000],
            800000,
            true,
            json!({"status":"review","estimate":793000,"margin":7000}),
        ),
        ("B", vec![20000, 32000], 800000, true, json!({"status":"reprice"})),
        ("A", vec![25000], 820000, true, json!({"status":"review","estimate":820000,"margin":0})),
        ("A", vec![25000], 819999, true, json!({"status":"revise","estimate":820000,"margin":-1})),
        (
            "A",
            vec![25000],
            820000,
            false,
            json!({"status":"restore_scope","estimate":820000,"margin":0}),
        ),
        ("A", vec![950000], 820000, true, json!({"status":"reprice"})),
    ] {
        expect(
            Exercise::Bid {
                design_revision: "A".into(),
                priced_revision: rev.into(),
                baseline: 845000,
                savings,
                ceiling: cap,
                rooms_preserved: rooms,
            },
            "bid",
            answer,
        )
        .await;
    }
}
#[tokio::test]
async fn lesson_05_require_a_receipt() {
    for (w, bypass, available, route, receipts) in [
        (48, None, true, "direct", 1),
        (48, None, false, "direct", 0),
        (60, Some(70), true, "bypass", 1),
        (60, None, true, "hold", 0),
        (60, Some(59), false, "hold", 0),
    ] {
        expect(
            Exercise::Receipt {
                loaded_cm: w,
                aisle_cm: 55,
                bypass_cm: bypass,
                receiver: available,
            },
            "receipt",
            json!({"route":route,"receipts":receipts}),
        )
        .await;
    }
}
#[tokio::test]
async fn lesson_06_replan_the_linen_round() {
    for (durations, due, offline, arrivals, late) in [
        ([8, 11, 9], [9, 15, 20], false, [8, 11, 17], [0, 0, 0]),
        ([8, 11, 9], [9, 15, 20], true, [8, 19, 28], [0, 4, 8]),
        ([8, 11, 9], [12, 20, 30], true, [8, 19, 28], [0, 0, 0]),
        ([8, 11, 12], [9, 15, 20], true, [8, 19, 31], [0, 4, 11]),
        ([8, 8, 9], [9, 15, 20], true, [8, 8, 17], [0, 0, 0]),
        ([8, 5, 9], [9, 15, 20], true, [8, 5, 17], [0, 0, 0]),
        ([8, 3, 2], [9, 15, 20], true, [8, 3, 5], [0, 0, 0]),
    ] {
        expect(
            Exercise::Fleet { durations, deadlines: due, offline },
            "fleet",
            json!({"arrivals":arrivals,"late":late}),
        )
        .await;
    }
}
