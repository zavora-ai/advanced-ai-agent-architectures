PRAGMA foreign_keys = ON;
PRAGMA journal_mode = WAL;
CREATE TABLE IF NOT EXISTS stock (
  sku TEXT PRIMARY KEY, on_hand INTEGER NOT NULL CHECK(on_hand>=0),
  reserved INTEGER NOT NULL CHECK(reserved BETWEEN 0 AND on_hand)
);
INSERT OR IGNORE INTO stock VALUES('SEAL-6',10,4);
CREATE TABLE IF NOT EXISTS orders (
  id TEXT PRIMARY KEY, sku TEXT REFERENCES stock, qty INTEGER CHECK(qty>0),
  unit_price INTEGER CHECK(unit_price>0), state TEXT NOT NULL
    CHECK(state IN ('reserved','paid','fulfilled','refunded','exception')),
  owner TEXT, due TEXT
);
CREATE TABLE IF NOT EXISTS events (
  seq INTEGER PRIMARY KEY, order_id TEXT NOT NULL, event TEXT NOT NULL,
  evidence TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS movements (
  id TEXT PRIMARY KEY, order_id TEXT REFERENCES orders, units INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS journals (
  id TEXT PRIMARY KEY, order_id TEXT REFERENCES orders,
  debit_account TEXT NOT NULL, credit_account TEXT NOT NULL,
  cents INTEGER NOT NULL CHECK(cents>0), CHECK(debit_account<>credit_account)
);
CREATE TABLE IF NOT EXISTS bank_feed (
  receipt TEXT PRIMARY KEY, order_id TEXT REFERENCES orders,
  cents INTEGER NOT NULL CHECK(cents<>0)
);
CREATE TABLE IF NOT EXISTS supplier_intents (
  op TEXT PRIMARY KEY, sku TEXT NOT NULL, qty INTEGER NOT NULL CHECK(qty>0),
  state TEXT CHECK(state IN ('pending','confirmed','unknown','disputed')),
  receipt TEXT
);
CREATE TABLE IF NOT EXISTS work (
  id TEXT PRIMARY KEY, holder TEXT, epoch INTEGER NOT NULL DEFAULT 0,
  expires INTEGER NOT NULL DEFAULT 0, receipt TEXT
);
CREATE TABLE IF NOT EXISTS offers (
    sku TEXT PRIMARY KEY, revision TEXT NOT NULL, price INTEGER NOT NULL CHECK(price>0)
);
INSERT OR IGNORE INTO offers VALUES('SEAL-6','catalogue-R1',1200);
CREATE TABLE IF NOT EXISTS quotes (
    id TEXT PRIMARY KEY, enquiry TEXT NOT NULL UNIQUE, sku TEXT NOT NULL REFERENCES offers,
    qty INTEGER NOT NULL CHECK(qty>0), cents_each INTEGER NOT NULL,
    version TEXT NOT NULL, valid_until INTEGER NOT NULL, acceptance TEXT UNIQUE
);
CREATE TABLE IF NOT EXISTS sale_source (
    order_id TEXT PRIMARY KEY REFERENCES orders, quote_id TEXT NOT NULL UNIQUE REFERENCES quotes
);
CREATE TABLE IF NOT EXISTS replenishments (
    op TEXT PRIMARY KEY REFERENCES supplier_intents, cause_order TEXT NOT NULL REFERENCES orders
);

