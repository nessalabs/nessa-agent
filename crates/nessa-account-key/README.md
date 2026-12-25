# nessa-account-key

The person's account key on this device. The rules are in
[account-key.md](../../design/features/gateway/account-key.md), and the pure
decisions in `nessa-account-key-core`.

| You need to | Use |
|---|---|
| Lock something new | Pick a key id with `new_id` and save it, then `AccountKeys::artifact_key_for`, with what the key is for, and `nessa_cloud_sealing::seal_content` |
| Open something locked | `AccountKeys::open_artifact_key`, for its newest version or a version you name |
| Give someone access, or take it back | `share_artifact_key`, `stop_sharing_artifact_key` |
| Show who has a key, and the code to compare with a person | `people_with_key`, `check_code` |
| Sign or check a cloud copy | `sign_copy`, `copy_is_signed` |
| Drop a key once nothing uses it | `remove_artifact_key` |
| Trust a person whose key changed | `trust_person_again`, with the code the two people compared |
| Wait for the key | `ready`: the account key version, or nothing while locked, signed out or not let in |
| Notice that keys were replaced | `keys_replaced`: moves after each one, and once every key was checked. Then ask again for the keys in use |
| Let a device in | `ask_to_be_let_in` and `confirm_number` there, `approvals` and `let_in` here |
| Finish what a change left | `keep_up`, until it rests |
| Run all this in a gateway | `AccountKeeper::run` once, `AccountKeeper::change` for what a person asks, and `AccountKeeper::keys` for the rest |
| Work for whoever is signed in | `SignedIn::pass`, then `Pass::holds` before the first write, and keep the `Holding` until the last. Do anything that waits inside `while_it_lasts`, and ask `may_go_on` between two steps |
| Sign somebody out | `SignedIn::ends`, which waits for who holds a pass, then change the vault, then `SignedIn::changes`, also when the vault could not be changed |

`artifact_key_for` can be asked again with the same id and gives the same key. It answers
`KeyChanging` while keys are being replaced: wait for `keep_up` and ask again.
`copy_is_signed` answers the same for a copy that still waits to be signed again.
A key is for copies or for a page (`KeyUse`), and opens only as what it was made for.

A person whose key changed gives `PersonChanged` with the new code to compare.

`check_code` follows Signal's numeric fingerprint: SHA-512, 5,200 rounds, 30 digits.

What a caller supplies is in `application/ports.rs`:

- `KeyServices`: a connection to the key service for one signed-in person. `infrastructure/http.rs`
  has the real one, and takes the token from the `Holding` it was made for.
- `SignIns`: the sign-in in the vault, for `SignedIn`. `ServiceAccesses` gives the token to live
  documents, which hold no pass yet.
- `EncryptedStore` (`infrastructure/sqlite.rs`) is the real `KeptStore`, `PeopleStore` and `KeysSeen`,
  `VaultCodes` the real `RecoveryCodes`.
- `KeysSeen`: the newest version, revision, signer and signature seen of each artifact key. Saving keeps
  the newer of the two, whatever the order, in one step, and answers with what is kept.
- `KeptStore`, `PeopleStore`, `RecoveryCodes`: the vault. `PeopleStore::trust` writes only when
  what it holds is still what the caller read.
- `LockedCopies`: the copies in the cloud. Sealing or signing one again must be safe to repeat, and must
  first ask `copy_is_signed` about the copy as it is. The key it was sealed with can be one that
  only a removed device signed.
- `KeyReaders`: whether a person still has access when a key is replaced. `NotKnownHere` is for a
  key this device has no say on, and the person stays. After an error the key stays as it is until
  someone can tell.

`keep_up` costs O(k + c) calls for k artifact keys and c copies after a change, one of
them before each step to ask whether it is still wanted, and one call when nothing is left. Following a person's key costs one call per version
missed, at most 256.

Tests use `StandInKeyService` (feature `stand-in`). `directory(account)` gives one
device's connection. `fail_next` makes calls fail, `tell` makes the service lie, and
`hold_answers` keeps an answer back.

Sharing and taking back take an `Initiator`: the person who did it, or `Upkeep` for what an app
does by itself.

Inside, every call to the key service and to the vault goes through `Line`. It checks that the vault is
still open and the same person signed in, before the call and after it. A call that
changes something takes a `Recorded`, which only `audited` hands out.
A signed list of an artifact key becomes a `List` only in `lists.rs`, after every check, and
only a `List` can be replaced or changed.
