# Eval binary build cost

What building the [eval binary](../eval-suite.md#eval-binary) costs, measured
when E3 landed (2026-12-08), so the nightly tiers' budget is a number rather
than a guess.

| Build | Where | Wall time | Target folder |
| --- | --- | --- | --- |
| Cold, no cache: `CARGO_TARGET_DIR=target/eval-binary cargo build -p nessa-server --features nessa-server/terminals,nessa-server/eval -p nessa-mcp -p nessa-eval-control` | Linux cloud sandbox, 4 cores, 15 GB, dev profile | 10 min 10 s | 9.0 GB |

What follows from it:

- It never shares artifacts with `target/debug`, so a job that builds both
  pays both. Only the nightly and chaos tiers build it (`eval-binary: true` on
  the eval-world action), never the PR tier.
- Its Rust cache has its own key, `eval-binary`, written only from `main`, so
  a warm nightly run recompiles only the crates that changed since the last
  run on `main`, as the stress build's cache does.
- The crates whose behavior the `eval` feature changes (`nessa-timer`,
  `nessa-eval-control`, `nessa-data`) are small, and their eval tests run on
  every PR in `local-auth` without the binary.

A later measurement goes in a new row with its date and runner.
