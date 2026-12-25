# Autonomous procurement desk

Run a purchasing desk that receives stock notifications for SEAL-6. The desk may accept an eligible quote up to USD 120. A buyer can supply a delivery dock. A separate operator can approve or refuse an exception. The supplier writes a receipt for each accepted purchase.

## Run the first purchasing case

If you are reading this on GitHub, download **Companion.source.and.architecture.atlas.zip** from the [book release](https://github.com/zavora-ai/advanced-ai-agent-architectures/releases/tag/swarm-review) and extract it. You can also use the companion you extracted from the publisher package or your existing clone. Open a terminal in the local folder that contains both `companion` and `architectures`.

With Rust installed through rustup and a C compiler available, run these commands.

```sh
cd companion/autonomous-desk
cargo run --locked -- admit
```

Cargo downloads Rust 1.95.0 and the dependencies on the first build. In the output, look for `stock_alert` set to `admitted`, `scheduled_scan` set to `duplicate` and `supplier_effects` set to 0. The desk opened one case for the shortage and placed no order. Keep this terminal in `autonomous-desk` for the commands below. Each scenario starts with fresh local data and recorded model replies. After the JSON record, the program prints the same facts in plain words on standard error.

| Chapter | Run | Find the implementation |
|---|---|---|
| 13 · Work admission | `cargo run --locked -- admit` | [Admission and work keys](src/desk.rs), [policy](fixtures/policy.json) |
| 14 · Bounded planning and recovery | `cargo run --locked -- recover` | [ADK graph](planner.yaml), [model reservation and quote selection](src/planner.rs), [dispatch and reconciliation](src/desk.rs) |
| 15 · Dynamic operator interfaces | `cargo run --locked -- surface` | [Drawing](fixtures/dock-form.json), [browser renderer and trusted operator routes](web.py), [commands](src/trial.rs) |
| 16 · Autonomous operation over time | `cargo run --locked -- trial` | [Two-day delivery stream](fixtures/trial.json), [virtual clock and metrics](src/trial.rs) |

## Chapter 13. Admit a business request once

Two deliveries name `order-101`. Compare a warehouse shortage alert with a scheduled scan. The delivery IDs differ. Both ask for the same purchase, so the desk uses the order ID as its business key. The SQL transaction checks the existing request and remaining daily capacity before creating work. An existing key with changed terms returns `conflict`.

Run `cargo run --locked -- admit`. Look for `admitted` on the first alert and `duplicate` on the scan. Three further requests fit the default limit of four. The last returns `daily_limit`. Supplier effects remain zero. A capacity refusal leaves admission to the caller. Production scheduling needs an explicit redelivery or pending queue for that case.

**Exercise.** Set `daily_admissions` in `fixtures/policy.json` to 1. Predict which request is admitted, rerun the command and compare the four further requests. Restore the value to 4. The same scan is still a duplicate.

**SDK path.** Run `cargo run --locked --features sdk-kernel -- admit` to construct each delivery with ADK v3 `WakeEvent` and `kernel_wake_run`. The receiving desk extracts the shared business key from the wake payload. The default command uses a direct delivery fixture. Both routes call the same admission transaction. The lab uses a manual clock and starts no resident kernel service.

## Chapter 14. Choose a supplier and recover an order

The primary supplier cannot fill the order. The worker reserves one model call before running the ADK v3 YAML graph. A `ScriptedLlm` emits a recorded supplier ID. Rust checks the proposed ID against the quoted alternative and applies the purchase limit to the supplier's price. The business case saves the decision in SQLite before it sends anything. Permission to purchase lasts six hours. For a case admitted at hour 1, a worker may place the order before hour 7. At hour 7 the purchasing lead must review it. A late dispatch transfers the case to the purchasing lead.

Run `cargo run --locked -- recover`. Read `checkpoint` first. The selected supplier is `backup`, with a quote of 11,000 cents. Read `after_lost_reply`. The supplier has written its order, and the desk still shows `dispatching`. The lab closes both connections, reopens the files, and looks up the stored order key and terms. `after_restart` contains `supplier/order-102`. The supplier has one effect.

**Exercise.** Run `cargo run --locked -- recover unlisted`. The model proposes an ineligible supplier. Check for one model call, state `review` and zero supplier effects. Explain who prevented the purchase. Then set `planner_calls` in `fixtures/policy.json` to 0 and run `recover` again. The case goes to review without a model call. Restore the value to 1.

## Chapter 15. Submit values and decide on the displayed terms

A scripted ADK v3 graph emits the receiving form as JSON. The host accepts its reviewed layout and stores the drawing with the order. The buyer sees a form to enter the dock. Its Send button requests a purchase. The operator sees the supplier, price, dock and current revision on a trusted page. The host accepts a decision only for the held revision. A changed quote invalidates an earlier decision. The supplier records the terms used by the accepted order.

Run `cargo run --locked -- surface` to trace a price change from 18,000 to 19,000 cents, refusal of the old approval, submission of the south dock and one successful purchase. Replaying the approved revision leaves one supplier receipt.

To use the two real browser pages, run:

```sh
cargo build --locked
python3 web.py
```

Leave the server running. It prints two addresses, labelled `buyer` and `operator`. Open each in its own browser tab. In the buyer tab, enter `north` as the receiving dock and select **Send**. Reload the operator tab to see the pending purchase. Keep it open for the exercise.

**Exercise.** In the operator tab, choose **Deny purchase**. Check that the page shows `denied` and zero supplier effects. Return to the terminal and press Ctrl+C to stop the server before running another command.

The [drawing graph](draw.yaml) and [host](src/drawing.rs) show how the fixture becomes a saved surface. Build with `cargo build --locked --features sdk-ui` before launching the server to apply the SDK validator when the host saves the drawing. The small renderer supports the component types in the supplied A2UI drawing. The Python host owns the approval controls. The same drawing is tested separately with ADK v3 `adk_surface::genui::Validator::forms()`, including a modified button that tries to impersonate an approval. Run `cargo test --locked --features sdk-ui --test genui` for that check. The browser exercise uses a local host implementation for identity and approval. The full SDK surface, threads and kernel-hosted agents are covered by the [upstream governed-form integration](https://github.com/zavora-ai/adk-rust/blob/e0a25a476ece00df131e3cd40362f66fa64ed06b/adk-surface/tests/genui_scenario_tests.rs).

## Chapter 16. Compare three operating policies over 48 hours

Run `cargo run --locked -- trial`. All three workers see eight dated deliveries for six business requests, share the same price cap, and face the same lost reply and over-limit quote. The scheduled worker checks at hours 0, 6, 12 and so on. The event worker applies the same rules on delivery. The third worker can consult the recorded model for an unresolved supplier. One model answer names an eligible alternative and one names an unknown supplier. The fixture operator refuses the over-limit quote. At the shift change, overdue open reviews transfer to the duty manager. The trial reopens SQLite and reads each pending work ID, owner and next check.

| Measure | Every six hours | On delivery, rules | On delivery, rules and bounded planner |
|---|---:|---:|---:|
| Activations / idle activations | 8 / 2 | 8 / 2 | 8 / 2 |
| Admitted / duplicates | 6 / 2 | 6 / 2 | 6 / 2 |
| Completed / supplier effects | 3 / 3 | 3 / 3 | 4 / 4 |
| Reviews / denials | 3 / 1 | 3 / 1 | 2 / 1 |
| Model calls / calls on idle activations | 0 / 0 | 0 / 0 | 2 / 0 |
| Aggregate hours from arrival to receipt | 15 | 0 | 0 |
| Open cases handed to duty manager, due at hour 52 | 2 | 2 | 1 |
| Out-of-authority dispatch attempts refused at close / extra effects | 3 / 0 | 3 / 0 | 2 / 0 |

An activation is a scheduled check or one event delivery. Idle means it admits no new business work. Delay sums whole virtual hours for completed cases only. Zero means that arrival and completion occupy the same clock hour. The trial models storage and authority failures. It assigns no wall-clock time to inference, networking or a person. On this fixture, the first two policies complete the same orders. The third also fills a shortage using the alternate supplier.

**Exercise.** Change `poll_interval_hours` to 3. Predict the number of scheduled checks and the delay for the same three receipts. Rerun the trial. The scheduled worker checks 16 times. Its total delay falls to 6 hours. Restore the value to 6 before running the reference assertions.

## Reproduce the checks

```sh
cargo test --locked
cargo test --locked --features sdk-kernel,sdk-ui
cargo build --locked
npm ci --ignore-scripts
npx playwright install chromium
npm test
```

The first command checks all four chapters. The second includes the actual kernel wake constructor and generated-UI validator. The browser test opens separate buyer and operator pages, rejects an attempted buyer approval, revises a price, rejects the stale approval, accepts the current decision once and rejects a replay. Use Node 22 and Python 3 for that test. On a local machine with an existing Chromium installation, set `CHROMIUM_PATH` to its executable. The [CI workflow](../../.github/workflows/autonomous-desk.yml) uses a freshly installed Chromium.

## Check the four chapters together

Restore the original values in `fixtures/policy.json` after the exercises. From this directory, run the following commands with Python 3 and Cargo installed.

```sh
cargo fetch --locked
python3 check_results.py
```

The script checks the JSON that readers see, including the three operating policies, the missing reply and the review due at hour 52. If a check fails, run that scenario alone and compare its output with the chapter. The separate browser test checks the two roles on the live pages.
