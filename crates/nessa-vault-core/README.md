# nessa-vault-core

The vault's decisions, with no IO, no clock and no dependencies.

- `protection`: whether a password opens the vault alone, also needs this
  computer's key, or is refused. O(n) in the password for runs, O(n·d) for
  repeats over its d divisors, and one pass over the caller's list of common
  passwords.
- `tries`: what a count of wrong passwords costs in seconds. O(1).
- `recovery_code`: 128 random bits as 28 letters and digits, and back. O(1).

[The ways into the vault](../../docs/state/services/gateway/vault-locks.md) and
[counting wrong passwords](../../docs/state/services/gateway/vault-guesses.md)
own the rules. `nessa-vault` stores and encrypts.
