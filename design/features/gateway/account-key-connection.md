# The account key in the app

## User intent

I sign in to Nessa Cloud, open my vault, and the app handles the
[account key](account-key.md) from there. What I start goes on while the vault
is open. Signing out or locking the vault stops it, and it goes on when I come
back.

When the gateway works on the key, and for whom, is modelled in
[When the gateway works on the account key](../../../docs/state/services/gateway/account-key-upkeep.md).
The methods are declared in the [app contract](nessa-cloud-app-contract.md).

## Requirements

- **KEYRUN-001** [model]: Everything is done for the person who is signed in now and for the vault as it was opened. A change or a list that had to wait is refused when someone else is signed in by then. A sign-in or sign-out counts from the moment it is stored, also when its history could not be written.
  Model rules: gateway-account-key-upkeep#WorksOnlyForThePresent, gateway-account-key-upkeep#ChangesTheAskersOnly
  Required scenarios: a-sign-in-that-changed-while-the-vault-was-read-is-not-used, an-opened-vault-is-read-again, a-change-never-lands-on-the-next-person, a-change-is-not-answered-with-the-next-persons-state, no-list-is-given-after-signing-out-while-names-were-read, signing-out-ends-what-the-methods-answer-for, a-sign-out-whose-history-failed-still-ends-the-answers
- **KEYRUN-002** [model]: Work a change left is done without a window and without being asked. A failure is tried again later, and one person's failures never hold up the next. Who waits for the key hears within 5 seconds that the vault was locked or opened.
  Model rules: gateway-account-key-upkeep#KnownWorkIsPickedUp, gateway-account-key-upkeep#NeverRushed, gateway-account-key-upkeep#PauseIsForThePresent
  Required scenarios: work-left-by-a-change-is-done-without-being-asked, a-failed-run-waits-and-a-change-cuts-it-short, a-pause-the-service-asked-for-is-kept, the-next-person-does-not-wait-for-the-one-before, a-device-that-asked-gets-in-without-being-asked-again, a-locked-and-an-opened-vault-are-told, a-vault-opened-between-two-looks
- **KEYRUN-003** [provable]: Waits grow from 5 seconds to 5 minutes. A pause the service names in any answer is kept for that account, up to an hour. Until then nothing is done by itself, also after a sign-in, a change or an opened vault. A change the person asks for is still tried. A window that reads the state meanwhile gets the last known one, or is refused, without a call.
  Required scenarios: each-failure-waits-twice-as-long-up-to-five-minutes, a-named-pause-outlives-whatever-happens-here, a-run-ends-where-the-service-asked-for-a-pause, a-window-that-reads-during-a-pause-asks-the-service-nothing, a-window-in-a-pause-is-told-what-the-run-found, what-was-known-before-the-vault-locked-is-not-told
  Proof: `proof_keyrun_003`
- **KEYRUN-004**: What this device knows is kept in one encrypted database whose key is in the vault. It is read and written only while the vault is open. A new vault starts with none of it, and a damaged file is refused and left as it is.
  Required scenarios: what-a-device-keeps-is-the-same-after-a-restart, nothing-is-kept-in-the-clear, nothing-is-read-or-written-for-an-opening-that-is-over, a-damaged-store-is-refused-and-left-as-it-is, a-new-vault-starts-with-nothing-of-the-one-before
- **KEYRUN-005**: The app can make the key, ask to be let in, let a device in or turn it away, recover, remove a device and list devices. Each refusal has its own code. A second computer takes the person's one recovery code through the window that opened its vault, and through no other window. The first list after a device asks says that a number is pending, so the app asks again soon.
  Required scenarios: the-vaults-own-code-and-store-carry-a-device-through, the-code-is-taken-only-for-the-window-that-opened-the-vault, nobody-signed-in-or-a-locked-vault-is-said-as-it-is, a-second-computer-is-let-in-with-the-number-both-show, the-vault-of-a-new-computer-takes-the-persons-code, a-lost-computer-leaves-only-the-recovery-code, each-refusal-has-its-own-code, params-outside-the-contract-are-refused
- **KEYRUN-006**: A request that succeeded changes nothing when it is sent again. The same id for something else is refused, also after a failure. A request whose end was not heard can be sent again: it reaches the same end, and says so when it was already there. A change that was sent is never answered as not made, also when the vault locks or the person signs out before its answer.
  Required scenarios: the-same-request-makes-one-change, a-request-sent-twice-changes-the-key-once, a-request-whose-end-was-not-heard-can-be-sent-again, a-key-with-the-other-answer-about-nessa-is-not-the-one-asked-for, an-approval-that-was-carried-out-is-not-called-missing, a-refused-request-does-not-succeed-through-another-device, a-change-that-was-sent-is-never-called-not-made
- **KEYRUN-007**: Nessa's servers, and Nessa's help with getting back in, are let in only when the person confirmed it in that request. Making the key says in the same request whether Nessa may help, and says no when it is left out.
  Required scenarios: servers-are-let-in-only-when-the-person-said-yes, servers-open-things-only-after-the-person-confirmed, nessa-helps-only-after-the-person-confirmed, where-nessa-offers-no-help-no-key-is-made-for-it
- **KEYRUN-008**: Each change is on record on disk before it is sent and after it ended, with who started it, on which device, for what, and how it ended. When the end can't be written, the change is not reported as done and nothing new starts until it is. No record holds a key, a code or a token.
  Required scenarios: the-history-names-who-did-what-and-holds-no-secret, an-end-the-history-could-not-take-is-written-later
