# Nessa Cloud's locks and signatures

The exact bytes of every lock and signature between a device and Nessa Cloud, in the
[devices](https://github.com/nessalabs/nessa-pages/blob/build/nessa-cloud/contract/devices/devices.md) and
[inbox](https://github.com/nessalabs/nessa-pages/blob/build/nessa-cloud/contract/inbox/inbox.md) contracts.
It has no storage, no network and no rules about who may do what. What Nessa Cloud
keeps at rest is encrypted there, not here.

| File | Holds | Library |
|---|---|---|
| `src/secrets.rs` | A device's two kinds of 32 secret bytes. They are wiped from memory and never printed | `zeroize` |
| `src/device_keys.rs` | The public halves of a device's keys, and signing and checking as a device | `ring`, `ed25519-dalek`, `hpke` |
| `src/locks.rs` | Locking the answer to a sign-in to the device that asked | `hpke` (RFC 9180) |
| `src/webhook.rs` | Padding a webhook and locking it to a computer's public half | `hpke` (RFC 9180) |
| `src/statements.rs` | The bytes a device signs, and the promise of a sign-in | `ring` (SHA-256) |
| `src/ids.rs` | Ids made of random bytes | |

`tests/vectors.rs` holds each of them to the contract's own test values, including
values that must not open. A lock opens only for the purpose it was made for.

A phone's introduction to a computer is signed here too, but no service reads it, so
the contracts don't have it. `tests/introduction.rs` holds its exact bytes: phones and
computers of different versions share them.

Random bytes come from the caller's `Entropy`, and nothing is made when it fails.

Text that comes from a service has no size limit here. Whoever reads it from the
network holds it to the contract's limits first. An opened webhook is plain bytes:
whoever opens it checks their shape.
