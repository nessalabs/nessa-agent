# Nessa Cloud's key formats

The exact bytes of every lock, sealed part, signature and approval number in the
[keys](https://github.com/nessalabs/nessa-pages/blob/build/nessa-cloud/contract/keys/keys.md),
[devices](https://github.com/nessalabs/nessa-pages/blob/build/nessa-cloud/contract/devices/devices.md) and
[inbox](https://github.com/nessalabs/nessa-pages/blob/build/nessa-cloud/contract/inbox/inbox.md) contracts.
It has no storage, no network and no rules about who may do what.

| File | Holds | Library |
|---|---|---|
| `src/secrets.rs` | The four kinds of 32 secret bytes. They are wiped from memory and never printed | `zeroize` |
| `src/account.rs` | The lock pair and signing pair made from an account secret | `ring`, `ed25519-dalek`, `hpke` |
| `src/locks.rs` | Locking an account secret, an artifact's key or the answer to a sign-in to somebody's public half | `hpke` (RFC 9180) |
| `src/webhook.rs` | Padding a webhook and locking it to a computer's public half | `hpke` (RFC 9180) |
| `src/content.rs` | Sealing and opening an artifact's parts | `ring` (AES-256-GCM) |
| `src/statements.rs` | The bytes an account key and a device sign, and the promise of a sign-in | `ring` (SHA-256) |
| `src/ids.rs` | Ids made of random bytes | |
| `src/approval.rs` | The promise and the six digits two devices show | `ring` (SHA-256) |

`tests/vectors.rs` holds each of them to the contract's own test values, including
values that must not open. A lock opens only for the purpose it was made for: the
account, the version and the holder are part of it.

The contract also has a lock made from a long password. Nothing makes or opens one
yet, so it is not here. Its signature is still read, because a record may hold one.

A phone's introduction to a computer is signed here too, but no service reads it, so
the contracts don't have it. `tests/introduction.rs` holds its exact bytes: phones and
computers of different versions share them.

Random bytes come from the caller's `Entropy`, and nothing is made when it fails.

The recovery code's key pair is not here either: the vault owns the code and
everything made from it. This crate takes only its public half, or its private half
to open a lock.

Text that comes from a service has no size limit here. Whoever reads it from the
network holds it to the contract's limits first. An opened webhook is plain bytes:
whoever opens it checks their shape.
