use crate::Result;
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use std::path::Path;
use std::time::Duration;

pub fn open(path: &Path) -> Result<Connection> {
    let db = Connection::open(path)?;
    db.busy_timeout(Duration::from_secs(5))?;
    db.pragma_update(None, "foreign_keys", true)?;
    Ok(db)
}

fn record(tx: &Transaction<'_>, id: &str, action: &str, proof: &str) -> Result<()> {
    tx.execute(
        "INSERT INTO events(order_id,event,evidence) VALUES(?,?,?)",
        params![id, action, proof],
    )?;
    Ok(())
}

/// Same order identifier and payload is a replay. A changed payload is a conflict.
pub fn reserve(db: &mut Connection, id: &str, qty: i64, price: i64) -> Result<bool> {
    if qty <= 0 || price <= 0 || qty.checked_mul(price).is_none() {
        return Err("Invalid order quantity or price".into());
    }
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let existing: Option<(i64, i64)> = tx
        .query_row("SELECT qty, unit_price FROM orders WHERE id=?", [id], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()?;
    if let Some(old) = existing {
        if old != (qty, price) {
            return Err("Order identifier carries a different payload".into());
        }
        return Ok(true);
    }
    let changed = tx.execute(
        "UPDATE stock SET reserved=reserved+? WHERE sku='SEAL-6' AND on_hand-reserved>=?",
        params![qty, qty],
    )?;
    if changed == 0 {
        return Ok(false);
    }
    tx.execute(
        "INSERT INTO orders(id,sku,qty,unit_price,state) VALUES(?,'SEAL-6',?,?,'reserved')",
        params![id, qty, price],
    )?;
    record(&tx, id, "reserved", "SEAL-6")?;
    tx.commit()?;
    Ok(true)
}

fn journal(
    tx: &Transaction<'_>,
    id: &str,
    event: &str,
    dr: &str,
    cr: &str,
    cents: i64,
) -> Result<()> {
    tx.execute(
        "INSERT INTO journals VALUES (?,?,?,?,?)",
        params![format!("{event}:{id}"), id, dr, cr, cents],
    )?;
    Ok(())
}

pub fn pay(db: &mut Connection, id: &str) -> Result<()> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let (state, total): (String, i64) =
        tx.query_row("SELECT state,qty*unit_price FROM orders WHERE id=?", [id], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
    let paid: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM journals WHERE id=?)",
        [format!("payment:{id}")],
        |r| r.get(0),
    )?;
    if paid {
        return Ok(());
    }
    if state != "reserved" {
        return Err("Payment requires a reservation".into());
    }
    journal(&tx, id, "payment", "cash", "customer_advances", total)?;
    tx.execute("UPDATE orders SET state='paid' WHERE id=?", [id])?;
    record(&tx, id, "paid", "simulated checkout capture")?;
    tx.commit()?;
    Ok(())
}

