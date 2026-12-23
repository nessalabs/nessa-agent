# Shared port tests

A port has a fake and at least one real adapter. One set of tests runs against
all of them, so the fake can't promise what the real one doesn't keep. Several
crates already do this. Copy them; there is no helper crate to depend on.

```text
  the port's crate                             the adapter's crate
  application/                 the trait       src/            the real adapter
  application/contract_tests.rs                tests/          runs the contract
     trait StoreHarness        "make me one"        against its harness
     fn store_contract(&dyn StoreHarness)
  the fake
```

## Write one

1. **The contract.** In the crate that owns the port, add
   `application/contract_tests.rs` with one public function per port. It holds
   every case that any adapter must pass.
2. **Make me one.** When a case needs a fresh, second or reopened instance, the
   function takes a small trait that makes it, as `StoreHarness` does. When one
   instance is enough, it takes the port itself.
3. **The feature.** Put the module behind a `contract-tests` cargo feature, so
   no build that ships has it:

   ```toml
   [features]
   contract-tests = []

   [dev-dependencies]
   nessa-secrets = { path = ".", features = ["contract-tests"] }
   ```

   ```rust
   #[cfg(feature = "contract-tests")]
   pub mod contract_tests;
   ```

4. **Run it on each.** The owning crate runs it on its fake. An adapter in
   another crate names the port's crate with the feature in
   `[dev-dependencies]` and runs the same function there.

[`nessa-secrets`](../../crates/nessa-secrets/src/application/contract_tests.rs)
is the example: one contract, run on
[memory, SQLite and Postgres](../../crates/nessa-secrets/tests/contract.rs), and
in nessa-kms-aws on its key service. The session port's
[contract](../../crates/nessa-agent-engine/src/agent_execution/sessions/contract_tests.rs)
has a second function for stores that outlive the process. It takes a trait that
breaks the real medium, so SQLite and Postgres show what an interrupted write
leaves. Its memory store is in an adapter crate, which runs the contract on it.

When the fake and the real adapter live in the port's own crate, gate the module
on `any(test, feature = "contract-tests")` instead of naming the crate in its own
`[dev-dependencies]`: the crate's unit tests see it, and another crate's tests
take the fake by the feature. nessa-conversation does this for remembered rules
and waiting reviews, and nessa-gateway's tests use its
[fake](../../crates/nessa-conversation/src/application/stand_ins/permission_rules.rs).

Agent programs have this too, behind the engine's existing `test-support` feature: one
[contract](../../crates/nessa-agent-engine/src/agent_execution/providers/contract_tests.rs)
runs on the engine's
[`StandInAgent`](../../crates/nessa-agent-engine/src/agent_execution/providers/stand_in.rs)
and on every program nessa-acp runs. A test that needs an agent takes the
stand-in, and tells it which turn stalls, dies, is unreadable or loses its answer.
The engine names itself in its own `[dev-dependencies]` because its tests are a
separate program, which `any(test, …)` does not reach.

## What goes in the contract, and what doesn't

- In it: what the caller relies on. A write can be read back, a stale guard is
  refused, two writers don't both win, a second open sees the first one's work.
- Not in it: failures only a fake can produce on demand. Those are tests of the
  caller, with a fake that can break.

## A fake that can break

A fake that only succeeds hides the paths that matter. Give it one place that
decides whether the next call breaks, and how. These two are worth copying:

- [`Faults` in nessa-copies](../../crates/nessa-copies/src/stand_ins/faults.rs)
  breaks the nth call, the next few or every one: refused, malformed, slow,
  arriving late, hanging before or after the work, or done with the answer lost.
- [`Faults` in nessa-docs](../../crates/nessa-docs/src/stand_ins/faults.rs) is a
  short queue of faults, with a gate that holds a slow call until the test lets
  it go.

Let a slow call wait on `nessa_timer::clock` or on a gate the test holds, so the
test takes no real time.

Neither of these two fakes runs a shared contract yet. The crates above have
the contract and simpler fakes. A new port has both.
