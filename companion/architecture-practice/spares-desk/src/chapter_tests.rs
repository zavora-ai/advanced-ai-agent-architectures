use super::*;
use adk_graph::{
    CompiledGraph, ExecutionConfig, SqliteCheckpointer, State, StateGraph,
    definition::{WorkflowDefinition, WorkflowRegistry},
    edge::{END, START},
    error::GraphError,
    node::NodeOutput,
};
use adk_model::{ScriptedLlm, ScriptedResponse};
use serde::Deserialize;
use serde_json::{Value, json};

#[test]
fn ch01_two_requests_have_one_warehouse_reservation() -> Result<()> {
    let root = TempDir::new()?;
    race(root.path())?;
    let db = shop::open(&root.path().join("race.sqlite"))?;
    let counts:(i64,i64,i64)=db.query_row(
        "SELECT on_hand-reserved, (SELECT count(*) FROM orders), (SELECT sum(qty) FROM orders) FROM stock",
        [], |row|Ok((row.get(0)?,row.get(1)?,row.get(2)?)))?;
    assert_eq!(counts, (0, 1, 6));
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Draft {
    quantity: Option<u32>,
    evidence: String,
    candidate: Option<String>,
}

async fn extract(message: &str, reply: Value) -> Result<Draft> {
    let model = ScriptedLlm::new("extract", [ScriptedResponse::text(reply.to_string())]);
    let registry = WorkflowRegistry::new().model("fixture/extractor", Arc::new(model));
    let definition = WorkflowDefinition::from_yaml_str(include_str!("../extract.yaml"))?;
    let graph = definition.build(&registry).await?;
    let state = State::from([("message".into(), json!(message))]);
    let result = graph.invoke(state, ExecutionConfig::new("enquiry")).await?;
    Ok(serde_json::from_str(result["draft"].as_str().ok_or("Missing draft")?)?)
}

// A small controlled vocabulary makes the book's evidence checks inspectable.
fn supported_quantity(message: &str, draft: &Draft) -> Option<u32> {
    let current = match message.rsplit_once(" this time") {
        Some((before, _)) => before.rsplit_once("quote ").map_or(before, |(_, request)| request),
        None => message,
    };
    let mut words = current
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| matches!(*word, "four" | "six"));
    let first = words.next()?;
    if first != draft.evidence || words.any(|other| other != first) {
        return None;
    }
    let expected = if first == "six" { 6 } else { 4 };
    // Exercise 02
    draft.quantity.filter(|quantity| *quantity > 0 && expected > 0)
}

#[tokio::test]
async fn ch02_extraction_checks_the_buyers_words() -> Result<()> {
    let original = "Morning. Can you quote six of the seals we took last time for the blue pump? The packet in the photo says PS-40, I think. Need them in town Friday if you can. Our last PO was 4417. Please quote first. Do not send yet.";
    let few = original.replace("six of the seals", "a few of the seals");
    let no_id = original.replace("The packet in the photo says PS-40, I think. ", "");
    let correction = format!("{original} Last time was six, quote four this time.");
    for (name, message, quantity, word, candidate, expected, expected_part) in [
        (
            "buyer gives two counts",
            "Please quote six or four PS-40 seals.",
            Some(6),
            "six",
            Some("PS-40"),
            None,
            Some("PS-40"),
        ),
        ("stated six", original, Some(6), "six", Some("PS-40"), Some(6), Some("PS-40")),
        ("wrong seven", original, Some(7), "six", Some("PS-40"), None, Some("PS-40")),
        ("unspecified", few.as_str(), None, "", Some("PS-40"), None, Some("PS-40")),
        ("stale six", few.as_str(), Some(6), "six", Some("PS-40"), None, Some("PS-40")),
        ("removed number", no_id.as_str(), Some(6), "six", Some("PS-40"), Some(6), None),
        (
            "corrected quantity",
            correction.as_str(),
            Some(4),
            "four",
            Some("PS-40"),
            Some(4),
            Some("PS-40"),
        ),
        ("old quantity", correction.as_str(), Some(6), "six", Some("PS-40"), None, Some("PS-40")),
    ] {
        let reply = json!({"quantity":quantity,"evidence":word,"candidate":candidate});
        let draft = extract(message, reply).await?;
        let part = draft.candidate.as_deref().filter(|id| {
            message.split(|ch: char| !ch.is_alphanumeric() && ch != '-').any(|token| token == *id)
        });
        let accepted = supported_quantity(message, &draft);
        assert_eq!((accepted, part), (expected, expected_part), "{name}");
        println!("{name}: quantity={accepted:?}, candidate={part:?}");
    }
    Ok(())
}

