# nessa-account-key

The person's account key on this device. The rules are in
[account-key.md](../../design/features/gateway/account-key.md), and the pure
decisions in `nessa-account-key-core`.

| You need to | Use |
|---|---|
| Lock something new | Pick a key id with `new_id` and save it, then `AccountKeys::artifact_key_for` and `nessa_cloud_sealing::seal_content` |
| Open something locked | `AccountKeys::open_artifact_key`, with the newest version and revision you have seen |
| Give someone access, or take it back | `share_artifact_key`, `stop_sharing_artifact_key` |
| Show who has a key, and the code to compare with a person | `people_with_key`, `check_code` |
| Sign or check a cloud copy | `sign_copy`, `copy_is_signed` |
| Drop a key once nothing uses it | `remove_artifact_key` |
| Trust a person whose key changed | `trust_person_again`, with the code the two people compared |
| Wait for the key | `ready`: the account key version, or nothing while locked, signed out or not let in |
| Let a device in | `ask_to_be_let_in` and `confirm_number` there, `approvals` and `let_in` here |
| Finish what a change left | `keep_up`, until it rests |

`artifact_key_for` can be asked again with the same id and gives the same key. Pass the
`KeySeen` it gave last time, or `None` the first time, and save the new one. It answers
`KeyChanging` while keys are being replaced: wait for `keep_up` and ask again.
`copy_is_signed` answers the same for a copy that still waits to be signed again.

A person whose key changed gives `PersonChanged` with the new code to compare.

`check_code` follows Signal's numeric fingerprint: SHA-512, 5,200 rounds, 30 digits.

What a caller supplies is in `application/ports.rs`:

- `KeptStore`, `PeopleStore`, `RecoveryCodes`: the vault.
- `LockedCopies`: the copies in the cloud. Sealing one again must be safe to repeat.
- `KeyReaders`: whether a person still has access when a key is replaced. An error means
  "don't know", and the key stays as it is until someone can tell.

`keep_up` costs O(k + c) calls for k artifact keys and c copies after a change, and
one call when nothing is left. Following a person's key costs one call per version
missed, at most 256.

Tests use `StandInKeyService` (feature `stand-in`). `directory(account)` gives one
device's connection. `fail_next` makes calls fail, `tell` makes the service lie, and
`hold_answers` keeps an answer back.
