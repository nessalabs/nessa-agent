# Eval binary build cost

What building the [eval binary](../eval-suite.md#eval-binary) costs, measured
when E3 landed (2026-12-08), so the nightly tiers' budget is a number rather
than a guess.

| Build | Where | Wall time | Target folder |
| --- | --- | --- | --- |
| Cold, no cache: `CARGO_TARGET_DIR=target/eval-binary cargo build -p nessa-server --features nessa-server/terminals,nessa-server/eval -p nessa-mcp -p nessa-eval-control` | Linux cloud sandbox, 4 cores, 15 GB, dev profile | 10 min 10 s | 9.0 GB |

What follows from it:

- It never shares artifacts with `target/debug`, so a job that builds both
  pays both. One job a run builds both (`.github/actions/eval-programs`), and
  every eval job of the run unpacks what it needs.
- Its dependencies are in that job's Rust cache, `eval-programs`, written only
  from `main`, so a warm run recompiles only our own crates.
- The crates whose behavior the `eval` feature changes (`nessa-timer`,
  `nessa-eval-control`, `nessa-data`) are small, and their eval tests run on
  every PR in `local-auth` without the binary.

A later measurement goes in a new row with its date and runner.