- **KEYRUN-009**: A device's name comes from the account's one list of devices. Where a name is only a help, as for a device that asks to be let in, a list that is slow, down or silent holds the answer up for 3 seconds at most, and the device is then shown by the end of its id.
  Required scenarios: names-never-hold-up-an-approval-and-are-asked-for-sparingly, a-device-is-named-as-the-accounts-list-names-it
- **KEYRUN-010**: A list is answered in pages of 50, and reading them all gives each row once. The devices that can open the key come first, in the order they were let in, and then the rest of [the one list](nessa-cloud-devices.md). When the device a page ended with is removed meanwhile, the list starts over.
  Required scenarios: a-list-longer-than-a-page-is-read-once-each
- **KEYRUN-011**: Through the real gateway, a person makes the key, keeps it over a restart, and gets it back with the recovery code after this computer lost it. With the old code they put a new one in its place, and from then on only the new one gets them in.
  Required scenarios: made-kept-and-recovered
- **KEYRUN-012**: The app can remove a computer with the recovery code, put a new code in the place of the old one, with the old one or without it, and say that a replaced key was the person's own. A replaced key and a new code that waits are part of the state it reads.
  Required scenarios: a-computer-is-removed-with-the-code-of-the-vault, a-lost-code-is-replaced-and-the-other-computer-says-yes, a-new-code-with-the-old-one-asks-nobody
- **KEYRUN-013** [model]: Work for the signed-in person holds a pass for that one sign-in, from before its first write until its last. Signing out, or signing in over a sign-in, first gives no new pass, then waits up to 10 seconds for the work that holds one, tells the rest to stop, and only then takes the sign-in away. Signing out also cleans up in the cloud before that. When it can't be taken away, the person stays signed in with a new pass. A pass from before never counts again, also when the same person comes back. A change of the account key or of copying that is refused for that, because it waited its turn or came while somebody was leaving, is on record with the account it was asked for.
  Model rules: gateway-sign-in-door#NothingChangedForAnother, gateway-sign-in-door#HeldSignInStays, gateway-sign-in-door#NoPassWhileItEnds, gateway-sign-in-door#ThePassIsForWhoIsSignedIn, gateway-sign-in-door#SignOutEnds
  Required scenarios: nothing-begins-once-signing-out-has, a-sign-in-read-before-signing-out-gives-no-pass-during-it, a-sign-in-read-before-signing-out-gives-no-pass-after-it, a-sign-out-that-failed-gives-a-new-pass, signing-out-waits-for-work-that-had-begun, work-that-takes-too-long-is-stopped, work-that-never-stops-does-not-keep-anybody-signed-in, who-lets-go-late-does-not-let-go-for-the-next-person, signing-in-over-a-sign-in-ends-it-first, a-change-that-waited-its-turn-is-on-record, leaving-at-any-step-of-making-a-key-ends-it, leaving-at-any-step-of-asking-to-be-let-in-ends-it, leaving-at-any-step-of-upkeep-ends-it, leaving-at-any-step-of-a-new-key-ends-it, leaving-at-any-step-of-a-look-at-the-account-shows-nothing-later, leaving-at-any-step-of-a-change-ends-it-on-record, what-is-asked-while-somebody-leaves-is-refused-and-on-record, signing-out-waits-for-a-key-being-made
  Proof: `proof_keyrun_013`

- **KEYRUN-014**: Copies, shared documents, publishing, building together, usage, the device list, phone introductions and web hooks read the sign-in through its pass. There is no other way to read it: `account_access` and `current_connection` are closed to everything outside `nessa_cloud/application`, so the compiler refuses it. Once signing out has begun none of them begins anything new for that sign-in, what the service has already done is still kept and recorded, and the stream of web hooks closes.
  Required scenarios: nothing-is-listed-once-signing-out-has-begun, no-phone-is-introduced-once-signing-out-has-begun, web-hooks-stop-once-signing-out-has-begun

## Decisions

- The key the database is locked with is one vault entry. The vault takes 32
  entries of 16 KiB, and what a device knows about people and lists outgrows that.
- The vault tells nobody that it was opened, so the loop looks every 5 seconds.
  This reads one number in memory.
- Signing out waits 10 seconds for work under way, because a change of the key
  that was sent and then dropped leaves its history without an end. It doesn't
  wait longer, because the person asked to be signed out.
- Changes run to their end when the window that asked closes. Their record on
  disk would otherwise stop halfway. The window that opened the vault is another
  matter: closing it locks the vault, and the change stops with it.
- A Linux device is shown as a server, macOS and Windows as a computer.
- The last 256 requests are remembered, until the gateway stops. After that a
  request is made again. Making a key or removing a device then answers that it
  exists or is gone. Turning servers off writes one more revision, which is
  wanted: only a newer one stops an earlier choice that is still on its way
  (ACCTKEY-023).

## Known limits

- An end that couldn't be written is kept until the gateway stops. After a
  crash the history shows that change as asked for, with no end.
- Shared docs aren't connected yet. Until they are, nobody loses access to a key
  that is replaced.
- `accountKey.listUnlocks` answers `not_supported` until the unlock service runs.
- A device that is not listed is shown as a computer, because the app contract
  has no word for a kind that is not known.
- Another computer of the person has a name only while it can be reached through
  linking, because only then it lists itself.
