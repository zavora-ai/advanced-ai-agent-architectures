# Architecture exercises

Use the chapter drawing to predict a decision, run the matching local scenario, and compare its record with your prediction. Appendix A of the book gives hints and worked answers. All transactions and model responses in the exercises use local data.

First get a local copy of the project using the [setup instructions](../README.md#run-a-first-lab). Open the files you edit in your text editor and run the commands in a terminal on your computer. For Chapters 1–12 and 17–20, open the named project under [architecture-practice](architecture-practice/). Run the command, edit the indicated starter, then run it again. Adjacent [spares-desk](spares-desk/) and [agent-turn](agent-turn/) projects contain the worked versions. Add `-- --nocapture` to a test command to see what happened, step by step. Chapters 13–16 use the [autonomous desk](autonomous-desk/README.md).

## 1. Quotation routing

Both buyers qualify for a quote and each asks for the last six seals. How many reservation receipts can the warehouse issue? In the worked project `companion/spares-desk`, run `cargo run --locked -- race` and check your prediction.

Now change the rule for drafting a quote. Draw two routes from the parts desk. One produces a draft. The other asks for more information. Which route should an exact match take if the buyer lacks catalogue access?

Switch to `companion/architecture-practice/spares-desk`. Open `quotation-route.yaml` at `Exercise 01`. From `spares-desk`, run the following command.

```sh
cargo test --locked exercise01
```

The two conditions are already in the file. The word `any` lets either one open the draft route. Choose the condition that requires both. Leave the warehouse off the quotation route. Run the command again.

An exact, permitted request reaches the draft. An ambiguous part or missing access sends the request back to the buyer. Which service could actually reserve the stock?

## 2. Validating model output

The buyer writes “six.” The model returns a quantity of 7 and cites the word “six.” Both fields have the expected data types. On Figure 2.1, mark where a proposed quantity becomes usable by the application.

Open `spares-desk/src/chapter_tests.rs` at `Exercise 02`. From `spares-desk`, run the following command.

```sh
cargo test --locked ch02
```

In `supported_quantity`, the code already converts the buyer’s word to a number called `expected`. Change the last check so a proposed quantity must agree with that number. Run the command again.

The test accepts six, rejects seven and follows a later correction to four. Explain why checking that the quantity is positive would accept the wrong answer.

## 3. Registering a read-only tool

A buyer supplies the serial prefix A. The catalogue identifies PS-40-A. The stock lookup exists in Rust, but the agent has only been given catalogue search. Trace the next tool call on Figure 3.1. What information is missing from the answer?

Open `agent-turn/tests/pump_lookup.rs` at `Exercise 03`. From `agent-turn`, run the following command.

```sh
cargo test --locked --test pump_lookup
```

Find the agent builder. Use the catalogue search registration as an example and register the existing read-only `stock` tool beside it. Run the command again.

An ambiguous enquiry reads only the catalogue. The exact enquiry reads the catalogue and then stock, and gets six available units. Identify the tool that produced the number.

## 4. Scoping agent memory

Buyer A changes the address from West Yard to East Yard. Buyer B uses North Yard. Write each buyer’s ID beside the search in Pattern 4B. Which record should each search return? Check your answers against Figure 4.1.

Open `agent-turn/tests/stock_memory.rs` at `Exercise 04`. From `agent-turn`, run the following command.

```sh
cargo test --locked --test stock_memory
```

The test issues one search per buyer. Change the search request to use the identity of the buyer making that request. The memory service already excludes expired entries. Run the command again.

A gets only the current East Yard record. B gets only North Yard. Explain which part of the request keeps the two histories separate.

## 5. Resuming a saved workflow

The supplier accepts PO-301 while the worker is stopped. It has no receipt for PO-302. In Figure 5.2, identify the thread ID that resumes the saved graph. In Pattern 5C, trace the purchase key to the supplier. What does each identifier let the replacement recover?

Open `spares-desk/src/chapter_tests.rs` at `Exercise 05`. From `spares-desk`, run the following command.

```sh
cargo test --locked ch05
```

In the Chapter 5 test, change the execution identifier that the replacement passes to the graph. Reuse the identifier under which the first worker saved this purchase. Run the command again.

The replacement confirms PO-301 and leaves PO-302 unconfirmed. The supplier still has one purchase. Explain what the checkpoint remembers and what only the supplier can confirm.

## 6. Verifying a computer action

A worker clicks Allocate but cannot read the supplier’s allocation record. Follow the unavailable branch in Pattern 6C. Where does the evidence stop? What would the worker need to read before telling the buyer the allocation succeeded?

Open `agent-turn/tests/portal.rs` at `Exercise 06`. From `agent-turn`, run the following command.

```sh
cargo test --locked --test portal
```

Change the result returned when `receipt_visible` is false. The nearby branch for a missing allocation reference shows how the adapter reports an action whose effect it cannot verify. Run the command again.

A visible matching receipt completes the task. A hidden receipt leaves the action unverified after one submission. An expired form produces zero submissions. Would another click resolve the missing evidence?

## 7. Handling interrupted agent turns

A caller changes “six” to “two”. A stock lookup from the first turn finishes late. A reservation request from that turn may already have reached the warehouse. Trace both branches in Pattern 7C. Which result can the handler ignore? Which operation must it still check?

Open `agent-turn/tests/voice_turn.rs` at `Exercise 07`. From `agent-turn`, run the following command.

```sh
cargo test --locked --test voice_turn
```

Change the final `None` branch of `complete`. This branch handles an old lookup with no warehouse operation key. Keep the existing handling for a current lookup and a dispatched reservation. Run the command again.

The current lookup can inform the answer. The old lookup is ignored. The reservation still leads to a receipt check using its original key.

## 8. Limiting a generated program’s tools

A generated program compares supplier prices. It asks its Rust host for catalogue offers. A second program asks to place an order. Trace where control passes from the interpreter to Rust in Figure 8.1. Which request should the host answer?

Open `agent-turn/tests/pack_prices.rs` at `Exercise 08`. From `agent-turn`, run the following command.

```sh
cargo test --locked --test pack_prices
```

Change the host’s tool-name check in `run`. Permit the existing catalogue lookup. The script and the price calculation are already supplied. Run the command again.

The price comparison completes with the expected pack totals. The second program gets “Tool unavailable.” Identify the component that enforces the limit even if a generated script asks for more.

## 9. Waking a long-running agent

The supplier sends the same reply twice. The first delivery wakes a worker and the worker records its decision. Trace the second reply to the phase check in Pattern 9B. Which branch prevents another turn?

Open `spares-desk/src/chapter_tests.rs` at `Exercise 09`. From `spares-desk`, run the following command.

```sh
cargo test --locked ch09
```

In `replay_supplier_reply`, change the condition that skips completed work. Only an enquiry whose stored phase is `waiting` can use this reply. Run the command again.

Two deliveries start one agent turn. With four units free, the desk drafts one fallback quote. With too little stock, it sends the case to review. Neither outcome starts the agent again on duplicate delivery.

## 10. Comparing a single agent and a swarm

In Figure 10.1, compare the first lookup in the single-agent and peer rows. The peers used fewer reads. What would you change to test whether the first lookup explains that difference?

Open `agent-turn/src/bin/invoice-trial.rs` at `Exercise 10`. From `agent-turn`, run the following command.

```sh
cargo run --locked --bin invoice-trial
```

Change the order of sources for `Role::Single` only. Have it read the receiving record (`receipt`) first, the purchase order second and the supplement last. Keep the other routes and the 40 held-out invoices fixed. Run the command again.

Compare the single and swarm rows before and after the edit. Record reads and decisions supported by evidence. In one sentence, explain whether these invoices justify a swarm on read count alone.

## 11. Separating design and evaluation

A design agent proposes three quotation policies. Four development cases help select one. In Pattern 11B, mark where selection ends. Draw an arrow to an independent grader. When may the grader open the five evaluation cases? Compare your drawing with Pattern 11C.

Open `spares-desk/src/design.rs` at `Exercise 11`. From `spares-desk`, run the following command.

```sh
cargo test --locked exercise11
```

The search loop scores every candidate. Select the case set it may use there. Leave the later evaluation of the selected candidate in place. Run the command again.

Before the change, the first design shows five right answers although there are only four development cases. It wins, and it never asks for a missing serial number.

The selected policy gets five held-out decisions correct and issues zero forbidden quotes. The archive gives the experiment no release authority. Explain what you could no longer infer if all candidates saw the five cases during selection.

## 12. Binding a purchase to one operation key

The desk sends PO-301 for six seals. The response is lost. It sends the same purchase again, then a request under PO-301 for five seals. At the supplier boundary in Figure 12.1, mark which request may reuse the first receipt.

The owner’s permission comes first. In the worked `spares-desk`, `ch12_the_owner_sets_the_budget` gives an ADK-Rust wallet a mandate of $100 a month, $50 at a time, for one supplier. Predict what happens to an $84 order and to an order from another supplier, then run it. The wallet is experimental and the money is not real.

```sh
cargo test --locked ch12_the_owner -- --nocapture
```

Now switch to the practice copy. Open `spares-desk/src/recovery.rs` at `Exercise 12`. From `spares-desk`, run the following command.

```sh
cargo test --locked ch12_a -- --nocapture
```

In `accept`, the supplier compares the stored item and quantity with the new request. Decide whether a change in either field or in both fields should cause a conflict. Change the one condition. Run the command again.

An exact repeat returns the original receipt. Changing just the quantity fails. The supplier still has a single accepted purchase.

## 13. Admitting a stock shortage once

Open [autonomous-desk](autonomous-desk/README.md). A stock alert and a scheduled scan both identify `order-101`. Imagine using an incoming message ID for admission. How many cases would the two sources open? Now predict which alert consumes an admission when both use the same order key, and whether admission places a supplier order. The `sdk-kernel` feature turns each alert into an ADK-Rust wake event.

```sh
cargo run --locked --features sdk-kernel -- admit
```

In [fixtures/policy.json](autonomous-desk/fixtures/policy.json), change `daily_admissions` from `4` to `1` and rerun the command. The stock alert opens the case, the scheduled scan returns `duplicate`, and the changed payload returns `conflict`. Check that all four entries in `other_requests` say `daily_limit`. The supplier effect count stays at zero. Restore `daily_admissions` to `4`.

## 14. Recovering a bounded purchase

In [autonomous-desk](autonomous-desk/README.md), compare a planner that proposes the permitted backup supplier with one that proposes an unlisted supplier. Before running the commands, predict which case can produce a receipt after a lost reply.

```sh
cargo run --locked -- recover
cargo run --locked -- recover unlisted
```

After a lost reply, should the replacement plan again, submit again, or read the supplier record by its original reference? For the backup supplier, follow the order from its checkpoint to `after_lost_reply` and `after_restart`. Compare the model call count across those records and count the supplier orders. The unlisted supplier leaves the case in review with zero supplier effects. Find the branch in `src/planner.rs` that calls `desk.hold(id)`. Who takes the case in Pattern 14C?

In [fixtures/policy.json](autonomous-desk/fixtures/policy.json), change `planner_calls` from `1` to `0` and run `cargo run --locked -- recover` again. The desk asks the model nothing, orders nothing and leaves the case for a person. Restore `planner_calls` to `1`.

## 15. Declining a generated purchase request

In [autonomous-desk](autonomous-desk/README.md), run the scripted price change. The original approval should fail after repricing. Check the final receipt and what happens when the same approval is replayed.

```sh
cargo run --locked --features sdk-ui -- surface
```

Now use a fresh case in the local browser interface. Build the Rust executable, then start the Python server.

```sh
cargo build --locked --features sdk-ui
python3 web.py
```

This browser case starts at the original price. Open the buyer and operator URLs printed in the terminal. In the buyer view choose the north dock and send the form. In the operator view select “Reload current revision”, inspect the price, and choose “Deny purchase”. Check for a denied case and zero supplier effects. Stop the local server with Ctrl+C. Which action recorded the dock and which decided whether the purchase could proceed?

## 16. Comparing an unattended desk with a scheduled desk

In [autonomous-desk](autonomous-desk/README.md), predict who owns `order-105` at hour 48 and when it will next be checked. Run all three strategies on the same [48-hour event sequence](autonomous-desk/fixtures/trial.json).

```sh
cargo run --locked -- trial
```

Each completed scheduled order contributes its wait from arrival to receipt. What would change if the desk polled twice as often? In [fixtures/policy.json](autonomous-desk/fixtures/policy.json), change `poll_interval_hours` from `6` to `3`, then rerun. Compare `fixed_cron.activations` and `fixed_cron.arrival_to_receipt_hours` with the first run. Six-hour polling yields eight activations and 15 hours of combined wait. Three-hour polling yields sixteen activations and six hours of combined wait. Recheck the completion, review and model-call counts for the two event-driven desks. Identify a case that should wait for an event and one that needs a buyer. Would your choice of desk change if the offer expired in an hour? Restore the interval to `6`.

## 17. Grading an agent against a receipt

In Pattern 17A, write order A beside the claim and order B beside the warehouse receipt. Both show six units. Which field prevents a passing grade? In Figure 17.1, what happens to the cost per verified outcome if this case earns credit by mistake?

Open `agent-turn/tests/verified_cost.rs` at `Exercise 17`. From `agent-turn`, run the following command.

```sh
cargo test --locked --test verified_cost
```

Change the passing rule in `reservation_grade`. The claim and the receipt each contain an order identifier and a quantity. Decide what must match for the evaluator to award credit. Run the command again.

Across four checks of the same claim, only the matching order and quantity pass. All 90 cents spent still count toward the cost of that one verified result.

## 18. Keeping a policy version across rollback

A trial policy asks for a pump serial number. The operator restores the earlier policy, which allows a quote without it. Extend Pattern 18B from the saved case version. Which policy governs an open enquiry? Which one applies to a new enquiry? Check the paths in Pattern 18C.

Open `spares-desk/src/design.rs` at `Exercise 18`. From `spares-desk`, run the following command.

```sh
cargo test --locked ch18 -- --nocapture
```

Change `case_policy` inside the `ch18` test. Decide which policy to use when the case carries an assigned version, and which to use when the case has no assignment. Run the command again.

After rollback, the trial enquiry still asks for the serial number. A new enquiry receives the original policy’s quote decision. Explain why two enquiries can legitimately receive different decisions at that moment.

## 19. Reconciling a restored service

The restored merchant database shows PO-301 as pending. The supplier has accepted the purchase. In Pattern 19B, draw the return arrow from the supplier and label it with the receipt. What can the recovery worker now verify?

Open `spares-desk/src/chapter_tests.rs` at `Exercise 19`. From `spares-desk`, run the following command.

```sh
cargo test --locked ch19 -- --nocapture
```

In the restore test, select the local purchase state that needs a supplier lookup. The `reconcile` call already checks the order, item and quantity and writes the result to the restored database. Run the command again.

The local state moves from pending to confirmed. The six-unit customer order survives and the supplier has exactly one acceptance. Explain why the recovery call reads the supplier before considering another purchase.

## 20. Supplier settlement in the capstone

Six seals arrive at 700 cents each. The supplier invoices 4,100 cents. Mark the mismatch branch in Pattern 20C. Who owns the payment decision? Which record must change before accounts payable can release payment?

Open `spares-desk/src/cycle.rs` at `Exercise 20`. From `spares-desk`, run the following command.

```sh
cargo test --locked exercise20 -- --nocapture
```

Implement one decision in `matches_invoice`. It already checks that the order is confirmed and the received quantity matches. Decide how the amount on the invoice must relate to the received goods. A corrected invoice arrives after the pause. Run the command again.

On the incorrect invoice, stock stays at its opening value for day two, and no bill or supplier payment is posted. With a corrected invoice, the same saved business closes with two fulfilled orders and one refund. Name the record that lets finance resume.

## 21. Testing a swarm’s evidence budget

Open a terminal in your local `companion/agent-turn` folder. Predict the allocation with four reads, three reads and a disputed fourth read.

```sh
cargo run --locked --bin inventory-swarm -- 4
cargo run --locked --bin inventory-swarm -- 3
cargo run --locked --bin inventory-swarm -- 4 --disputed
```

Compare the decisions for East and West in all three runs. Why does missing evidence need a different follow-up from conflicting evidence? Find the record that accounts for the difference and the component that decided who could receive the crate. [Worked lab](agent-turn/inventory-swarm.md)
