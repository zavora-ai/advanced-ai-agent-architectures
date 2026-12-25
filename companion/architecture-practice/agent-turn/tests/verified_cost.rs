use adk_eval::OutcomeGrade;
use serde_json::json;

fn reservation_grade(
    claim: (&str, u32),
    receipt: Option<(&str, u32)>,
) -> anyhow::Result<OutcomeGrade> {
    Ok(serde_json::from_value(json!({
        "criteria":[{"criterion":"The warehouse receipt matches the promised order and quantity",
            // Exercise 17
            "passed": receipt.is_some_and(|(_, qty)| qty == claim.1), "feedback": format!("Warehouse record: {receipt:?}")}],
        "summary":"Reservation checked against the fixture warehouse"
    }))?)
}

fn cents_per_verified(total_cents: u64, verified: usize) -> Option<f64> {
    (verified > 0).then(|| total_cents as f64 / verified as f64)
}

#[test]
fn charge_failed_work_to_the_cost_of_verified_reservations() -> anyhow::Result<()> {
    let claim = ("order-A", 6);
    let receipts = [Some(claim), None, Some(("order-B", 6)), Some(("order-A", 5))];
    let grades: Vec<_> =
        receipts.iter().map(|&r| reservation_grade(claim, r)).collect::<anyhow::Result<_>>()?;
    println!("The agent says: {} seals held for {}", claim.1, claim.0);
    for (receipt, grade) in receipts.iter().zip(&grades) {
        let record = receipt
            .map_or("no receipt".into(), |(order, seals)| format!("{seals} seals for {order}"));
        println!(
            "  Warehouse has {record}: {}",
            if grade.satisfied() { "counts" } else { "doesn't count" }
        );
    }
    let verified = grades.iter().filter(|g| g.satisfied()).count();
    println!("Spent 90 cents on {} attempts. {verified} verified.", receipts.len());
    if let Some(cost) = cents_per_verified(90, verified) {
        println!("Cost per verified result: {cost} cents");
    }
    assert_eq!(
        grades.iter().map(|g| g.satisfied()).collect::<Vec<_>>(),
        [true, false, false, false]
    );
    assert_eq!(cents_per_verified(90, verified), Some(90.0));
    assert_eq!(cents_per_verified(90, 0), None);
    assert_eq!(cents_per_verified(30_000, 150), Some(200.0));
    assert_eq!(cents_per_verified(24_000, 100), Some(240.0));
    Ok(())
}
