#[cfg(test)]
mod chapter_tests;
mod cycle;
mod design;
mod evaluate;
mod intake;
mod recovery;
mod sales;
mod shop;

use rusqlite::Connection;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Barrier};
use std::thread;
use tempfile::TempDir;

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;

fn fresh(root: &Path, name: &str) -> Result<(PathBuf, Connection)> {
    let p = root.join(format!("{name}.sqlite"));
    let db = shop::open(&p)?;
    db.execute_batch(include_str!("../schema.sql"))?;
    Ok((p, db))
}
async fn day(root: &Path) -> Result<()> {
    let (_, mut db) = fresh(root, "day")?;
    intake::demonstrate().await?;
    // Three independently accepted quotes. Six available units in total.
    for (id, q) in [("ORD-A", 3), ("ORD-B", 2), ("ORD-C", 1)] {
        let suffix = id.strip_prefix("ORD-").unwrap();
        let quote = format!("Q-{suffix}");
        let enquiry = format!("ENQ-{suffix}");
        let request = format!("Please quote {q} SEAL-6 units.");
        let disposition = intake::route(&enquiry, &request, "exact", true).await?;
        sales::offer(&db, &quote, &enquiry, q, 1, &disposition)?;
        println!("{enquiry} -> {disposition}: {quote}, quantity={q}");
        sales::honor(&mut db, id, &quote, &format!("signed/{suffix}"), 2)?;
        sales::honor(&mut db, id, &quote, &format!("signed/{suffix}"), 9)?;
        shop::pay(&mut db, id)?;
        shop::pay(&mut db, id)?;
    }
    assert!(shop::reserve(&mut db, "ORD-A", 2, 1200).is_err());
    shop::deliver(&mut db, "ORD-A", "carrier/101")?;
    shop::deliver(&mut db, "ORD-A", "carrier/101")?;
    shop::deliver(&mut db, "ORD-B", "carrier/102")?;
    shop::refund(&mut db, "ORD-B", "inspection/22")?;
    shop::refund(&mut db, "ORD-B", "inspection/22")?;
    assert_eq!(shop::close(&db)?.unowned, 1);
    shop::assign(&db, "ORD-C", "Mara at fulfilment", "next business day at 09:00")?;
    for (id, receipt, cents) in
        [("ORD-A", "B/1", 3600), ("ORD-B", "B/2", 2400), ("ORD-B", "B/3", -2400)]
    {
        shop::bank(&db, id, receipt, cents)?;
    }
    // A fulfilment event triggers replenishment under a standing narrow mandate.
    let supplier_file = root.join("day-supplier.sqlite");
    let mut supplier = shop::open(&supplier_file)?;
    supplier.execute_batch(include_str!("../partner.sql"))?;
    recovery::intent(&db, "PO-301", "SEAL-6", 6)?;
    db.execute("INSERT INTO replenishments VALUES('PO-301','ORD-A')", [])?;
    recovery::accept(&mut supplier, "PO-301", "SEAL-6", 6)?;
    drop(supplier);
    assert!(recovery::reconcile(&db, &shop::open(&supplier_file)?, "PO-301")?);
    let trace:i64=db.query_row("SELECT count(*) FROM sale_source AS s JOIN replenishments AS r ON r.cause_order=s.order_id JOIN supplier_intents AS i ON i.op=r.op WHERE i.state='confirmed'",[],|r|r.get(0))?;
    assert_eq!(trace, 1);
    let first = shop::close(&db)?;
    assert_eq!(first.cash_delta, 1200);
    assert!(!first.can_close());
    println!("first close: 1200 cents unmatched; open");
    shop::bank(&db, "ORD-C", "B/4", 1200)?;
    let end = shop::close(&db)?;
    assert!(end.can_close());
    assert_eq!((end.fulfilled, end.refunded, end.owned), (1, 1, 1));
    let stock: (i64, i64) =
        db.query_row("SELECT on_hand,reserved FROM stock", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
    assert_eq!(stock, (7, 5));
    println!(
        "accepted close: 1 fulfilled, 1 refunded, 1 owned exception; bank 4800 cents; stock on hand 7, reserved 5"
    );
    Ok(())
}
fn race(root: &Path) -> Result<()> {
    let (p, db) = fresh(root, "race")?;
    drop(db);
    let barrier = Arc::new(Barrier::new(2));
    let handles: Vec<_> = ["R-A", "R-B"]
        .into_iter()
        .map(|id| {
            let path = p.clone();
            let b = barrier.clone();
            thread::spawn(move || -> Result<bool> {
                let mut db = shop::open(&path)?;
                b.wait();
                shop::reserve(&mut db, id, 6, 1200)
            })
        })
        .collect();
    let mut satisfied = 0;
    for h in handles {
        satisfied += i32::from(h.join().map_err(|_| "Worker failed")??);
    }
    assert_eq!(satisfied, 1);
    println!("race: two connections request the last six units; one accepted");
    Ok(())
}
fn recovery(root: &Path) -> Result<()> {
    let (p, db) = fresh(root, "recovery")?;
    let partner_path = root.join("supplier.sqlite");
    let mut partner = shop::open(&partner_path)?;
    partner.execute_batch(include_str!("../partner.sql"))?;
    let key = "PO-301";
    recovery::intent(&db, key, "SEAL-6", 6)?;
    recovery::accept(&mut partner, key, "SEAL-6", 6)?;
    // Supplier has committed. Merchant process loses its acknowledgement and connections.
    drop(db);
    drop(partner);
    let db = shop::open(&p)?;
    let mut partner = shop::open(&partner_path)?;
    assert!(recovery::reconcile(&db, &partner, key)?);
    recovery::accept(&mut partner, key, "SEAL-6", 6)?;
    assert!(recovery::accept(&mut partner, key, "SEAL-6", 5).is_err());
    let count: i64 = partner.query_row("SELECT count(*) FROM accepted", [], |r| r.get(0))?;
    assert_eq!(count, 1);
    recovery::intent(&db, "PO-302", "SEAL-6", 2)?;
    assert!(!recovery::reconcile(&db, &partner, "PO-302")?);
    let old = recovery::lease(&db, "claim", "W1", 10)?.ok_or("missing first lease")?;
    assert!(recovery::lease(&db, "claim", "W2", 11)?.is_none());
    let new = recovery::lease(&db, "claim", "W2", 14)?.ok_or("missing second lease")?;
    assert!(!recovery::finish(&db, "claim", "W1", old, 14, "late")?);
    assert!(recovery::finish(&db, "claim", "W2", new, 15, "verified")?);
    println!(
        "recovery: one external acceptance; missing record stays unknown; stale epoch rejected"
    );
    Ok(())
}
#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let cmd = args.first().and_then(|x| x.to_str()).unwrap_or("all");
    if args.len() > 2 {
        return Err(
            "Usage: spares-desk [day|cycle|race|recovery|release|harness|design|design-live|all] [new-output-directory]"
                .into(),
        );
    }
    if cmd == "design-live" {
        #[cfg(not(feature = "live-gemini"))]
        return Err("Enable the live-gemini feature to run design-live".into());
        #[cfg(feature = "live-gemini")]
        for name in ["ADK_DESIGN_MODEL", "GOOGLE_API_KEY"] {
            if std::env::var(name).map_or(true, |value| value.trim().is_empty()) {
                return Err(format!("Set {name} before running design-live").into());
            }
        }
    }
    let tmp;
    let root = if let Some(dir) = args.get(1) {
        let path = Path::new(dir);
        std::fs::create_dir(path).map_err(|e| format!("Use a new output directory: {e}"))?;
        path
    } else {
        tmp = TempDir::new()?;
        tmp.path()
    };
    match cmd {
        "cycle" => cycle::next_morning(root).await?,
        "day" => day(root).await?,
        "design" => design::run(root, false).await?,
        "design-live" => {
            if let Err(error) = design::run(root, true).await {
                if args.get(1).is_some() {
                    // Only remove the new directory if the failed run left it empty.
                    let _ = std::fs::remove_dir(root);
                }
                return Err(error);
            }
        }
        "race" => race(root)?,
        "recovery" => recovery(root)?,
        "release" => evaluate::release(),
        "harness" => {
            recovery(root)?;
            evaluate::evidence_board();
        }
        "all" => {
            day(root).await?;
            cycle::next_morning(root).await?;
            design::run(root, false).await?;
            race(root)?;
            recovery(root)?;
            evaluate::evidence_board();
            evaluate::release();
        }
        _ => {
            return Err(
                "Choose day, cycle, race, recovery, release, harness, design, design-live, or all"
                    .into(),
            );
        }
    }
    Ok(())
}