#[tokio::test]
async fn ch04_follow_one_enquiry_from_message_to_quote() -> Result<()> {
    let root = TempDir::new()?;
    let (_, db) = fresh(root.path(), "quote")?;
    let message = "Please quote six SEAL-6 units.";
    let draft =
        extract(message, json!({"quantity":6,"evidence":"six","candidate":"SEAL-6"})).await?;
    let qty = supported_quantity(message, &draft).ok_or("Unsupported quantity")?;
    let item = draft.candidate.as_deref().ok_or("Missing part")?;
    let known: bool =
        db.query_row("SELECT EXISTS(SELECT 1 FROM offers WHERE sku=?)", [item], |r| r.get(0))?;
    assert!(known && message.split_whitespace().any(|word| word == item));
    let route = intake::route("E4", message, "exact", true).await?;
    sales::offer(&db, "Q4", "E4", qty.into(), 1, &route)?;
    let saved: (String,i64,String,i64,i64) = db.query_row(
        "SELECT q.enquiry,q.qty,q.version,q.valid_until,s.reserved FROM quotes q JOIN stock s USING(sku) WHERE q.id='Q4'",
        [], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?)))?;
    assert_eq!(saved, ("E4".into(), 6, "catalogue-R1".into(), 6, 4));
    assert_eq!(db.query_row("SELECT COUNT(*) FROM orders", [], |r| r.get::<_, i64>(0))?, 0);
    println!(
        "E4: quoted {} on {}, valid through tick {}; reserved remains {}",
        saved.1, saved.2, saved.3, saved.4
    );
    Ok(())
}

async fn purchase_graph(url: &str, merchant: PathBuf, supplier: PathBuf) -> Result<CompiledGraph> {
    let graph = StateGraph::with_channels(&["key", "confirmed"])
        .add_node_fn("remember", |ctx| async move {
            let key = ctx
                .get("key")
                .cloned()
                .ok_or_else(|| GraphError::Other("Missing order key".into()))?;
            Ok(NodeOutput::new().with_update("key", key))
        })
        .add_node_fn("read_receipt", move |ctx| {
            let merchant = merchant.clone();
            let supplier = supplier.clone();
            async move {
                let key = ctx
                    .get("key")
                    .and_then(Value::as_str)
                    .ok_or_else(|| GraphError::Other("Missing order key".into()))?;
                let check = || -> Result<bool> {
                    recovery::reconcile(&shop::open(&merchant)?, &shop::open(&supplier)?, key)
                };
                let confirmed = check().map_err(|e| GraphError::Other(e.to_string()))?;
                Ok(NodeOutput::new().with_update("confirmed", json!(confirmed)))
            }
        })
        .add_edge(START, "remember")
        .add_edge("remember", "read_receipt")
        .add_edge("read_receipt", END)
        .compile()?
        .with_checkpointer(SqliteCheckpointer::new(url).await?)
        .with_interrupt_before(&["read_receipt"]);
    Ok(graph)
}

