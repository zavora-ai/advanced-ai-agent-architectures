# Chapter diagrams and worked labs

These 63 drawings follow the 21 chapters of *Advanced AI Agent Architectures*. Read A first, follow the added decision in B, then trace the complete pattern in C. Use the stable pattern links below when chapter numbers change. The [chapter commands](../companion/README.md#worked-chapter-examples) list the expected result for each worked lab.

The [autonomous purchasing overview](autonomous-agent.svg) connects the standing mandate, action policy, operator decision and supplier receipt. Chapters 13–16 trace those decisions individually.

<a id="atomic-reservation"></a>

## 1. Availability lookup and atomic reservation

[Worked project](../companion/spares-desk/) · [Practice exercises](../companion/Architecture%20exercises.md)

- [1A](artwork/patterns/pattern-01A.png) An availability lookup answers a question. The sales desk asks the warehouse how many units are free and can use the count to prepare a quote.
- [1B](artwork/patterns/pattern-01B.png) Accepting a quote starts a different operation. The warehouse checks available stock again as it tries to reserve the requested units.
- [1C](artwork/patterns/pattern-01C.png) With six free, two readers can both quote six. Only the warehouse can commit a reservation. Its conditional update produces one six-unit hold and one refusal when both buyers request all six.

<a id="structured-extraction"></a>

## 2. Source-validated extraction

[Worked project](../companion/spares-desk/) · [Practice exercises](../companion/Architecture%20exercises.md)

- [2A](artwork/patterns/pattern-02A.png) The extractor turns the buyer’s message into a draft. Each quantity still needs evidence from that message.
- [2B](artwork/patterns/pattern-02B.png) A schema checks the field type. A second check compares the proposed value with the words in the current request. Seven is a valid integer even when the buyer wrote six.
- [2C](artwork/patterns/pattern-02C.png) A supported quantity can enter the request. A missing, ambiguous or unsupported quantity goes back to the buyer. A candidate part number still needs a catalogue lookup before the desk can quote it.

<a id="bounded-tool-calling"></a>

## 3. Bounded tool-calling loop

[Worked project](../companion/agent-turn/) · [Practice exercises](../companion/Architecture%20exercises.md)

- [3A](artwork/patterns/pattern-03A.png) A request reaches one agent. The agent can answer or ask a question as soon as it has enough information.
- [3B](artwork/patterns/pattern-03B.png) The model can request a tool. The application checks the tool and its arguments, runs an allowed lookup and returns the result to the same agent for its next decision.
- [3C](artwork/patterns/pattern-03C.png) Trace the result back to the agent. Two catalogue matches justify a clarification. One identified part permits a stock lookup. A denied call returns a denial without execution, and a run at its iteration limit stops.

<a id="scoped-memory"></a>

## 4. Scoped memory with order-bound confirmation

[Worked project](../companion/agent-turn/) · [Practice exercises](../companion/Architecture%20exercises.md)

- [4A](artwork/patterns/pattern-04A.png) The agent reads the current session to interpret what this buyer means by “the last one.” The conversation identifies today’s request.
- [4B](artwork/patterns/pattern-04B.png) The same agent can search memory for a saved preference. The buyer identifier limits whose history it reads, and expiry limits which entries can still be used.
- [4C](artwork/patterns/pattern-04C.png) The desk asks for today’s destination when evidence is missing or stale. The order service records the address accepted for this shipment. An old order remains evidence of an earlier delivery.

<a id="durable-workflow"></a>

## 5. Checkpointed recovery with an external receipt

[Worked project](../companion/spares-desk/) · [Practice exercises](../companion/Architecture%20exercises.md)

- [5A](artwork/patterns/pattern-05A.png) The purchase worker saves its intent before dispatch. The purchase reference, item and quantity identify what the worker intended to do.
- [5B](artwork/patterns/pattern-05B.png) The supplier can commit the purchase before the worker saves the acknowledgment. The local checkpoint and the supplier receipt now describe different parts of the same operation.
- [5C](artwork/patterns/pattern-05C.png) A replacement resumes the saved execution and uses the purchase reference to read the supplier receipt. Matching terms confirm PO-301. Missing or conflicting evidence keeps the purchase open for review.

<a id="verified-computer-use"></a>

## 6. Verified computer use

[Worked project](../companion/agent-turn/) · [Practice exercises](../companion/Architecture%20exercises.md)

- [6A](artwork/patterns/pattern-06A.png) The adapter observes the supplier page and prepares an action against a particular account, item and quantity.
- [6B](artwork/patterns/pattern-06B.png) Just before submission, the adapter checks the target and permission again. If the session has expired, it stops before any click reaches the supplier.
- [6C](artwork/patterns/pattern-06C.png) After an authorized click, read the supplier allocation independently. A matching record verifies the action. An unavailable receipt leaves it unverified and calls for a lookup before another submission.

<a id="realtime-turns"></a>

## 7. Turn-scoped handling of asynchronous results

[Worked project](../companion/agent-turn/) · [Practice exercises](../companion/Architecture%20exercises.md)

- [7A](artwork/patterns/pattern-07A.png) A voice request starts a turn. Each tool request records the turn that initiated it.
- [7B](artwork/patterns/pattern-07B.png) When a result arrives, the handler reads its turn and operation key. A new voice turn can stop playback while work from the earlier turn is still outstanding.
- [7C](artwork/patterns/pattern-07C.png) Use a lookup from the active turn and discard an old lookup. A dispatched reservation carries its warehouse key into receipt checking, even after interruption. Stopping audio changes what the buyer hears immediately.

<a id="sandboxed-code"></a>

## 8. Host-governed CodeAct execution

[Worked project](../companion/agent-turn/) · [Practice exercises](../companion/Architecture%20exercises.md)

- [8A](artwork/patterns/pattern-08A.png) The agent writes a calculation. An interpreter runs the program inside a sandbox.
- [8B](artwork/patterns/pattern-08B.png) A tool request pauses the interpreter. The host checks the requested name and arguments, then supplies catalogue data or refuses the call.
- [8C](artwork/patterns/pattern-08C.png) The resumed program returns price rows. A separate host check recomputes the packs, delivered quantity and cost. Only checked rows reach purchasing. A script that asks to place an order stops at the tool check.

<a id="worker-recovery"></a>

## 9. Event-driven recovery of an agent case

[Worked project](../companion/spares-desk/) · [Practice exercises](../companion/Architecture%20exercises.md)

- [9A](artwork/patterns/pattern-09A.png) The agent saves the case before it waits. The record identifies the buyer’s request, the acceptable fallback and the question still outstanding.
- [9B](artwork/patterns/pattern-09B.png) A supplier reply identifies the saved case. The harness checks its phase before creating a replacement turn. A repeat delivery for a case already handled stops here.
- [9C](artwork/patterns/pattern-09C.png) The new worker receives the buyer’s saved terms and a fresh stock read. It records one quote or sends the case to stock review. Processing the same reply a second time produces no second agent turn.

<a id="multi-agent-coordination"></a>

## 10. Coordination patterns under one evidence rule

[Worked project](../companion/agent-turn/) · [Practice exercises](../companion/Architecture%20exercises.md)

- [10A](artwork/patterns/pattern-10A.png) A single agent chooses a read tool. Its result returns to that same agent, which can read again or make an invoice decision.
- [10B](artwork/patterns/pattern-10B.png) A supervisor can delegate a source lookup. The specialist reads its assigned record and reports back. Compare who gets the result in this row with who gets it in the single-agent row.
- [10C](artwork/patterns/pattern-10C.png) The fixed workflow reads all three sources. A peer can pass the evidence to another peer until it can decide or the visit budget runs out. All four routes use the same invoice rule. On 40 held-out invoices, starting the single agent at receiving reduced its reads from 96 to 88, matching the peer route.

<a id="agent-generated-harnesses"></a>

## 11. Agent-generated design with held-out evaluation

[Worked project](../companion/spares-desk/) · [Practice exercises](../companion/Architecture%20exercises.md)

- [11A](artwork/patterns/pattern-11A.png) A design agent proposes candidate policies. Each candidate describes when another agent should quote, ask a question or send an enquiry to review.
- [11B](artwork/patterns/pattern-11B.png) Score the candidates on the same development cases. Select an eligible candidate before opening the separate evaluation cases.
- [11C](artwork/patterns/pattern-11C.png) The independent check receives one selected policy and the held-out cases. Its report goes to the release owner. The design agent can propose a change, and the holder of release authority decides whether any change reaches customers.

<a id="purchase-authority"></a>

## 12. Authorized, idempotent external purchase

[Worked project](../companion/spares-desk/) · [Practice exercises](../companion/Architecture%20exercises.md)

- [12A](artwork/patterns/pattern-12A.png) A purchase begins with the terms the buyer authorized. The purchasing service checks the item and quantity against the spending mandate.
- [12B](artwork/patterns/pattern-12B.png) An allowed purchase gets a stable operation key. The supplier links that key to the terms and receipt. An identical retry can recover the original result.
- [12C](artwork/patterns/pattern-12C.png) After a lost reply, the merchant compares its saved terms with the supplier record. A match confirms the purchase. Missing evidence leaves it unknown. Conflicting terms cause a dispute. A repeated reference alone cannot establish what was bought.

<a id="standing-goals"></a>

## 13. Standing goals and event admission

[Worked project](../companion/autonomous-desk/) · [Practice exercises](../companion/Architecture%20exercises.md)

Run `cargo run --locked -- admit` from the worked project directory.

- [13A](artwork/patterns/pattern-13A.png) The buyer asks the purchasing desk to keep SEAL-6 in stock. A warehouse alert lets the desk investigate a shortage. Opening the enquiry requires no model call.
- [13B](artwork/patterns/pattern-13B.png) The morning scan finds the same shortage under a different event ID. The desk identifies the shortage by its business key and checks that key in the work register.
- [13C](artwork/patterns/pattern-13C.png) Two observations of the same episode produce one work item. The register recognizes the duplicate before spending another admission. When the daily allowance is exhausted, a new shortage waits.

<a id="bounded-planning"></a>

## 14. Bounded planning and durable execution

[Worked project](../companion/autonomous-desk/) · [Practice exercises](../companion/Architecture%20exercises.md)

Run `cargo run --locked -- recover` from the worked project directory.

- [14A](artwork/patterns/pattern-14A.png) The host reserves the one model call before asking for an alternative supplier. The model proposes a supplier and the host checks the choice and quoted price.
- [14B](artwork/patterns/pattern-14B.png) An allowed quote becomes a saved intent. The supplier can commit before its reply reaches the desk. A replacement looks up the original work key at the supplier.
- [14C](artwork/patterns/pattern-14C.png) The replacement compares the receipt’s supplier, price and receiving dock with the saved intent. A match completes the step. Missing or conflicting evidence keeps it open. The recorded call count prevents another planning attempt after the allowance is spent.

<a id="operator-approval"></a>

## 15. Dynamic operator interfaces and action approval

[Worked project](../companion/autonomous-desk/) · [Practice exercises](../companion/Architecture%20exercises.md)

Run `cargo run --locked -- surface` from the worked project directory.

- [15A](artwork/patterns/pattern-15A.png) A quote exceeds the standing price limit. The generated form displays the quote and lets the operator choose a receiving dock. Submission asks the host to hold the proposed purchase.
- [15B](artwork/patterns/pattern-15B.png) The host validates the dock and the displayed revision, then records a held action. Its own approval control shows the supplier, price and dock and asks the operator to approve or decline.
- [15C](artwork/patterns/pattern-15C.png) Only a current approval for that held action releases the purchase. The supplier receipt proves execution. A refusal leaves the order unplaced. A stale revision or repeated decision has no new effect.

<a id="unattended-operation"></a>

## 16. Unattended operation and stop conditions

[Worked project](../companion/autonomous-desk/) · [Practice exercises](../companion/Architecture%20exercises.md)

Run `cargo run --locked -- trial` from the worked project directory.

- [16A](artwork/patterns/pattern-16A.png) A simulated clock delivers two days of shortage events. The purchasing supervisor checks each business key, remaining budget and spending authority before dispatch.
- [16B](artwork/patterns/pattern-16B.png) Allowed purchases earn a supplier receipt. After a lost reply, the worker looks up the original key. Only matching evidence closes that case.
- [16C](artwork/patterns/pattern-16C.png) The operator immediately denies the 18,000-cent quote for order-103. That case ends without a purchase. The unknown supplier on order-105 leaves a review with the purchasing lead. At hour 48 the duty manager takes that open case, with the next review due at hour 52.

<a id="outcome-evaluation"></a>

## 17. Receipt-based outcome evaluation

[Worked project](../companion/agent-turn/) · [Practice exercises](../companion/Architecture%20exercises.md)

- [17A](artwork/patterns/pattern-17A.png) The evaluator takes an agent claim and the warehouse receipt. It checks both the order identifier and the quantity.
- [17B](artwork/patterns/pattern-17B.png) The grade records whether the evidence supports the claim. An absent receipt or a receipt for another order cannot earn a verified success.
- [17C](artwork/patterns/pattern-17C.png) Divide total cost across all attempts by the number of verified successes. Here only one of four receipt checks passes. At 90 cents of total cost that is 90 cents per verified result. With zero verified results the ratio is undefined.

<a id="controlled-improvement"></a>

## 18. Controlled release of an agent revision

[Worked project](../companion/spares-desk/) · [Practice exercises](../companion/Architecture%20exercises.md)

- [18A](artwork/patterns/pattern-18A.png) A proposed agent revision runs alongside the active policy on the same case. Only the active policy serves the customer during this comparison.
- [18B](artwork/patterns/pattern-18B.png) The release owner inspects the comparison and may admit a limited group of new cases to the candidate. Each admitted case keeps the version it was given.
- [18C](artwork/patterns/pattern-18C.png) Rollback changes admission for new cases. A resumed case keeps its assigned version. Reviewed outcomes feed the design agent’s next proposal, which must pass the same shadow comparison and release decision.

<a id="disaster-recovery"></a>

## 19. Service restoration with external reconciliation

[Worked project](../companion/spares-desk/) · [Practice exercises](../companion/Architecture%20exercises.md)

- [19A](artwork/patterns/pattern-19A.png) A merchant backup contains the orders and purchase states known when the backup was taken. Restoring it gives the service that earlier view.
- [19B](artwork/patterns/pattern-19B.png) The supplier continued to process purchases after the snapshot. The recovery worker must compare restored pending intents with the supplier’s current receipts.
- [19C](artwork/patterns/pattern-19C.png) Matching terms allow the worker to repair the local state without sending another purchase. Missing or contradictory receipts leave the intent open for review. The restored customer order and the supplier’s acceptance remain separate records.

<a id="business-close"></a>

## 20. Autonomous order lifecycle with verified settlement

[Worked project](../companion/spares-desk/) · [Practice exercises](../companion/Architecture%20exercises.md)

- [20A](artwork/patterns/pattern-20A.png) The sales agent prepares a quote. Once the buyer accepts, an order reference links the accepted terms to the warehouse reservation.
- [20B](artwork/patterns/pattern-20B.png) An accepted order creates separate cash and delivery obligations. Finance checks the bank evidence, and fulfilment checks delivery or return. The close can carry an outstanding shipment with an owner and due time.
- [20C](artwork/patterns/pattern-20C.png) Replenishment adds a supplier order, a goods receipt and an invoice. Accounts payable can settle only when those records agree and payment is authorized. A mismatch stays with purchasing. A corrected invoice lets the same business resume and close with two fulfilled orders and one refund.

<a id="bounded-peer-swarm"></a>

## 21. Peer discovery and shared capacity

[Worked lab and commands](../companion/agent-turn/inventory-swarm.md)

- [21A](artwork/patterns/pattern-21A.png) Peer A reads East, due on day 1. Peer B reads West, due on day 2. Each order needs one replacement crate and one position on carrier C7. The two order records consume the first two reads.
- [21B](artwork/patterns/pattern-21B.png) East’s order adds a C7 lookup to the shared board. West’s order requests the same key. The board skips the duplicate. Peer B spends the third read on the carrier board and shares its report of one C7 position.
- [21C](artwork/patterns/pattern-21C.png) Only the dispatch owner reads the independent dispatch register. With a fourth read, one crate and one matching C7 position, it confirms East first by due day and holds West. At a cap of three the register is unread. In the disputed run it reports zero positions against the carrier’s one. Both cases hold both orders. The owner emits one decision in the in-memory session.

## Rebuild the diagrams

The [figure definitions](chapter_patterns.json) specify the nodes, connections and stage for each addition. With Python 3.10 or newer, install the rendering dependencies in a virtual environment and run the renderer from this directory.

```sh
python -m pip install reportlab pypdfium2 Pillow
python pattern_art.py
```