/// A simulated independent bank feed, imported separately from the merchant journal.
pub fn bank(db: &Connection, id: &str, receipt: &str, cents: i64) -> Result<()> {
    let old: Option<(String, i64)> = db
        .query_row("SELECT order_id,cents FROM bank_feed WHERE receipt=?", [receipt], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()?;
    if let Some((order, amount)) = old {
        if order != id || amount != cents {
            return Err("Bank receipt payload conflict".into());
        }
        return Ok(());
    }
    db.execute("INSERT INTO bank_feed VALUES(?,?,?)", params![receipt, id, cents])?;
    Ok(())
}

/// Only the delivery adapter calls this handler with its durable carrier receipt.
pub fn deliver(db: &mut Connection, id: &str, receipt: &str) -> Result<()> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let (state, qty, total): (String, i64, i64) =
        tx.query_row("SELECT state,qty,qty*unit_price FROM orders WHERE id=?", [id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?;
    if state == "fulfilled" || state == "refunded" {
        let original: String = tx.query_row(
            "SELECT evidence FROM events WHERE order_id=? AND event='delivered'",
            [id],
            |r| r.get(0),
        )?;
        if original != receipt {
            return Err("Delivery receipt conflicts with recorded delivery".into());
        }
        return Ok(());
    }
    if !matches!(state.as_str(), "paid" | "exception") || receipt.is_empty() {
        return Err("Delivery requires capture and a carrier receipt".into());
    }
    let n=tx.execute("UPDATE stock SET on_hand=on_hand-?, reserved=reserved-? WHERE sku='SEAL-6' AND reserved>=?",
        params![qty,qty,qty])?;
    if n != 1 {
        return Err("Reserved inventory is unavailable".into());
    }
    tx.execute("INSERT INTO movements VALUES(?,?,?)", params![format!("ship:{id}"), id, -qty])?;
    journal(&tx, id, "delivery", "customer_advances", "sales", total)?;
    journal(&tx, id, "cost", "cost_of_goods", "inventory", qty * 700)?;
    tx.execute("UPDATE orders SET state='fulfilled',owner=NULL,due=NULL WHERE id=?", [id])?;
    record(&tx, id, "delivered", receipt)?;
    tx.commit()?;
    Ok(())
}

/// The teaching policy accepts only a full inspected, resalable return.
pub fn refund(db: &mut Connection, id: &str, inspection: &str) -> Result<()> {
    if inspection.is_empty() {
        return Err("A return inspection is required".into());
    }
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let (state, qty, total): (String, i64, i64) =
        tx.query_row("SELECT state,qty,qty*unit_price FROM orders WHERE id=?", [id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?;
    if state == "refunded" {
        let prior: String = tx.query_row(
            "SELECT evidence FROM events WHERE order_id=? AND event='refunded'",
            [id],
            |r| r.get(0),
        )?;
        if prior != inspection {
            return Err("Return inspection conflicts with recorded refund".into());
        }
        return Ok(());
    }
    if state != "fulfilled" || total > 5000 {
        return Err("Return requires commercial owner review".into());
    }
    journal(&tx, id, "refund", "sales_returns", "cash", total)?;
    journal(&tx, id, "restock", "inventory", "cost_of_goods", qty * 700)?;
    tx.execute("UPDATE stock SET on_hand=on_hand+? WHERE sku='SEAL-6'", [qty])?;
    tx.execute("INSERT INTO movements VALUES(?,?,?)", params![format!("return:{id}"), id, qty])?;
    tx.execute("UPDATE orders SET state='refunded' WHERE id=?", [id])?;
    record(&tx, id, "refunded", inspection)?;
    tx.commit()?;
    Ok(())
}

pub fn assign(db: &Connection, id: &str, owner: &str, due: &str) -> Result<()> {
    if owner.trim().is_empty() || due.trim().is_empty() {
        return Err("Owner and date required".into());
    }
    if db.execute("UPDATE orders SET state='exception',owner=?,due=? WHERE id=? AND state IN ('paid','exception')",
        params![owner,due,id])?!=1{return Err("Only an undelivered paid sale can be assigned".into());}
    Ok(())
}

#[derive(Debug)]
pub struct Close {
    pub unowned: i64,
    pub cash_delta: i64,
    pub mismatched_orders: i64,
    pub fulfilled: i64,
    pub refunded: i64,
    pub owned: i64,
}
impl Close {
    pub fn can_close(&self) -> bool {
        self.unowned == 0 && self.cash_delta == 0 && self.mismatched_orders == 0
    }
}

pub fn close(db: &Connection) -> Result<Close> {
    let (unowned,fulfilled,refunded,owned)=db.query_row(
        "SELECT count(*) FILTER(WHERE state='paid' OR (state='exception' AND (owner IS NULL OR due IS NULL))),
         count(*) FILTER(WHERE state='fulfilled'),count(*) FILTER(WHERE state='refunded'),
         count(*) FILTER(WHERE state='exception' AND owner IS NOT NULL AND due IS NOT NULL) FROM orders",[],
        |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?;
    let (cash_delta,mismatched_orders)=db.query_row(
        "WITH balances AS (
           SELECT o.id, COALESCE((SELECT SUM(CASE WHEN debit_account='cash' THEN cents
               WHEN credit_account='cash' THEN -cents ELSE 0 END) FROM journals WHERE order_id=o.id),0)
               -COALESCE((SELECT SUM(cents) FROM bank_feed WHERE order_id=o.id),0) AS delta FROM orders o)
         SELECT COALESCE(SUM(delta),0),count(*) FILTER(WHERE delta<>0) FROM balances",[],
         |r|Ok((r.get(0)?,r.get(1)?)))?;
    Ok(Close { unowned, cash_delta, mismatched_orders, fulfilled, refunded, owned })
}
#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> Result<Connection> {
        let db = Connection::open_in_memory()?;
        db.execute_batch(include_str!("../schema.sql"))?;
        Ok(db)
    }
    #[test]
    fn offsetting_bank_errors_hold_the_close() -> Result<()> {
        let mut c = db()?;
        for id in ["A", "B"] {
            assert!(reserve(&mut c, id, 1, 1200)?);
            pay(&mut c, id)?;
            deliver(&mut c, id, &format!("ship/{id}"))?;
        }
        bank(&c, "A", "feed/1", 1190)?;
        bank(&c, "B", "feed/2", 1210)?;
        let result = close(&c)?;
        assert_eq!((result.cash_delta, result.mismatched_orders), (0, 2));
        assert!(!result.can_close());
        Ok(())
    }
    #[test]
    fn a_disputed_second_receipt_cannot_rewrite_history() -> Result<()> {
        let mut c = db()?;
        reserve(&mut c, "A", 2, 1200)?;
        pay(&mut c, "A")?;
        deliver(&mut c, "A", "C/11")?;
        assert!(deliver(&mut c, "A", "C/22").is_err());
        bank(&c, "A", "B1", 2400)?;
        assert!(bank(&c, "A", "B1", 2401).is_err());
        refund(&mut c, "A", "R1")?;
        assert!(refund(&mut c, "A", "R2").is_err());
        let n: i64 = c.query_row("SELECT count(*) FROM movements", [], |r| r.get(0))?;
        assert_eq!(n, 2);
        Ok(())
    }
    #[test]
    fn uninspected_return_leaves_state_intact() -> Result<()> {
        let mut c = db()?;
        reserve(&mut c, "A", 5, 1200)?;
        pay(&mut c, "A")?;
        deliver(&mut c, "A", "C/1")?;
        assert!(refund(&mut c, "A", "").is_err());
        assert!(refund(&mut c, "A", "inspection/above-limit").is_err());
        assert_eq!(close(&c)?.fulfilled, 1);
        Ok(())
    }
}
