# Advanced AI Agent Architectures

Companion code and architecture diagrams for *Advanced AI Agent Architectures* by James Karanja Maina. The current snapshot matches the 16-chapter review manuscript and uses ADK-Rust 3.0.0. Model replies, stock records, invoices and payments in the default labs are local fixtures.

## Run a first lab

Install Rust using rustup and a C compiler for your platform. Each project pins Rust 1.95.0. The first build downloads the toolchain and dependencies. From the repository root, run the following commands.

```sh
cd companion/business-cases
cargo test --locked --test lessons
```

Expect six passing tests. To see why arrival needs confirmation, open [the receipt exercise](companion/business-cases/tests/lessons.rs) and compare the final state with [the worked decision](companion/business-cases/src/solutions.rs). Once dependencies are cached, use `cargo test --locked --offline --test lessons` to repeat the run offline.

## Follow a chapter

- [Architecture diagrams by chapter](architectures/README.md) includes all 48 drawings, captions and figure sources.
- [Worked labs and commands](companion/README.md#worked-chapter-examples) lists the project, command and result for each chapter.
- [Architecture exercises](companion/Architecture%20exercises.md) gives one decision to implement in each starter. Several starters intentionally fail until you make the change.
- [Architecture progression](companion/Architecture%20progression.pdf) shows how the four parts build on one another. Download the [research atlas](companion/Architecture%20and%20research%20atlas.html) to explore the SDK sources offline and follow the linked references online.

Use the `review-2026-12-06` tag to reproduce this snapshot. Cite a figure by its [pattern anchor](architectures/README.md#atomic-reservation) and stage, and a lab by its project and test name. The planned autonomous-systems chapters will have their own labs and edition references when they are ready.
