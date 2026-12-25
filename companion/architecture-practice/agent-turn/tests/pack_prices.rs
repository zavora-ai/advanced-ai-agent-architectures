use adk_agent::codeact::{CodeRuntime, ResumeWith, RunStep};
use adk_codeact_monty::MontyRuntime;
use serde_json::{Value, json};

fn run(program: &str, offers: Value) -> anyhow::Result<Value> {
    let runtime = MontyRuntime::new();
    let RunStep::Call { call, .. } = runtime.start(program, "pack_prices.py")? else {
        anyhow::bail!("Expected one offer lookup");
    };
    println!("Python asks Rust for: {}", call.function_name());
    // Exercise 08
    anyhow::ensure!(!call.function_name().is_empty(), "Tool unavailable");
    anyhow::ensure!(call.keyword_args() == [("family".into(), json!("fixture-seal"))]);
    let RunStep::Complete { value, .. } = call.resume(ResumeWith::Value(offers))? else {
        anyhow::bail!("Expected the comparison after the lookup");
    };
    for row in value["value"].as_array().into_iter().flatten() {
        println!(
            "  {}: {} packs, {} kits, {} cents",
            row["id"].as_str().unwrap_or_default(),
            row["packs"],
            row["delivered_kits"],
            row["total_minor"]
        );
    }
    Ok(value)
}

#[test]
fn python_compares_packs_but_cannot_place_an_order() -> anyhow::Result<()> {
    let program = include_str!("../fixtures/pack_prices.py");
    let mut offers = json!({"offers":[
        {"id":"single","revision":"A","kits_per_pack":1,"minimum_packs":1,"price_per_pack_minor":1020},
        {"id":"carton","revision":"B","kits_per_pack":4,"minimum_packs":1,"price_per_pack_minor":3900},
        {"id":"pair","revision":"C","kits_per_pack":2,"minimum_packs":4,"price_per_pack_minor":1900}
    ]});
    let rows = run(program, offers.clone())?;
    assert_eq!(
        rows,
        json!({"type":"final_result","value":[
            {"id":"single","revision":"A","packs":6,"delivered_kits":6,"overage":0,"total_minor":6120},
            {"id":"carton","revision":"B","packs":2,"delivered_kits":8,"overage":2,"total_minor":7800},
            {"id":"pair","revision":"C","packs":4,"delivered_kits":8,"overage":2,"total_minor":7600}
        ]})
    );
    println!("The supplier now sells cartons in threes");
    offers["offers"][1]["minimum_packs"] = json!(3);
    let revised = run(program, offers)?;
    assert_eq!(
        revised["value"][1],
        json!({"id":"carton","revision":"B","packs":3,"delivered_kits":12,"overage":6,"total_minor":11700})
    );
    let order = r#"call_tool("place_order", {"family": "fixture-seal"})"#;
    match run(order, json!({})) {
        Ok(_) => anyhow::bail!("Rust let the program place an order"),
        Err(refusal) => {
            println!("  Rust answers: {refusal}");
            assert_eq!(refusal.to_string(), "Tool unavailable");
        }
    }
    Ok(())
}
