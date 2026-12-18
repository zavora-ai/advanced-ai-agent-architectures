# Advanced AI Agent Architectures — companion source

James Karanja Maina. Twenty-one-chapter review edition, 18 December 2026.

The worked projects build independently. Run Cargo commands in the project named in the table. The autonomous desk also includes an operator interface that runs locally. Install Rust with rustup and a C compiler suitable for your platform. The database inspection exercises also use the SQLite command-line program. Check it with `sqlite3 --version`. The first database build downloads dependencies and compiles bundled SQLite. The default paths run locally with scripted model replies. Database contents, partner records and money are synthetic.

If you are reading this page on GitHub, follow [Run a first lab](../README.md#run-a-first-lab) to get the files onto your computer. In the table below, each project name refers to a folder inside your local `companion` folder. For example, to run Chapter 13, open a terminal in `companion/autonomous-desk` and enter the command shown in that row.

## Architecture exercises

The [architecture exercises](<Architecture exercises.md>) cover all twenty-one chapters. For Chapters 1–12 and 17–20, edit the marked copy under `architecture-practice` and compare it with the worked project. Chapter 10 prints a before-and-after comparison. For Chapters 13–16, use the [autonomous desk](autonomous-desk/README.md) to follow a stock shortage across two shifts.

The last four starter files keep their original identifiers. Manuscript Chapter 17 uses `Exercise 13`, Chapter 18 uses `Exercise 14`, Chapter 19 uses `Exercise 15`, and Chapter 20 uses `Exercise 16`. Use the commands below exactly as printed.

## Worked chapter examples

Enter the named project before running its command. The source tree includes the worked code. The chapter explains which input to change, the expected evidence and the reason for each assertion. The first build of the runtime tests also compiles Monty and the ADK computer-use and realtime interfaces. All listed exercises use local inputs.

| Chapter | Project | Command | What to check |
|---|---|---|---|
| 1. Atomic reservations | spares-desk | `cargo test --locked ch01` | Two buyers compete. One order owns six units. |
| 2. Structured extraction | spares-desk | `cargo test --locked ch02` | A plausible number still needs support in the buyer’s words. |
| 3. Tool calling | agent-turn | `cargo test --locked --test pump_lookup` | An ambiguous pump stops after catalogue search. A known prefix permits a stock lookup. |
| 4. Session and memory scope | agent-turn | `cargo test --locked --test session_scope --test stock_memory` | Each buyer sees the correct historical address. Expired preferences disappear from search. |
| 4. From enquiry to draft | spares-desk | `cargo test --locked ch04 -- --nocapture` | E4 produces a six-unit quote. Stock remains unchanged. |
| 5. Durable workflows | spares-desk | `cargo test --locked ch05` | A new graph opens a SQLite checkpoint and checks the supplier’s receipt. |
| 6. Computer use | agent-turn | `cargo test --locked --test portal` | A changed form prevents submission. An unreadable supplier record leaves verification open. |
| 7. Realtime turns | agent-turn | `cargo test --locked --test voice_turn` | An interrupted lookup, a sent reservation and a photograph belong to identifiable turns. |
| 8. Sandboxed code | agent-turn | `cargo test --locked --test pack_prices` | Monty executes the chapter’s Python listing. Change the minimum and check the price. |
| 9. Worker recovery | spares-desk | `cargo test --locked ch09` | Deliver the same event twice. Four free units produce one quote. Three free units produce one stock review and zero quotes. |
| 10. Coordination | agent-turn | `cargo run --locked --bin invoice-trial` | Compare four routes on 40 held-out invoices. With the peer budget set to two, 16 need review. |
| 11. Design search | spares-desk | `cargo run --locked -- design` | Review the selected policy’s held-out decisions and forbidden-quote count. |
| 12. Purchase authority | spares-desk | `cargo test --locked ch12` | A repeated purchase returns the same receipt. A changed quantity conflicts. |
| 13. Admit a stock alert | autonomous-desk | `cargo run --locked -- admit` | Follow duplicate alerts to the same shortage case. |
| 14. Resume a bounded purchase | autonomous-desk | `cargo run --locked -- recover` | Check the remaining allowance and the supplier's receipt after restart. |
| 15. Review a price exception | autonomous-desk | `cargo run --locked -- surface` | Inspect which order, revision and terms the operator can approve. |
| 16. Compare two shifts | autonomous-desk | `cargo run --locked -- trial` | Compare scheduled rules, event-driven rules and an event-driven planner on the same eight deliveries. |
| 17. Evaluation | agent-turn | `cargo test --locked --test verified_cost` | A receipt for another order cannot count toward the verified total. |
| 18. Release control | spares-desk | `cargo test --locked ch14` | Shadow comparison leaves the incumbent active. A canary case keeps its assigned version. |
| 19. Disaster recovery | spares-desk | `cargo test --locked ch15` | Restore a pre-acceptance backup and reconcile the purchase against the newer supplier record. |
| 20. Business close | spares-desk | `cargo run --locked -- cycle` | Compare both closes and account for the payment, outstanding delivery and stock movement. |
| 21. Peer coordination and bounded agent swarms | agent-turn | `cargo run --locked --bin inventory-swarm -- 4` | Follow the shared carrier check to the dispatch owner’s allocation. |

## Autonomous purchasing desk

From [autonomous-desk](autonomous-desk/README.md), run the four commands in chapter order. The default scenarios use a recorded planner reply, synthetic supplier records, and a 48-hour virtual clock. For the Chapter 15 browser exercise, run `cargo build --locked` and then `python3 web.py`. Open the separate buyer and operator links it prints. Python 3 is required for this interface.

## Distributor

For the first lesson, open `spares-desk` and run `cargo run --locked -- race`. Two buyers ask for the same six seals. Check that exactly one reservation succeeds. To inspect the databases after the run, use `cargo run --locked -- all ../restore-run` with a new directory. Check `../restore-run/day.sqlite` for the saved quotes. To keep database files for inspection, add a directory that does not already exist, for example `cargo run --locked -- cycle ../cycle-records`.

| Command | Result |
|---|---|
| `day` | Runs the ADK quotation graph, quotation and acceptance, stock reservation, capture, shipment, return, replenishment and first reconciliation. |
| `cycle` | Runs the first day and then receives goods, matches the vendor invoice, verifies the supplier bank entry and fulfils the remaining order. |
| `race` | Two database connections request the last six units. Exactly one succeeds. |
| `recovery` | Reopens independent merchant and supplier records after loss of an acknowledgment. A stale local worker cannot write using an expired lease. |
| `harness` | Runs the recovery and worker tests and checks duplicate and contradictory evidence. |
| `design` | Runs a recorded ADK designer response, validates candidate configurations and records development and holdout results in design-archive.json. Supply a new output directory to retain it. |
| `release` | Grades three fixed policies against six public cases. No command promotes a candidate. |
| `all` | Runs the full local suite, including both trading days. |

Run `cargo test --locked` for the database regression checks. The optional `cargo run --locked --features live-gemini -- design-live ../live-run` uses GOOGLE_API_KEY and the model identifier in ADK_DESIGN_MODEL. That build was checked without making a hosted inference request. The SDK, model availability, permissions and billing depend on the reader’s account.

The first close requires the independent bank import B/4 and reports one fulfilled, one refunded and one owned open order. The second close reports two fulfilled and one refunded. Supplier payment is 4,200 cents, net cash movement is +600 cents and gross profit is 2,000 cents. Inventory is twelve on hand and four reserved, including the opening reservations.

## ADK design handoff

In `design-handoff`, run `cargo run --locked`. The original configuration routes five scripted service cases correctly. Changing a conjunction produces a structurally valid workflow that routes one of five correctly. Changing the target to an absent node produces a structural validation error. See the local README and service-agent.yaml for the definitions.

## Agent turns and delegation

In `agent-turn`, run `cargo run --locked -- trace` and `cargo run --locked -- deny` for Chapter 3. Both runs request the same tool. The printed execution counts are one and zero. For Chapter 10 run `cargo run --locked --bin incident-team -- 0`, then change the final argument to `2`. The order of the three worker responses can vary. Compare the customer lists at the end and check that neither run reserves inventory.

The standalone Chapter 7 listing is in `listings/turn_result.rs`. From the companion directory, run `rustc --edition 2024 --test listings/turn_result.rs -o turn-result-tests`, then `./turn-result-tests` (on Windows, run the resulting executable). The two tests cover current and interrupted lookups and reservations already dispatched.

## Business cases

In `business-cases`, run `cargo test --locked --test lessons`. The six tests cover bag selection, gate clearance, household routes, a revised bid, delivery receipts and a simulated fleet outage. Each checks a complete graph result across several inputs. For a practice version, run `cargo test --locked --features practice --test lessons lesson_02`. Edit the corresponding function in `src/practice.rs` until it passes. The worked versions are in `src/solutions.rs`.

These projects adapt James Karanja Maina’s *Inside ADK-Rust v3* course. Both use synthetic inputs. All examples above run locally without model credentials.

## References

The [searchable architecture atlas](<Architecture and research atlas.html>) links to primary sources and the v3.0.0 feature manifests. The [progression guide](<Architecture progression.pdf>) follows the architecture across six parts. The [figure index](../architectures/README.md) includes the three stages of each chapter pattern. The repository fixtures and application code here implement the specific operations named above. The book also examines other interfaces, including desktop control and live voice, with their independent integration requirements.

## Invoice architecture comparison

From `agent-turn`, run `cargo run --locked --bin invoice-trial`. Compare the four routing patterns on the same 40 development invoices and 40 held-out invoices. Run `cargo run --locked --bin invoice-trial -- 2` to limit the peer investigation to two visits per invoice. Chapter 10 explains the records, measured counts and decisions. The models run locally without credentials.
