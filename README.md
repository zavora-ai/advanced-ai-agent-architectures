# Advanced AI Agent Architectures

Companion code and architecture diagrams for *Advanced AI Agent Architectures* by James Karanja Maina. The current snapshot matches the 20-chapter review manuscript and uses ADK-Rust 3.0.0. Model replies, stock records, invoices and payments in the default labs are local fixtures.

## Autonomous agent architecture

A stock alert wakes a purchasing agent. The agent can compare quotes on its own. The owner sets which suppliers it may use, how much it may spend and when it must ask for approval.

![Autonomous purchasing architecture. Work intake wakes the agent. The action policy checks its proposed purchase and sends exceptions to an operator. The supplier receipt determines the recorded result.](architectures/autonomous-agent.svg)

Follow one order. A quote within the owner's limit goes directly to purchasing. If the price exceeds the limit, the operator reviews the new terms. A refusal leaves the order unplaced. If the supplier accepts the order but its reply is lost, the worker looks up the original reference before considering another submission.

The figure combines the model-and-tool loop in Google Cloud’s design guide with the book’s purchasing and recovery patterns. Part IV implements this design with a recorded form, separate buyer and operator views, a durable work record and an independent supplier database. [Run the autonomous purchasing lab](companion/autonomous-desk/README.md). [Google Cloud design patterns](https://docs.cloud.google.com/architecture/choose-design-pattern-agentic-ai-system) · [Workflow recovery](architectures/README.md#durable-workflow) · [Purchase authority](architectures/README.md#purchase-authority)

## Run a first lab

Download **Companion.source.and.architecture.atlas.zip** from the [book release](https://github.com/zavora-ai/advanced-ai-agent-architectures/releases/tag/part-iv-review.1) and extract it, or use your existing local copy of this repository. Find the folder that contains both `companion` and `architectures` and open a terminal there.

Install Rust using rustup and a C compiler for your platform. The commands below enter the business-cases project and run its six tests. Cargo downloads Rust 1.95.0 and the project dependencies on the first build.

```sh
cd companion/business-cases
cargo test --locked --test lessons
```

Expect six passing tests. To see why arrival needs confirmation, open [the receipt exercise](companion/business-cases/tests/lessons.rs) and compare the final state with [the worked decision](companion/business-cases/src/solutions.rs). Once dependencies are cached, use `cargo test --locked --offline --test lessons` to repeat the run offline.

## Follow a chapter

- [Architecture diagrams by chapter](architectures/README.md) includes all 60 drawings, captions and figure sources.
- [Worked labs and commands](companion/README.md#worked-chapter-examples) lists the project, command and result for each chapter.
- [Architecture exercises](companion/Architecture%20exercises.md) gives one decision to implement in each starter. Several starters intentionally fail until you make the change.
- [Architecture progression](companion/Architecture%20progression.pdf) shows how the five parts build on one another. Download the [research atlas](companion/Architecture%20and%20research%20atlas.html) to explore the SDK sources offline and follow the linked references online.

Use the [Part IV review edition](https://github.com/zavora-ai/advanced-ai-agent-architectures/releases/tag/part-iv-review.1) to reproduce the 20-chapter snapshot. The [earlier review edition](https://github.com/zavora-ai/advanced-ai-agent-architectures/releases/tag/review-2026-12-06) accompanies the 16-chapter manuscript. Cite a figure by its [pattern anchor](architectures/README.md#atomic-reservation) and stage, and a lab by its project and test name.
