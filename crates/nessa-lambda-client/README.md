# nessa-lambda-client

A Rust client for [Lambda's cloud API](https://docs.lambda.com/api/cloud),
which has no official one. It covers what renting machines needs: instance
types, images, instances, launch, restart, terminate, SSH keys and filesystems.
Teams, API keys, audit events and firewalls are not covered.

```rust
let lambda = LambdaClient::new(LAMBDA_API, Pace::default())?;
let types = lambda.instance_types(key).await?;
let id = lambda.launch(key, &Launch::new("us-west-1", "gpu_1x_a10", "my-ssh-key")).await?;
lambda.terminate(key, &[&id]).await?;
```

- The API key is given with each call, so a changed key is used at once. It goes
  only to an `https` address, or to this computer.
- Calls keep Lambda's pace: one a second, one launch every 12 seconds. Share one
  client for one account.
- An error says what a retry may assume. `NotDone`: nothing changed. `MaybeDone`:
  it may have happened, so look before asking again, because Lambda has no
  idempotency key. `Refused`: Lambda said no, and `reason()` says why.
- It knows nothing about Nessa's groups or jobs: those are in `nessa-compute`.
  Its only Nessa dependencies are the clock and the address check.
