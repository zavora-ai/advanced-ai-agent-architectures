# Field-service agent design handoff

A worked sample for *Advanced AI Agent Architectures*. It requires Rust 1.95 or newer. From this directory, run:

```sh
cargo run --locked
```

The first build downloads Rust packages. The application uses fixture replies and requires no model key, accounts, device access or customer records.

A field-service desk sends a report to its standard queue only when a model calls the visit routine and independent telemetry is clear. Every other case needs a person. The design artifact, `service-agent.yaml`, declares a model-backed node and the routing rule. The host in `src/main.rs` binds a scripted model, constructs the named agent with ADK-Rust 3.0.0, then grades its compiled graph. The cases live outside the design file. Codex authored both artifacts for this demonstration.

| Version | Observed outcome |
| --- | --- |
| Submitted candidate | All five cases reach the expected queue. |
| Default edge points to an absent node | Structural validation reports the bad edge and the newly unreachable node. |
| Route condition changed from `all` to `any` | Graph builds and runs. Four cases go to the wrong queue. |

The test measures the workflow's response to known model outputs. Live classification accuracy, provisioning an operating identity and issuing work orders are separate experiments. The installed versions of the framework crates are pinned in `Cargo.toml` and `Cargo.lock`.
