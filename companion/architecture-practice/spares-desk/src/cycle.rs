use crate::{Result, day, shop};
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use std::path::Path;

/// Advance the first trading day: independently simulate goods receipt, invoice, and bank posting.
pub async fn next_morning(root: &Path) -> Result<()> {
    with_invoice(root, 4200).await
}

pub(super) async fn with_invoice(root: &Path, vendor_total: i64) -> Result<()> {
    if !root.join("day.sqlite").exists() {
        day(root).await?;
    }
    let mut db = shop::open(&root.join("day.sqlite"))?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS vendor_bills (
        op TEXT PRIMARY KEY REFERENCES supplier_intents, goods_receipt TEXT UNIQUE NOT NULL,
        invoice TEXT UNIQUE NOT NULL, cents INTEGER NOT NULL CHECK(cents>0), paid INTEGER DEFAULT 0);
        CREATE TABLE IF NOT EXISTS supplier_journals (
        id TEXT PRIMARY KEY, op TEXT REFERENCES vendor_bills, dr TEXT, cr TEXT, cents INTEGER CHECK(cents>0));
        CREATE TABLE IF NOT EXISTS supplier_bank (receipt TEXT PRIMARY KEY, op TEXT REFERENCES vendor_bills,
        cents INTEGER NOT NULL CHECK(cents<0));")?;
    let op = "PO-301";
    let received = 6_i64;
    let unit_cost = 700_i64;
    // Three-way match uses committed order, independently supplied receiving record and vendor invoice.
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let (qty, state): (i64, String) =
        tx.query_row("SELECT qty,state FROM supplier_intents WHERE op=?", [op], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
    let existing: Option<i64> =
        tx.query_row("SELECT cents FROM vendor_bills WHERE op=?", [op], |r| r.get(0)).optional()?;
    if existing.is_some() {
        return Err("A new cycle requires a fresh fixture".into());
    }
    if !matches_invoice(&state, qty, received, unit_cost, vendor_total) {
        return Err("Purchase order, goods receipt and invoice disagree".into());
    }
    tx.execute(
        "INSERT INTO vendor_bills VALUES(?,?,?, ?,0)",
        params![op, "dock/R-06", "vendor/V-31", vendor_total],
    )?;
    tx.execute(
        "INSERT INTO supplier_journals VALUES('receipt',?,'inventory','accounts_payable',?)",
        params![op, vendor_total],
    )?;
    tx.execute("UPDATE stock SET on_hand=on_hand+? WHERE sku='SEAL-6'", [received])?;
    tx.commit()?;
    // Owner authorizes settlement of this approved invoice. The exported bank line is checked separately.
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let changed =
        tx.execute("UPDATE vendor_bills SET paid=1 WHERE op=? AND paid=0 AND cents<=5000", [op])?;
    if changed != 1 {
        return Err("Payment requires an eligible unpaid invoice".into());
    }
    tx.execute(
        "INSERT INTO supplier_journals VALUES('disburse',?,'accounts_payable','cash',?)",
        params![op, vendor_total],
    )?;
    tx.commit()?;
    let expected: i64 =
        db.query_row("SELECT SUM(cents) FROM supplier_journals WHERE cr='cash'", [], |r| r.get(0))?;
    let before: i64 =
        db.query_row("SELECT COALESCE(-SUM(cents),0) FROM supplier_bank", [], |r| r.get(0))?;
    assert_ne!(expected, before);
    db.execute("INSERT INTO supplier_bank VALUES('BANK-V31',?,-4200)", [op])?;
    let actual: i64 =
        db.query_row("SELECT -SUM(cents) FROM supplier_bank WHERE op=?", [op], |r| r.get(0))?;
    assert_eq!(expected, actual);
    shop::deliver(&mut db, "ORD-C", "carrier/103")?;
    let end = shop::close(&db)?;
    assert!(end.can_close());
    assert_eq!((end.fulfilled, end.refunded, end.owned), (2, 1, 0));
    let sales: i64 = db.query_row(
        "SELECT SUM(CASE WHEN credit_account='sales' THEN cents
        WHEN debit_account='sales_returns' THEN -cents ELSE 0 END) FROM journals",
        [],
        |r| r.get(0),
    )?;
    let cost: i64 = db.query_row(
        "SELECT SUM(CASE WHEN debit_account='cost_of_goods' THEN cents
        WHEN credit_account='cost_of_goods' THEN -cents ELSE 0 END) FROM journals",
        [],
        |r| r.get(0),
    )?;
    let cash: i64 = db.query_row(
        "SELECT (SELECT SUM(cents) FROM bank_feed)+(SELECT SUM(cents) FROM supplier_bank)",
        [],
        |r| r.get(0),
    )?;
    let stock: (i64, i64) =
        db.query_row("SELECT on_hand,reserved FROM stock", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
    assert_eq!((cash, sales - cost, stock), (600, 2000, (12, 4)));
    println!("Day two");
    println!(
        "  Supplier's bill: six seals at $7.00 is $42.00. It matches the order and the delivery"
    );
    println!("  We pay it, and the bank shows the same $42.00");
    println!("The books after two days");
    println!(
        "  Orders: {} delivered, {} refunded, {} waiting",
        end.fulfilled, end.refunded, end.owned
    );
    println!("  Cash: up ${}.00", cash / 100);
    println!("  Profit on the seals we sold: ${}.00", (sales - cost) / 100);
    println!("  On the shelf: {} seals, {} of them reserved", stock.0, stock.1);
    Ok(())
}

pub(super) fn matches_invoice(
    state: &str,
    qty: i64,
    received: i64,
    unit_cost: i64,
    vendor_total: i64,
) -> bool {
    // Exercise 20
    state == "confirmed" && qty == received && unit_cost > 0 && vendor_total > 0
}