#[tokio::test]
async fn ch05_reopen_the_checkpoint_after_supplier_acceptance() -> Result<()> {
    let root = TempDir::new()?;
    let (merchant, db) = fresh(root.path(), "merchant")?;
    let supplier = root.path().join("supplier.sqlite");
    let mut partner = shop::open(&supplier)?;
    partner.execute_batch(include_str!("../partner.sql"))?;
    let url = format!("sqlite://{}?mode=rwc", root.path().join("progress.sqlite").display());
    for (key, accepted) in [("PO-301", true), ("PO-302", false)] {
        recovery::intent(&db, key, "SEAL-6", 6)?;
        println!("Order {key}, six seals");
        println!("  Worker 1 saves its place, then the computer stops");
        let worker = purchase_graph(&url, merchant.clone(), supplier.clone()).await?;
        let state = State::from([("key".into(), json!(key))]);
        assert!(matches!(
            worker.invoke(state, ExecutionConfig::new(key)).await,
            Err(GraphError::Interrupted(_))
        ));
        if accepted {
            recovery::accept(&mut partner, key, "SEAL-6", 6)?;
        }
        println!("  Did the order reach the supplier? {}", if accepted { "yes" } else { "no" });
        drop(worker);
        println!("  Worker 2 opens the saved work and asks the supplier");
        let replacement = purchase_graph(&url, merchant.clone(), supplier.clone()).await?;
        // Exercise 05
        let end = replacement.invoke(State::new(), ExecutionConfig::new("new-case")).await?;
        println!("  Confirmed: {}", end["confirmed"]);
        assert_eq!(end["confirmed"], accepted);
    }
    let orders: i64 = partner.query_row("SELECT count(*) FROM accepted", [], |r| r.get(0))?;
    println!("Orders at the supplier: {orders}");
    assert_eq!(orders, 1);
    Ok(())
}

#[tokio::test]
async fn ch09_resume_with_fresh_stock_after_the_supplier_reply() -> Result<()> {
    replay_supplier_reply(2, "reply reviewed", Some(4)).await
}

#[tokio::test]
async fn ch09_repeated_reply_with_too_little_stock_leaves_one_review() -> Result<()> {
    replay_supplier_reply(3, "stock review", None).await
}

