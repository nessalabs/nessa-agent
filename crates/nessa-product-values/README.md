# What a gateway method is

The traits and values every contract crate, gateway handler and client share:
`Method`, `ErrorCode`, `SharedRefusal`, `Applied`, `ProductLane` and `NoParams`.

```text
generated contract ──▶ nessa-product-values ◀── gateway, clients
```

Arrows are compile-time dependencies.

**Admission rule.** No IO, no runtime and none of our own crates. A value belongs
here only when every area needs it. An edit here rebuilds everything that speaks
to the gateway, so one area's params, answers and errors stay in its contract.

`src/generated.rs` comes from the lanes and `sharedErrors` in `protocol/product/manifest.json`,
and from `sharedErrorDetails` in `protocol/product/method-facts.json`.
The rules are in
[method-contract.md](../../design/features/gateway/method-contract.md).
