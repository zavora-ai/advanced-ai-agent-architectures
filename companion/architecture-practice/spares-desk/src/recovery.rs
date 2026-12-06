use crate::Result;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

pub fn intent(db: &Connection, op: &str, sku: &str, qty: i64) -> Result<()> {
    if qty <= 0 || qty > 12 || sku != "SEAL-6" {
        return Err("Outside teaching purchase mandate".into());
    }
    db.execute(
        "INSERT OR IGNORE INTO supplier_intents VALUES(?,?,?,'pending',NULL)",
        params![op, sku, qty],
    )?;
    let old: (String, i64) =
        db.query_row("SELECT sku,qty FROM supplier_intents WHERE op=?", [op], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
    if old != (sku.into(), qty) {
        return Err("Operation key changed its payload".into());
    }
    Ok(())
}

pub fn accept(partner: &mut Connection, op: &str, sku: &str, qty: i64) -> Result<String> {
    let tx = partner.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let receipt = format!("supplier/{op}");
    tx.execute("INSERT OR IGNORE INTO accepted VALUES(?,?,?,?)", params![op, sku, qty, receipt])?;
    let (old, q, proof): (String, i64, String) =
        tx.query_row("SELECT sku,qty,receipt FROM accepted WHERE op=?", [op], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?;
    // Exercise 12
    if old != sku && q != qty {
        return Err("Supplier rejected conflicting idempotency key".into());
    }
    tx.commit()?;
    Ok(proof)
}

pub fn reconcile(db: &Connection, partner: &Connection, op: &str) -> Result<bool> {
    let (sku, qty): (String, i64) =
        db.query_row("SELECT sku,qty FROM supplier_intents WHERE op=?", [op], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
    let seen: Option<(String, i64, String)> = partner
        .query_row("SELECT sku,qty,receipt FROM accepted WHERE op=?", [op], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .optional()?;
    match seen {
        Some((s, q, proof)) if s == sku && q == qty => {
            db.execute(
                "UPDATE supplier_intents SET state='confirmed',receipt=? WHERE op=?",
                params![proof, op],
            )?;
            Ok(true)
        }
        Some((_, _, proof)) => {
            db.execute(
                "UPDATE supplier_intents SET state='disputed',receipt=? WHERE op=?",
                params![proof, op],
            )?;
            Ok(false)
        }
        None => {
            db.execute(
                "UPDATE supplier_intents SET state='unknown',receipt=NULL WHERE op=?",
                [op],
            )?;
            Ok(false)
        }
    }
}

/// Epoch fences a stale *local* writer. The remote supplier separately enforces operation keys.
pub fn lease(db: &Connection, work: &str, worker: &str, tick: i64) -> Result<Option<i64>> {
    db.execute("INSERT OR IGNORE INTO work(id) VALUES(?)", [work])?;
    Ok(db
        .query_row(
            "UPDATE work SET holder=?1,epoch=epoch+1,expires=?2+3
        WHERE id=?3 AND receipt IS NULL AND expires<=?2 RETURNING epoch",
            params![worker, tick, work],
            |r| r.get(0),
        )
        .optional()?)
}
pub fn finish(
    db: &Connection,
    work: &str,
    worker: &str,
    epoch: i64,
    tick: i64,
    proof: &str,
) -> Result<bool> {
    Ok(db.execute("UPDATE work SET receipt=? WHERE id=? AND holder=? AND epoch=? AND expires>? AND receipt IS NULL",
        params![proof,work,worker,epoch,tick])?==1)
}