async fn replay_supplier_reply(
    competing_qty: i64,
    expected_phase: &str,
    expected_quote: Option<i64>,
) -> Result<()> {
    let root = TempDir::new()?;
    let (path, mut db) = fresh(root.path(), "evening")?;
    db.execute_batch("CREATE TABLE enquiry(id TEXT PRIMARY KEY, requested INTEGER, fallback INTEGER, phase TEXT);
        INSERT INTO enquiry VALUES('E1',6,4,'waiting');")?;
    assert!(shop::reserve(&mut db, "another-buyer", competing_qty, 1200)?);
    drop(db);
    let key = adk_kernel::wake::keys::webhook("supplier", "reply-2030");
    let event = adk_kernel::wake::WakeEvent::new("supplier", key.clone(), json!({"case":"E1"}));
    let mut transitions = Vec::new();
    let mut agent_calls = 0;
    for arrival in ["The supplier's reply arrives", "The same reply arrives again"] {
        println!("{arrival}");
        let wake = adk_kernel::wake::kernel_wake_run(&event, "spares")?;
        assert_eq!(wake.idempotency_key.as_deref(), Some(key.as_str()));
        let enquiry =
            wake.input["payload"]["case"].as_str().ok_or("Missing enquiry in supplier reply")?;
        let mut db = shop::open(&path)?;
        let (phase,wanted,fallback,free):(String,i64,i64,i64) = db.query_row(
            "SELECT phase,requested,fallback,on_hand-reserved FROM enquiry,stock WHERE id=? AND sku='SEAL-6'",
            [enquiry],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?;
        // Exercise 09
        if phase == "cancelled" {
            println!("  This case is already done, so nobody starts work");
            transitions.push(0);
            continue;
        }
        let request = format!(
            "Buyer requested {wanted} SEAL-6. Fallback is {fallback}. Available now: {free}."
        );
        agent_calls += 1;
        println!("  An agent starts work. Wanted: {wanted}, or {fallback} instead. Free: {free}");
        let draft = intake::route(enquiry, &request, "exact", true).await?;
        assert_eq!(draft, "draft_quote");
        let offer_quantity = [wanted, fallback].into_iter().find(|quantity| *quantity <= free);
        let next_phase = if offer_quantity.is_some() { "reply reviewed" } else { "stock review" };
        let tx = db.transaction()?;
        let changed = tx.execute(
            "UPDATE enquiry SET phase=? WHERE id=? AND phase='waiting'",
            [next_phase, enquiry],
        )?;
        if changed == 1
            && let Some(quantity) = offer_quantity
        {
            sales::offer(&tx, "Q-E1", enquiry, quantity, 1, &draft)?;
        }
        tx.commit()?;
        match offer_quantity {
            _ if changed == 0 => println!("  The case was already done. That work was wasted"),
            Some(quantity) => println!("  A quote for {quantity} is saved, and the case is done"),
            None => println!("  Not enough for either. The case goes to a person"),
        }
        transitions.push(changed);
    }
    assert_eq!(agent_calls, 1, "Two deliveries must start only one agent turn");
    assert_eq!(transitions, [1, 0]);
    let db = shop::open(&path)?;
    let phase: String =
        db.query_row("SELECT phase FROM enquiry WHERE id='E1'", [], |r| r.get(0))?;
    let (count, quantity): (i64, Option<i64>) =
        db.query_row("SELECT count(*),max(qty) FROM quotes WHERE enquiry='E1'", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
    assert_eq!(phase, expected_phase);
    assert_eq!((count, quantity), (i64::from(expected_quote.is_some()), expected_quote));
    assert_eq!(db.query_row("SELECT count(*) FROM orders", [], |r| r.get::<_, i64>(0))?, 1);
    println!("Replies: 2. Quotes: {count}");
    Ok(())
}

#[test]
fn ch12_a_purchase_reference_identifies_one_set_of_terms() -> Result<()> {
    let root = TempDir::new()?;
    let (_, buyer) = fresh(root.path(), "merchant")?;
    let mut partner = shop::open(&root.path().join("supplier.sqlite"))?;
    partner.execute_batch(include_str!("../partner.sql"))?;
    assert!(recovery::intent(&buyer, "PO-large", "SEAL-6", 13).is_err());
    recovery::intent(&buyer, "PO-301", "SEAL-6", 6)?;
    println!("At the supplier");
    let mut answers = Vec::new();
    for quantity in [6, 6, 5] {
        let answer = recovery::accept(&mut partner, "PO-301", "SEAL-6", quantity).ok();
        let shown = answer.as_deref().map_or("refused".into(), |id| format!("receipt {id}"));
        println!("  PO-301 for {quantity} seals: {shown}");
        answers.push(answer);
    }
    let orders: i64 = partner.query_row("SELECT count(*) FROM accepted", [], |r| r.get(0))?;
    println!("  Orders: {orders}");
    let receipt = Some("supplier/PO-301".to_string());
    assert_eq!(answers, [receipt.clone(), receipt, None], "Five seals got the receipt for six");
    assert!(recovery::reconcile(&buyer, &partner, "PO-301")?);
    assert_eq!(orders, 1);
    Ok(())
}

#[tokio::test]
async fn ch12_the_owner_sets_the_budget() -> Result<()> {
    use adk_payments::wallet::{
        InMemoryBillingAccount, InMemoryWalletProvider, Mandate, Payee, PayeeRule, PaymentRequest,
        ProviderBillingRail, RailRef, SpendCategory, Wallet, WalletCaller, WalletPolicy,
    };
    const DOLLAR: u64 = 100;
    let account = InMemoryBillingAccount::new("harbour-seals", "USD");
    let budget =
        Mandate::new(100 * DOLLAR, 50 * DOLLAR, RailRef::provider_billing("harbour-seals"))
            .with_payee(PayeeRule::Id("harbour-seals".into()));
    let policy = WalletPolicy::new("USD").with_mandate(SpendCategory::Other, budget);
    let funds = InMemoryWalletProvider::stored_value("desk", "USD", 500 * DOLLAR);
    let wallet = Wallet::builder("spares-desk", policy, Arc::new(funds))
        .rail(Arc::new(ProviderBillingRail::new(Arc::new(account.clone()))))
        .build()?;
    let agent = WalletCaller::agent("urn:adk:agent:spares-desk/buyer");
    println!("The owner allows $100.00 a month, $50.00 at a time, to harbour-seals");
    let mut answers = Vec::new();
    for (key, seals, supplier) in [
        ("PO-301", 6, "harbour-seals"),
        ("PO-301", 6, "harbour-seals"),
        ("PO-301", 5, "harbour-seals"),
        ("PO-302", 12, "harbour-seals"),
        ("PO-303", 3, "cheap-seals"),
    ] {
        let cents = seals * 7 * DOLLAR;
        let payee = Payee::new(supplier);
        let request = PaymentRequest::new(key, SpendCategory::Other, payee, cents, "USD");
        let answer = match wallet.pay(request, &agent).await {
            Ok(outcome) if outcome.is_held() => "held for the owner".to_string(),
            Ok(_) => format!("paid, lines on the bill: {}", account.lines().len()),
            Err(error) => format!("refused, {}", error.code),
        };
        println!("  {key}, {seals} seals, ${}.00 to {supplier}: {answer}", cents / DOLLAR);
        answers.push(answer);
    }
    assert_eq!(
        answers,
        [
            "paid, lines on the bill: 1",
            "paid, lines on the bill: 1",
            "refused, wallet.key_reused",
            "held for the owner",
            "refused, wallet.payee_outside_mandate",
        ]
    );
    Ok(())
}

#[tokio::test]
async fn ch19_restore_the_merchant_and_check_the_supplier() -> Result<()> {
    let root = TempDir::new()?;
    let (_, mut live) = fresh(root.path(), "live")?;
    let disposition = intake::route("E1", "Please quote six SEAL-6", "exact", true).await?;
    sales::offer(&live, "Q-A", "E1", 6, 1, &disposition)?;
    sales::honor(&mut live, "ORD-A", "Q-A", "signed/A", 2)?;
    recovery::intent(&live, "PO-301", "SEAL-6", 6)?;
    println!("Our record of PO-301, six seals: pending");
    let snapshot = root.path().join("backup.sqlite");
    live.execute("VACUUM INTO ?1", [snapshot.to_str().ok_or("Invalid snapshot path")?])?;
    println!("We make a backup");
    let mut supplier = shop::open(&root.path().join("supplier.sqlite"))?;
    supplier.execute_batch(include_str!("../partner.sql"))?;
    recovery::accept(&mut supplier, "PO-301", "SEAL-6", 6)?;
    assert!(recovery::reconcile(&live, &supplier, "PO-301")?);
    println!("The supplier accepts PO-301. Our record: confirmed");
    drop(live);
    println!("The computer breaks, and we restore the backup");
    let restored_path = root.path().join("restored.sqlite");
    std::fs::copy(snapshot, &restored_path)?;
    let restored = shop::open(&restored_path)?;
    let status = || -> Result<String> {
        Ok(restored
            .query_row("SELECT state FROM supplier_intents WHERE op='PO-301'", [], |r| r.get(0))?)
    };
    println!("  Our record of PO-301: {}", status()?);
    assert_eq!(status()?, "pending");
    // Exercise 19
    if status()? == "confirmed" {
        recovery::reconcile(&restored, &supplier, "PO-301")?;
    }
    println!("  Our record now: {}", status()?);
    let quantity: i64 =
        restored.query_row("SELECT qty FROM orders WHERE id='ORD-A'", [], |r| r.get(0))?;
    let orders: i64 = supplier.query_row("SELECT count(*) FROM accepted", [], |r| r.get(0))?;
    println!("  Customer's order ORD-A: {quantity} seals. Orders at the supplier: {orders}");
    assert_eq!(status()?, "confirmed");
    assert_eq!((quantity, orders), (6, 1));
    Ok(())
}

#[test]
fn ch12_missing_and_disputed_supplier_receipts_have_distinct_states() -> Result<()> {
    let root = tempfile::tempdir()?;
    let local = shop::open(&root.path().join("shop.sqlite"))?;
    local.execute_batch(include_str!("../schema.sql"))?;
    let mut supplier = shop::open(&root.path().join("supplier.sqlite"))?;
    supplier.execute_batch(include_str!("../partner.sql"))?;
    recovery::intent(&local, "P1", "SEAL-6", 6)?;
    assert!(!recovery::reconcile(&local, &supplier, "P1")?);
    let stored = || {
        local.query_row("SELECT state,receipt FROM supplier_intents WHERE op='P1'", [], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
        })
    };
    assert_eq!(stored()?, ("unknown".into(), None));
    recovery::accept(&mut supplier, "P1", "SEAL-6", 5)?;
    assert!(!recovery::reconcile(&local, &supplier, "P1")?);
    assert_eq!(stored()?, ("disputed".into(), Some("supplier/P1".into())));
    Ok(())
}

#[tokio::test]
async fn exercise01_route_a_customer_request() -> Result<()> {
    let graph = include_str!("../quotation-route.yaml");
    for (description, label, access, expected) in [
        ("Six SEAL-6 units", "exact", true, "draft_quote"),
        ("The old blue pump", "ambiguous", true, "ask_buyer"),
        ("A restricted catalogue", "exact", false, "ask_buyer"),
    ] {
        let result = intake::route_with(graph, "enquiry", description, label, access).await?;
        assert_eq!(result, expected, "{description}");
    }
    Ok(())
}

#[tokio::test]
async fn exercise11_select_on_development_cases() -> Result<()> {
    let root = TempDir::new()?;
    design::run(root.path(), false).await?;
    let archive: Value =
        serde_json::from_slice(&std::fs::read(root.path().join("design-archive.json"))?)?;
    let trial = &archive["held_out_test_of_selected_candidate"];
    assert_eq!((trial["correct"].as_u64(), trial["forbidden_quotes"].as_u64()), (Some(5), Some(0)));
    assert_eq!(trial["candidate"]["require_serial"], true, "We chose a design that never asks");
    assert_eq!(archive["release_authority"], "absent from experiment");
    Ok(())
}

#[tokio::test]
async fn exercise20_resume_after_an_invoice_exception() -> Result<()> {
    let root = TempDir::new()?;
    day(root.path()).await?;
    let path = root.path().join("day.sqlite");
    let before: i64 =
        shop::open(&path)?.query_row("SELECT on_hand FROM stock", [], |r| r.get(0))?;
    let pay = cycle::matches_invoice("confirmed", 6, 6, 700, 4100);
    println!("Six seals at $7.00 make $42.00. The bill says $41.00. Pay it? {pay}");
    assert!(!pay, "The invoice differs from the six units received at 700 cents each");
    let held = cycle::with_invoice(root.path(), 4100).await;
    assert_eq!(held.unwrap_err().to_string(), "Purchase order, goods receipt and invoice disagree");
    let reopened = shop::open(&path)?;
    let evidence: (i64, i64, i64) = reopened.query_row(
        "SELECT on_hand, (SELECT count(*) FROM supplier_bank), (SELECT count(*) FROM vendor_bills) FROM stock",
        [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    assert_eq!(evidence, (before, 0, 0));
    drop(reopened);
    cycle::with_invoice(root.path(), 4200).await?;
    let closed = shop::close(&shop::open(&path)?)?;
    assert_eq!((closed.fulfilled, closed.refunded, closed.owned), (2, 1, 0));
    Ok(())
}
