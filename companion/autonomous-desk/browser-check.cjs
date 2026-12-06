// Reads the same pages the reader opens. The server is local and the supplier is synthetic.
const { chromium } = require("playwright");
const { spawn } = require("node:child_process");
const { once } = require("node:events");
const { createInterface } = require("node:readline");
const assert = require("node:assert/strict");

(async () => {
  const server = spawn(process.env.PYTHON || "python3", ["web.py"], { stdio: ["ignore", "pipe", "inherit"] });
  const lines = createInterface({ input: server.stdout });
  let browser;
  try {
    const [line] = await Promise.race([
      once(lines, "line"),
      once(server, "exit").then(([code]) => { throw new Error("Server exited: " + code); })
    ]);
    const urls = JSON.parse(line);
    browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH || undefined });
    const buyer = await browser.newPage();
    const owner = await browser.newPage();
    const other = await browser.newPage();
    await buyer.goto(urls.buyer);
    await buyer.getByLabel("Receiving dock").fill("north");
    await buyer.getByRole("button", { name: "Send" }).click();
    await owner.goto(urls.operator);
    await other.goto(urls.operator);
    const forged = await buyer.request.post(urls.buyer + "/allow", {
      form: { version: "2" }, headers: { Origin: new URL(urls.buyer).origin }
    });
    assert.equal(forged.status(), 403);
    await other.getByLabel("New price in cents").fill("19000");
    await other.getByRole("button", { name: "Revise quoted price" }).click();
    await owner.getByRole("button", { name: "Approve purchase" }).click();
    await owner.getByText(/Stale or already settled decision/).waitFor();
    await owner.getByText(/Supplier effects: 0/).waitFor();
    await buyer.goto(urls.buyer);
    await buyer.getByLabel("Receiving dock").fill("south");
    await buyer.getByRole("button", { name: "Send" }).click();
    await owner.goto(urls.operator);
    await other.goto(urls.operator);
    await owner.getByRole("button", { name: "Approve purchase" }).click();
    await owner.getByText(/Supplier effects: 1 · Receipt: supplier\/order-103/).waitFor();
    await other.getByRole("button", { name: "Approve purchase" }).click();
    await other.getByText(/Stale or already settled decision/).waitFor();
    await other.getByText(/Supplier effects: 1/).waitFor();
    console.log("PASS: buyer cannot approve, stale decision rejected, current decision applied once, replay rejected.");
  } finally {
    if (browser) await browser.close();
    server.kill();
    lines.close();
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
