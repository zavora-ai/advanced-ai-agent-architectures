# Chapter 21 lab · Who gets the last crate?

A delayed delivery leaves a distributor with one replacement crate. Each of two orders needs one crate and one outbound carrier position. East is due on day 1, West on day 2. The investigation opens with the two order IDs. The team learns which carrier board to check only after reading an order.

## Run the comparison

Install Rust through rustup and have a C compiler available. Open a terminal at the root of your local copy of the book repository. To get a copy, follow the [first lab setup](../../README.md#run-a-first-lab).

```sh
cd companion/agent-turn
cargo run --locked --bin inventory-swarm -- 4
```

The first build downloads dependencies. The investigation itself runs locally, including on subsequent runs offline with Cargo’s `--offline` option. The final number is a cap of four source-record reads per investigation. The command replays the same case twice, each time with a fresh session and its own cap.

Read the first two lines. Peer A requests a check of slot C7 after reading East’s order. Peer B finds the same slot in West’s order. Both orders remain on the board, but only one C7 lookup enters the queue. On the next round A leaves the lookup for B. B returns the carrier’s advertised capacity. The dispatch owner checks its independent register, which counts one available crate and one bookable C7 position. Earlier due date wins. Order ID breaks a tie.

Find these summary lines below the speaker traces.

```text
swarm: status=verified confirmed=["East"] held=["West"] reads=4 duplicate_keys=1 speaker_turns=6 rounds=2
single: status=verified confirmed=["East"] held=["West"] reads=4 duplicate_keys=1 speaker_turns=6 rounds=3
```

The single investigator follows the same newly discovered carrier reference and uses the same deduplication rule. Both teams use the same dispatch owner. A read means one order, one carrier board entry or one independent register snapshot. A speaker turn includes waiting and passing. A round ends when the owner speaks. The two-peer case fits the investigation into fewer rounds. ADK schedules speakers serially here. Both cases have six turns, four reads, zero model calls and zero provider charges.

## Exercise · Reduce the budget by one read

Predict which record the distributor can no longer verify when the cap drops from 4 to 3. Then change only the final argument.

```sh
cargo run --locked --bin inventory-swarm -- 3
```

Both runs print `decision ready: partial (dispatch register unread)`, then `status=partial confirmed=[] held=["East", "West"] reads=3`. The workers have seen the carrier’s count. The owner has no remaining read to check dispatch availability. West also stays on hold even though the workers identified its requested slot.

## Check a disagreement

```sh
cargo run --locked --bin inventory-swarm -- 4 --disputed
cargo test --locked --bin inventory-swarm
```

The disputed replay changes the bookable positions in the independent register to zero. The carrier board still lists one. The owner returns `decision ready: conflict (carrier board C7=1, dispatch register C7=0)`. Both orders are held. Three tests cover the shared-slot referral and allocation, contradictory evidence, and every cap below four for both policies.

## Follow a turn in the source

The ADK-Rust 3.0.0 runner executes a compiled `BlackboardSpec` and delivers each agent’s event to an in-memory session. The next peer reads the previous speaker’s changes to `inventory_board`. The SDK supplies the speaker schedule, event stream, four-round bound and termination check. The application defines which record to read, how to identify duplicate work, which peer can take a referral, what counts against the read cap and how the owner adjudicates conflicting evidence. [ADK blackboard source](https://github.com/zavora-ai/adk-rust/blob/v3.0.0/adk-agent/src/team/blackboard.rs)

Read `investigate` for the rule that creates a carrier lookup from an order. Read `verify` for the independent register check. Only the dispatch owner receives the register and emits a commitment in the session. The commitment lasts for that replay. A live warehouse would need a transactional capacity write with a durable receipt. The serial exercise has no competing processes or crash recovery. [Inventory fixture](fixtures/disruption.json) · [Executable and tests](src/bin/inventory-swarm.rs)
