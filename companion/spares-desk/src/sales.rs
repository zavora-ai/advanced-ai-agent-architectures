use crate::{Result, shop};
use rusqlite::{Connection, TransactionBehavior, params};

/// A draft is read-only toward inventory. Catalogue revision and unit price travel together.
pub fn offer(
    db: &Connection,
    quote: &str,
    enquiry: &str,
    qty: i64,
    tick: i64,
    disposition: &str,
) -> Result<()> {
    if disposition != "draft_quote" || qty <= 0 {
        return Err("Clarify the enquiry before quoting".into());
    }
    let (price,rev,free):(i64,String,i64)=db.query_row(
      "SELECT o.price,o.revision,s.on_hand-s.reserved FROM offers o JOIN stock s USING(sku) WHERE o.sku='SEAL-6'",
      [],|r| Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
    if free < qty {
        return Err("Requested quote quantity needs a backorder review".into());
    }
    db.execute(
        "INSERT INTO quotes VALUES(?,?,'SEAL-6',?,?,?,?,NULL)",
        params![quote, enquiry, qty, price, rev, tick + 5],
    )?;
    Ok(())
}

/// Customer acceptance is durable before reservation. A crash in the gap can replay the same acceptance.
pub fn honor(db: &mut Connection, id: &str, quote: &str, receipt: &str, tick: i64) -> Result<()> {
    if receipt.is_empty()
        || id != format!("ORD-{}", quote.strip_prefix("Q-").ok_or("Invalid quote ID")?)
    {
        return Err("Order and quote identity disagree".into());
    }
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let (qty, price, expires, accepted): (i64, i64, i64, Option<String>) = tx.query_row(
        "SELECT qty,cents_each,valid_until,acceptance FROM quotes WHERE id=?",
        [quote],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    match accepted {
        Some(x) if x != receipt => return Err("Conflicting customer acceptance".into()),
        None if tick > expires => return Err("Quote expired before acceptance".into()),
        None => {
            tx.execute("UPDATE quotes SET acceptance=? WHERE id=?", params![receipt, quote])?;
        }
        _ => {}
    }
    tx.commit()?;
    if !shop::reserve(db, id, qty, price)? {
        return Err("Accepted quote still needs a reservation".into());
    }
    db.execute(
        "INSERT INTO sale_source VALUES(?,?) ON CONFLICT(order_id) DO NOTHING",
        params![id, quote],
    )?;
    let actual: String =
        db.query_row("SELECT quote_id FROM sale_source WHERE order_id=?", [id], |r| r.get(0))?;
    if actual != quote {
        return Err("Order already linked to another quote".into());
    }
    Ok(())
}
