# The account key in the app

## User intent

I sign in to Nessa Cloud, open my vault, and the app handles the
[account key](account-key.md) from there. What I start goes on when I close the
window. Signing out or locking the vault stops it.

When the gateway works on the key, and for whom, is modelled in
[When the gateway works on the account key](../../../docs/state/services/gateway/account-key-upkeep.md).
The methods are declared in the [app contract](nessa-cloud-app-contract.md).

## Requirements

- **KEYRUN-001** [model]: Everything is done for the person who is signed in now and for the vault as it was opened. A sign-out counts from the moment the sign-in is deleted, also when its history could not be written.
  Model rules: gateway-account-key-upkeep#WorksOnlyForThePresent
  Required scenarios: a-sign-in-that-changed-while-the-vault-was-read-is-not-used, an-opened-vault-is-read-again, signing-out-ends-what-the-methods-answer-for, a-sign-out-whose-history-failed-still-ends-the-answers
- **KEYRUN-002** [model]: Work a change left is done without a window and without being asked. A failure is tried again later, and one person's failures never hold up the next.
  Model rules: gateway-account-key-upkeep#KnownWorkIsPickedUp, gateway-account-key-upkeep#NeverRushed, gateway-account-key-upkeep#PauseIsForThePresent
  Required scenarios: work-left-by-a-change-is-done-without-being-asked, a-failed-run-waits-and-a-change-cuts-it-short, a-pause-the-service-asked-for-is-kept, the-next-person-does-not-wait-for-the-one-before, a-device-that-asked-gets-in-with-its-window-closed
- **KEYRUN-003** [provable]: Waits grow from 5 seconds to 5 minutes. A pause the service names is kept, up to an hour, whatever happens here.
  Proof: `proof_keyrun_003`
  Required scenarios: each-failure-waits-twice-as-long-up-to-five-minutes
- **KEYRUN-004**: What this device knows is kept in one encrypted database whose key is in the vault. It is read and written only while the vault is open. A new vault starts with none of it, and a damaged file is refused and left as it is.
  Required scenarios: what-a-device-keeps-is-the-same-after-a-restart, nothing-is-kept-in-the-clear, nothing-is-read-or-written-for-an-opening-that-is-over, a-damaged-store-is-refused-and-left-as-it-is, a-new-vault-starts-with-nothing-of-the-one-before
- **KEYRUN-005**: The app can make the key, ask to be let in, let a device in or turn it away, recover, remove a device and list devices. Each refusal has its own code. A second computer takes the person's one recovery code through the window that opened its vault, and through no other window.
  Required scenarios: the-vaults-own-code-and-store-carry-a-device-through, the-code-is-taken-only-for-the-window-that-opened-the-vault, nobody-signed-in-or-a-locked-vault-is-said-as-it-is, a-second-computer-is-let-in-with-the-number-both-show, the-vault-of-a-new-computer-takes-the-persons-code, a-lost-computer-leaves-only-the-recovery-code, each-refusal-has-its-own-code, params-outside-the-contract-are-refused
- **KEYRUN-006**: The same request sent twice makes one change. The same id for something else is refused.
  Required scenarios: the-same-request-makes-one-change, a-request-sent-twice-changes-the-key-once
- **KEYRUN-007**: Nessa's servers are let in only when the person confirmed it in that request.
  Required scenarios: servers-are-let-in-only-when-the-person-said-yes, servers-open-things-only-after-the-person-confirmed
- **KEYRUN-008**: Each change is on record on disk before it is sent and after it ended, with who started it, on which device, for what, and how it ended. No record holds a key, a code or a token.
  Required scenarios: the-history-names-who-did-what-and-holds-no-secret
- **KEYRUN-009**: A device's name comes from the device directory, and only when that device signed it. A directory that is slow, down or silent holds a list up for 3 seconds at most, and the device is then shown by the end of its id.
  Required scenarios: names-never-hold-up-the-list-and-are-asked-for-sparingly, only-names-the-device-signed-are-shown
- **KEYRUN-010**: A list is answered in pages of 50, and reading them all gives each row once.
  Required scenarios: a-list-longer-than-a-page-is-read-once-each
- **KEYRUN-011**: Through the real gateway, a person makes the key, keeps it over a restart, and gets it back with the recovery code after this computer lost it.
  Required scenarios: made-kept-and-recovered

## Decisions

- The key the database is locked with is one vault entry. The vault takes 32
  entries of 16 KiB, and what a device knows about people and lists outgrows that.
- The vault tells nobody that it was opened, so the loop looks every 5 seconds.
  This reads one number in memory.
- Changes run to their end when the window that asked closes. Their record on
  disk would otherwise stop halfway.
- A Linux device is shown as a server, macOS and Windows as a computer.
- Not one change per app method is remembered for ever: the last 256 done
  requests, until the gateway stops. After that the key service's own request ids
  and record revisions stop a change from being made twice.

## Known limits

- Copies in the cloud and shared docs aren't connected yet. Until they are, the
  gateway reports no copies, and nobody loses access to a key that is replaced.
- `accountKey.unlocks` answers `not_available_yet` until the unlock service runs.
- Another computer of the person has a name only while it can be reached through
  linking, because only then it lists itself.
