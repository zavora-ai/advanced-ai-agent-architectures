use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use std::{error::Error, path::Path};

pub type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Clone, Deserialize)]
pub struct Policy {
    pub daily_admissions: i64,
    pub max_price_cents: i64,
    pub planner_calls: i64,
    pub poll_interval_hours: u32,
}

impl Policy {
    pub fn load() -> Result<Self> {
        let policy: Self = serde_json::from_str(include_str!("../fixtures/policy.json"))?;
        if policy.daily_admissions < 0
            || policy.planner_calls < 0
            || policy.poll_interval_hours == 0
        {
            return Err("Use nonnegative budgets and a positive polling interval".into());
        }
        Ok(policy)
    }
}

pub struct Desk {
    pub db: Connection,
    pub supplier: Connection,
}

#[derive(Debug, Serialize)]
pub struct View {
    pub work: String,
    pub state: String,
    pub version: i64,
    pub vendor: String,
    pub price_cents: i64,
    pub dock: String,
    pub model_calls: i64,
    pub receipt: Option<String>,
}

impl Desk {
    pub fn open(dir: &Path) -> Result<Self> {
        let db = Connection::open(dir.join("desk.sqlite"))?;
        let supplier = Connection::open(dir.join("supplier.sqlite"))?;
        db.execute_batch(include_str!("../schema.sql"))?;
        supplier.execute_batch("CREATE TABLE IF NOT EXISTS orders(work TEXT PRIMARY KEY, vendor TEXT NOT NULL, cents INTEGER NOT NULL, dock TEXT NOT NULL, receipt TEXT NOT NULL UNIQUE)")?;
        Ok(Self { db, supplier })
    }

    // A source event ID identifies a delivery. A business work key identifies the purchase.
    pub fn admit(
        &mut self,
        work: &str,
        kind: &str,
        hour: u32,
        policy: &Policy,
    ) -> Result<&'static str> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let old: Option<String> = tx
            .query_row("SELECT kind FROM work WHERE id=?", [work], |r| r.get(0))
            .optional()?;
        if let Some(old) = old {
            return Ok(if old == kind { "duplicate" } else { "conflict" });
        }
        let count: i64 =
            tx.query_row("SELECT count(*) FROM work WHERE day=?", [hour / 24], |r| {
                r.get(0)
            })?;
        if count >= policy.daily_admissions {
            return Ok("daily_limit");
        }
        tx.execute(
            "INSERT INTO work(id,kind,day,admitted_hour,expires_hour) VALUES(?,?,?,?,?)",
            params![work, kind, hour / 24, hour, hour + 6],
        )?;
        tx.commit()?;
        Ok("admitted")
    }

    pub fn view(&self, id: &str) -> Result<View> {
        Ok(self.db.query_row(
            "SELECT id,state,version,vendor,cents,dock,calls,receipt FROM work WHERE id=?",
            [id],
            |r| {
                Ok(View {
                    work: r.get(0)?,
                    state: r.get(1)?,
                    version: r.get(2)?,
                    vendor: r.get(3)?,
                    price_cents: r.get(4)?,
                    dock: r.get(5)?,
                    model_calls: r.get(6)?,
                    receipt: r.get(7)?,
                })
            },
        )?)
    }

    pub fn prepare(&self, work: &str, vendor: &str, cents: i64, policy: &Policy) -> Result<()> {
        if !matches!(vendor, "primary" | "backup") || cents <= 0 {
            return Err("No eligible quote".into());
        }
        let state = if cents <= policy.max_price_cents {
            "ready"
        } else {
            "form"
        };
        let changed = self.db.execute(
            "UPDATE work SET state=?,vendor=?,cents=?,version=version+1 WHERE id=? AND state='new'",
            params![state, vendor, cents, work],
        )?;
        if changed != 1 {
            return Err("Quote cannot replace an existing decision".into());
        }
        Ok(())
    }

    pub fn hold(&self, work: &str) -> Result<()> {
        self.db.execute(
            "UPDATE work SET state='review',owner='purchasing-lead',next_check_hour=admitted_hour+4 WHERE id=? AND state='new'",
            [work],
        )?;
        Ok(())
    }

    pub fn revise_form(&self, work: &str, version: i64, cents: i64) -> Result<bool> {
        if cents <= 0 {
            return Err("Quote must be positive".into());
        }
        Ok(self.db.execute("UPDATE work SET state='form',cents=?,dock='',version=version+1 WHERE id=? AND version=? AND state IN ('form','held')",params![cents,work,version])?==1)
    }

    pub fn submit(&self, work: &str, version: i64, dock: &str) -> Result<bool> {
        if !matches!(dock, "north" | "south") {
            return Err("Use north or south for the receiving dock".into());
        }
        Ok(self.db.execute("UPDATE work SET state='held',dock=?,version=version+1 WHERE id=? AND version=? AND state='form'",params![dock,work,version])?==1)
    }

    // Called by the trusted operator endpoint. Revision binds the displayed terms to this decision.
    pub fn decide(&self, work: &str, version: i64, allow: bool) -> Result<bool> {
        let state = if allow { "ready" } else { "denied" };
        Ok(self.db.execute(
            "UPDATE work SET state=?,version=version+1 WHERE id=? AND state='held' AND version=?",
            params![state, work, version],
        )? == 1)
    }

    pub fn dispatch(&self, work: &str, hour: u32, lose_reply: bool) -> Result<()> {
        let expired=self.db.execute("UPDATE work SET state='review',owner='purchasing-lead',next_check_hour=?+4 WHERE id=? AND state='ready' AND expires_hour<=?",params![hour,work,hour])?;
        if expired == 1 {
            return Err("Purchase authority expired; review the quote".into());
        }
        let changed = self.db.execute(
            "UPDATE work SET state='dispatching' WHERE id=? AND state='ready' AND expires_hour>?",
            params![work, hour],
        )?;
        if changed != 1 {
            return Err("Only a ready order may be dispatched".into());
        }
        let v = self.view(work)?;
        self.supplier.execute(
            "INSERT INTO orders VALUES(?,?,?,?,?) ON CONFLICT(work) DO NOTHING",
            params![
                work,
                v.vendor,
                v.price_cents,
                v.dock,
                format!("supplier/{work}")
            ],
        )?;
        if !lose_reply {
            self.reconcile(work)?;
        }
        Ok(())
    }

    pub fn reconcile(&self, work: &str) -> Result<bool> {
        let v = self.view(work)?;
        let record: Option<(String, i64, String, String)> = self
            .supplier
            .query_row(
                "SELECT vendor,cents,dock,receipt FROM orders WHERE work=?",
                [work],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;
        if let Some((vendor, cents, dock, receipt)) = record {
            if (vendor, cents, dock) != (v.vendor, v.price_cents, v.dock) {
                return Err("Supplier terms disagree with saved intent".into());
            }
            self.db.execute(
                "UPDATE work SET state='complete',receipt=? WHERE id=? AND state='dispatching'",
                params![receipt, work],
            )?;
        }
        Ok(self.view(work)?.state == "complete")
    }

    pub fn effects(&self) -> Result<i64> {
        Ok(self
            .supplier
            .query_row("SELECT count(*) FROM orders", [], |r| r.get(0))?)
    }
}
