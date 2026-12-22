# The account key

## User intent

My things in Nessa Cloud can be opened only by me and the people I share them
with. A new computer, browser or server of mine gets in when I say so on one I
already use, and both show the same number. If I lose every device, my recovery
code still gets me in.

The formats and the service's own rules are in the
[keys contract](https://github.com/nessalabs/nessa-pages/blob/build/nessa-cloud/contract/keys/keys.md).
This file holds what the gateway decides. The charts and models are in
[Let a new device into the account key](../../../docs/state/services/gateway/account-device-approval.md),
[Keep and replace the account key](../../../docs/state/services/gateway/account-key-keeping.md),
[Turn server access on and off](../../../docs/state/services/gateway/account-key-choices.md),
[Which of your devices the others trust](../../../docs/state/services/gateway/account-device-trust.md) and
[Whose key an artifact key is locked for](../../../docs/state/services/gateway/account-key-people.md).

## Requirements

- **ACCTKEY-001** [provable]: A device lets another one in only after the person entered the number shown on it, before the approval ends, and only with the key and nonce that fit the promise it kept.
  Proof: `proof_acctkey_001`
- **ACCTKEY-002** [provable]: Each device keeps the first value it reads from the other and never takes a second.
  Proof: `proof_acctkey_002`
- **ACCTKEY-003** [provable]: A new device counts as in only after the person confirmed on it, and only with a secret that gives the public key it was answered with.
  Proof: `proof_acctkey_003`
- **ACCTKEY-004** [model]: A dishonest service never gets the account secret, and never makes a new device join an account of its own, restarts included. It gets no more guesses at a number by ending approvals early.
  Model rules: gateway-account-device-approval#OnlyTheNewDeviceIsLetIn, gateway-account-device-approval#NeverInAStrangersAccount, gateway-account-device-approval#InMeansLetIn, gateway-account-device-approval#FewGuesses
- **ACCTKEY-005** [model]: Two devices making the first key at once end with one key, and a crash or a lost answer never leaves a stored key nobody can go on from.
  Model rules: gateway-account-key-keeping#OneFirstKey, gateway-account-key-keeping#SomebodyCanGoOn
- **ACCTKEY-006** [provable]: A device never accepts a record older than the newest it has seen, nor another one in its place, and a different public key only as a next version.
  Proof: `proof_acctkey_006`
- **ACCTKEY-007** [model]: A device that was shut out stays out until it is let in again, whatever the order of changes and also when the service kept a change it never stored. No device decides on an older record, or forgets how far it had come when it is shut out.
  Model rules: gateway-account-key-keeping#ShutOutStaysOut, gateway-account-key-keeping#NeverDecidesOnOlder, gateway-account-key-keeping#NeverForgetsHowFar
- **ACCTKEY-008** [provable]: The vault's "needs locking again" mark is cleared only when the stored record holds this vault's code. A marked vault never takes the stored code. Upkeep always comes to rest.
  Proof: `proof_acctkey_008`
- **ACCTKEY-009** [provable]: Locking an artifact's keys again always ends with one key version, locked for the newest account key and with servers exactly when they are wanted, and never removes a version a copy still uses.
  Proof: `proof_acctkey_009`
  Required scenarios: a-key-another-device-replaced-meanwhile-is-not-replaced-again
- **ACCTKEY-010** [model]: A new recovery code is never lost to an older one, offline or after a crash, and a vault without the mark has a code the cloud has held.
  Model rules: gateway-account-key-keeping#UnmarkedMeansStored, gateway-account-key-keeping#NewCodeIsKept
- **ACCTKEY-011**: Both devices show the same six digits. The new one is in only after the person entered them on both, within ten minutes. Either side can stop. Restarts, lost answers and slow answers lose nothing.
  Required scenarios: both-devices-show-the-same-number-and-the-new-one-gets-in, a-wrong-number-lets-nobody-in, an-approval-ends-after-ten-minutes, either-side-can-stop, restarts-and-lost-answers-do-not-break-an-approval, a-device-let-in-twice-or-again-keeps-working, waiting-work-is-told-when-the-key-is-ready-and-when-it-is-gone, both-sides-end-an-approval-on-their-own-clock, an-approval-another-device-answered-is-not-shown, a-device-that-was-shut-out-forgets-its-approvals
- **ACCTKEY-012**: When the service swaps a key, a device's signing key or an answer, the numbers differ or no number is shown. A record of a stranger's account is refused even after the numbers matched. An approval is trusted once and ends by itself.
  Required scenarios: a-swapped-key-changes-the-number, a-swapped-signing-key-changes-the-number-or-shows-none, a-key-that-breaks-its-promise-is-never-shown-a-number, a-strangers-account-is-refused-after-the-numbers-matched, a-promise-or-name-of-another-shape-is-not-kept, a-finished-approval-is-not-trusted-a-second-time, an-approval-that-met-a-stranger-ends-by-itself
- **ACCTKEY-013**: The first account key needs a recovery code. Two devices making it at once end with one. A crash at any write, or a lost answer, still ends in a key this device can use.
  Required scenarios: the-first-key-needs-a-recovery-code, two-devices-making-the-first-key-end-with-one, a-crash-at-any-write-or-answer-leaves-a-key-to-go-on-from
- **ACCTKEY-014**: With every device lost, only the person's recovery code gets a new device in. Another computer takes the person's one code when its vault was just opened. A new code replaces the old one through crashes and offline times.
  Required scenarios: losing-every-device-takes-the-recovery-code, a-second-computer-takes-the-persons-one-code, a-new-code-replaces-the-old-one-through-crashes-and-offline-times
- **ACCTKEY-015**: Removing a device makes a new account key. The removed device drops what it holds at its next contact and can't open keys made later. The last device can't be removed. Each attempt uses its own new secret.
  Required scenarios: a-removed-device-is-out-and-things-made-later-stay-closed-to-it, a-crash-while-removing-a-device-finishes-with-one-new-key, the-last-or-an-unknown-device-is-not-removed, a-removal-the-service-held-back-helps-no-device-removed-later, a-removed-device-drops-the-key-when-the-audit-is-full
- **ACCTKEY-016**: An older, unsigned, missing or strange record changes nothing on a device that is in, and gives a device that was shut out no older start.
  Required scenarios: an-old-or-strange-record-is-refused, a-device-that-was-shut-out-does-not-start-from-an-older-record, another-record-in-the-place-of-an-accepted-one-is-refused, a-device-that-joins-again-does-not-start-from-an-older-record, an-answer-with-another-change-is-not-taken
- **ACCTKEY-017** [model]: A shared key opens for the person it is locked for and nobody else. A replaced key goes on to the people who still have access, for the key the signed list names. No device takes a new person on the service's word unless the person here shares with them. A person whose key changed without a signature from the old one is not shared with until the person here enters the new code they compared. A person taken off stays off: that is always written, and a device refuses an older list or another one in the place of one it accepted. Nobody is taken back to a key they left behind, and one person's trouble never stops the others.
  Model rules: gateway-account-key-people#ComparedStays, gateway-account-key-people#NothingInvented, gateway-account-key-people#TakenOffStaysOff, gateway-account-key-people#SharedMeansLocked, gateway-account-key-people#NeverGoesBack
  Required scenarios: a-shared-key-opens-for-the-person-and-nobody-else, people-keep-access-when-keys-are-replaced-and-leave-when-removed, a-person-whose-key-was-swapped-is-not-shared-with-until-trusted-again, sharing-twice-leaves-one-entry-and-both-see-the-same-code, a-key-the-service-made-or-changed-is-never-used, a-persons-next-key-counts-only-when-the-old-one-signed-it, a-key-that-only-pretends-to-follow-is-not-shared-with, another-device-never-locks-a-shared-key-for-a-key-the-service-made, a-late-answer-never-replaces-a-person-trusted-meanwhile, a-code-that-does-not-fit-is-refused-for-a-person-already-known, sharing-after-trusting-the-right-key-locks-for-the-right-key, sharing-never-signs-a-person-back-who-was-taken-off, an-older-key-of-a-person-changes-nothing, a-person-two-devices-know-by-different-keys-is-left-out, a-friends-next-key-is-followed-from-the-list, taking-a-person-off-is-written-also-when-the-list-does-not-name-them, another-list-in-the-place-of-an-accepted-one-is-refused, a-run-never-goes-on-from-an-older-list, a-persons-entry-never-goes-back-to-a-key-they-left, a-person-stays-when-this-device-can-not-say-whether-they-still-read, a-removed-device-never-puts-back-a-person-taken-off-with-the-new-key, a-run-never-signs-back-a-person-taken-off-while-it-waited, a-person-with-an-unusable-key-is-left-out-and-stops-nothing, a-full-store-of-people-stops-no-key-from-being-replaced, an-answer-with-another-signature-is-never-taken, sharing-again-never-goes-back-to-a-key-the-person-left, a-named-version-is-the-one-that-was-asked-for, a-list-is-read-again-when-a-newer-one-was-noted-meanwhile, sharing-never-puts-an-older-key-in-the-place-of-one-it-can-not-check, a-shared-list-is-read-again-when-a-newer-one-was-noted-meanwhile, a-named-version-is-not-another-list-than-the-one-seen, a-change-is-not-done-when-another-list-was-seen-in-its-place, nobody-is-added-to-a-key-that-still-has-to-be-replaced, a-newer-key-this-device-kept-is-not-given-up-for-the-one-on-the-list, a-key-the-person-replaced-while-sharing-waited-is-not-locked-for, a-person-is-not-trusted-again-while-a-list-with-them-is-sent, a-list-opened-only-by-its-version-is-noted-too
- **ACCTKEY-018**: Nothing is asked, sent or kept while the vault is locked or nobody is signed in, and nothing is sent when the audit can't be written. An answer that arrives after signing out is dropped. What a device does by itself is on record too, with how it ended.
  Required scenarios: nothing-happens-while-locked-signed-out-or-unaudited, signing-out-while-waiting-keeps-nothing-for-the-next-person, an-answer-after-signing-out-gives-no-key-and-keeps-nobody, work-that-ends-after-signing-out-settles-nothing, what-a-device-does-by-itself-is-on-record-with-its-outcome, a-list-of-people-is-not-told-after-signing-out, approvals-are-not-told-after-signing-out, nothing-is-removed-after-the-vault-was-locked, no-approval-is-answered-or-kept-while-the-audit-is-full, nothing-is-sent-when-the-vault-locks-after-the-audit, late-work-of-the-person-before-does-not-take-back-that-the-key-is-ready, a-key-is-not-given-when-the-person-signs-out-while-the-list-is-noted, a-person-is-not-kept-after-signing-out-while-the-audit-was-written, no-key-is-given-after-signing-out-or-locking-while-the-outcome-is-written
- **ACCTKEY-019**: Turning server access on reaches every artifact key. Turning it off makes a new account key and gives each artifact key a new version without servers, and removes the old one only when nothing uses it. From then on nothing goes to the servers, and no device hands out a key they can open. Any device can finish it, and keys that fail do not stop the others. Work that uses a key is told when keys were replaced.
  Required scenarios: server-access-reaches-every-key-and-leaves-with-a-new-one, a-version-a-copy-still-uses-is-never-lost, a-choice-made-while-keys-are-locked-again-is-not-lost, a-key-the-servers-can-open-is-not-given-out-once-access-is-off, a-key-made-while-access-is-turned-on-reaches-the-servers, a-device-that-gets-in-finishes-what-a-lost-one-started, one-key-that-fails-does-not-stop-the-others, an-old-list-does-not-bring-back-a-key-the-servers-had, nothing-more-goes-to-the-servers-once-access-is-off, a-run-that-missed-a-key-does-not-count-as-finished, keys-that-always-fail-do-not-keep-the-others-waiting, open-work-is-told-when-its-key-is-replaced-on-every-device, a-run-sends-no-key-to-the-servers-after-off-was-done, making-a-key-sends-nothing-to-the-servers-after-off-was-done, a-key-made-while-access-went-on-reaches-the-servers-when-the-audit-fails, a-key-the-service-hid-from-a-run-is-not-forgotten, a-choice-made-on-another-device-stops-a-run-here
- **ACCTKEY-020**: One key id gives one artifact key, through crashes, races and two devices asking. The caller picks the id and keeps it. While keys are being replaced, the old one is not handed out for new things. Removing a key removes every version. A key is for copies or for a page, never both.
  Required scenarios: one-key-id-gives-one-key-through-crashes-and-races, a-race-for-the-first-version-ends-with-the-stored-key, a-key-made-while-access-was-turned-off-is-made-again, a-key-for-copies-never-opens-as-a-key-for-a-page, a-key-for-copies-never-opens-as-a-page-through-an-earlier-version, a-new-key-with-another-signature-is-never-taken, a-key-the-service-hides-is-not-made-again
- **ACCTKEY-021**: A copy counts as the owner's only when the owner's account key signed exactly those words. While keys are being replaced, the owner's device also accepts the versions since it last finished. Once it finished, only the newest counts, so a removed device can sign nothing more: no copy, no key, and nobody it adds to one. An older signature is not an answer: the copy still waits to be signed again.
  Required scenarios: a-copy-is-the-owners-only-when-the-owner-signed-those-words, a-removed-device-signs-nothing-once-its-removal-is-finished, a-run-for-an-older-account-key-never-brings-old-signatures-back, a-removed-device-can-not-make-a-key-for-the-owner, a-removed-device-can-not-add-a-person-to-a-key, a-list-of-a-removed-device-does-not-block-the-real-key, a-named-version-of-a-removed-device-does-not-open, an-earlier-version-a-page-still-uses-keeps-opening, an-earlier-version-a-removed-device-signed-opens-only-for-a-page-in-use, a-run-that-ends-late-settles-nothing-for-a-newer-account-key
- **ACCTKEY-022** [provable]: A device answers at most eight approvals in its own ten minutes, whatever the service says about them.
  Proof: `proof_acctkey_022`
  Required scenarios: ending-approvals-early-gives-the-service-no-more-guesses
- **ACCTKEY-023** [model]: A choice that failed, on this device or another, can't come back after the person made the opposite one: server access that was turned off stays off, and a device that was turned away stays out. A choice is done only when the change this device wrote is stored. Artifact keys count as finished only for the record they were locked for.
  Model rules: gateway-account-key-choices#ChoiceStays, gateway-account-key-choices#NothingSentAfterOff, gateway-account-key-choices#ServersCannotOpenNewThings, gateway-account-key-choices#SettledMeansLocked
  Required scenarios: a-choice-that-failed-can-not-come-back-after-the-opposite-one, a-device-turned-away-after-a-failed-yes-stays-out, a-failed-yes-can-be-taken-back-after-the-service-calls-the-approval-closed, a-failed-yes-can-be-taken-back-after-ten-minutes, off-on-another-device-also-stops-an-on-that-failed-here, on-also-stops-an-off-that-failed-on-another-device, a-failed-yes-is-over-once-the-account-key-changed, a-yes-is-not-sent-for-a-key-it-was-not-noted-for, no-more-yeses-are-sent-than-can-be-noted, off-is-written-also-after-the-service-said-that-something-changed, off-is-written-also-when-another-device-changed-something-first, turning-away-is-written-also-after-something-changed, a-removal-is-written-also-after-something-changed, a-yes-is-written-also-when-the-device-is-named-already
- **ACCTKEY-024** [provable]: A device trusts the devices whose number the person compared on it, and whoever those introduced, one after the other. A lock whose name, signing key or sealing key nobody it trusts signed for counts for nothing.
  Proof: `proof_acctkey_024`
  Required scenarios: a-lock-somebody-changed-is-not-trusted, devices-learn-of-each-other-through-the-one-that-let-them-in, a-comparison-stays-when-another-device-writes-first
- **ACCTKEY-025** [model]: Removing a device locks the new account key only for devices the remover trusts without the removed one, so no device a thief wrote into the record with a stolen one survives it. A device that vanished from the record without a new version is still listed and can still be removed. A device can't remove itself when it knows no other. A record with two locks for one device is refused. A device introduces only itself and those the person compared on it. A comparison ends once the device is no longer in the record. Every other change keeps the devices. The history names each device that was left out.
  Model rules: gateway-account-device-trust#ThiefIsOut, gateway-account-device-trust#TheirOwnStay, gateway-account-device-trust#NobodyHides
  Required scenarios: a-stolen-devices-own-devices-leave-with-it, a-comparison-ends-when-the-device-is-removed-anywhere, a-device-the-remover-does-not-know-is-let-in-again, nobody-passes-on-a-device-they-only-heard-of, turning-servers-off-keeps-every-device, a-device-that-hides-itself-can-still-be-removed, a-second-lock-for-one-device-is-refused, a-device-that-removes-itself-says-who-else-was-left-out, a-device-that-knows-no-other-cannot-remove-itself

## Known limits

- A device that got in with only the recovery code is a stranger to the others. When one of them removes a device, it is left out too and has to be let in again, with the number.
- An introduction has no end. With two stolen devices, the second can write the first one back after it was removed, with an old introduction from a device that is still trusted. Whoever trusts that device then trusts the first one again.
- A thief who holds a stolen device can put a recovery code of their own into the record, or one that nothing can be locked for. A removal then locks the new key for that code, or fails until the person makes a new recovery code. They can also make a new account key without their own device in it, which looks like a removal on another device. All three end when a new version needs the person's recovery code, which the contract asks for since nessa-pages#53 and this crate takes next.
- Someone who gets in with only the recovery code can't tell a swapped account key from the real one until their old things fail to open. The contract accepts this.
- The first time you share with a person, the service tells you their key. It is kept from then on. If it was a wrong one, what you shared until you compared codes stays open to the service.
- Only the device where you said yes to another one can take a failed yes back before that one shows up in the list.
- Nessa's servers may have seen a key they were given. Turning server access off protects what is made or sealed again afterwards.
- A device follows at most 256 new versions of an account key at once, for at most a minute. One that was away for longer is let in again.
- A device answers eight requests in ten minutes. A ninth person asking is not shown, and nobody is told why.
- A device that was just let in accepts signatures from every earlier account key version until it has finished locking the keys again.
- Someone added on a device that had not yet heard of a new account key is left out again when the keys are locked. They have to be added again.
- An earlier version of a page's key keeps opening after the account key changed, because the page still uses it. New things never use it.
- A person who reads a page can't open it with an earlier version of its key after the owner's account key changed. The page has to be published again with the newest one.
- When the list names a newer key for a person than the one this device keeps, and the service doesn't show how they belong together, the person here has to stop sharing and share again.
- A service can hide the newest record from a device, or show two devices different ones. Each device keeps to what it accepted.
- No Nessa app offers starting over with a new account key when every device and the code are lost (KEYS-013). Devices of the old account refuse the new one.

## Plan

- [x] `formats` The locks, signatures and numbers, held to the contract's test values, in `nessa-cloud-sealing`.
- [x] `models` Five TLA+ models with their controls.
- [x] `rules` The decisions, without any I/O, in `nessa-account-key-core`.
- [x] `service` What runs them, the calls to the key service and a stand-in for it, in `nessa-account-key`.
- [ ] `gateway` The saved state in the vault, the `accountKey.*` methods, audit and wiring.

## Adversarial review

Round 1, at f27bc669, by a fresh reviewer and Codex: 18 findings, all in how
the pieces were joined. The structural causes were three. Facts a device could
read from the signed record were kept as flags of its own (`keys_left`, the
unsent change). The service's word that something is over freed what the device
itself has to count. A check made before a call was used after it. The record
now decides, counts run on the device's own clock, and every result is checked
against the session it started in. Both models gained these cases first.

Round 2, at b2cd016b4, by a fresh reviewer: 12 findings. One cause was behind
most of them. A change that failed here was treated as gone, although the
service can keep it, store it later, or show it to an older key. The third
model came out of that: the opposite choice is always written, turning access
off makes a new account key, a run asks before every step, and "finished" names
the record and the doubts it was for. The other cause was two ways to follow a
chain of keys, one weaker than the other. There is one now.

Round 3, at 65c934048, by a fresh reviewer and Codex: 13 findings. After three
rounds the structure changed instead of the single places:

- Whether the vault, the person and the audit still allow a call was asked by
  hand at each place, and some places forgot. Every call now goes through one
  type that asks before and after, and a call that changes something can't be
  written without proof of its audit record.
- Whether a failed choice may still land had two owners. Nobody tries to know
  it now: every choice is written.
- Whose key a person's entry has was known only to the device that shared. The
  signed list says it now, for every device. The contract gained that field.
- The newest list seen was the caller's to remember. The device remembers it.
- Looking whether the servers may have a key, and giving it, were two steps.

Round 4, at 07b803dd6, by a fresh reviewer and Codex: 7 findings. No single
type stood for "a signed list this device accepted", so a check made on one
reading did not hold for the next. There is one now. Only the place that checks
the owner, the version, the signature and whose signature counts can make it,
and only it can be replaced or changed. A choice also counted as done when
another change came first. It is written now until it is stored. Waiting on the
vault's own storage goes through the same guard as calls to the service. The
models had neither case, and gained both first.

Round 5, at 23ddabe71: Codex found nothing. A fresh reviewer had 9 findings.
What was accepted proved one reading, but too little was carried to the next
one: not which account key had signed it, what it was for, or whose key an
entry named. That is kept and compared now. A change takes the list, holds it
until its own next one is noted, and takes people only from it. Two smaller
causes were separate: a friend's unusable key stopped every replacement, and
one yes was not written. The model gained the removed computer's own lists, and
the wait between reading and signing. One finding, a reader and a page's
earlier key, is a known limit. One, a removed computer's key for a copy, is a
rule for whoever connects the copies, in the crate's README.

After round 5, at d4cc4bc66: Codex had one finding. The wait for the audit's
last record was the one wait that nothing looked back from, so a key could be
given after signing out. Every recorded action now looks again when its record
is written, in the one place that writes it.

Then, at 7b8da5380: Codex had one finding. A key read before a wait was used
after it without looking whether the person had replaced it meanwhile. It is
looked up again now, and a key is replaced only while no list is being changed.

Then, at d031153ed: Codex had one finding. A list opened by its version was
checked against what the device had seen and not noted itself. Every list a
device accepts is noted now, by the one function that decides whether it stands.

## Verification

- Kani proofs in `crates/nessa-account-key-core/src/*_proofs.rs`.
- TLC on the five models, and every control in `scripts/state-docs/probes/`.
- `crates/nessa-account-key/tests/approval.rs`, `keeping.rs`, `interruptions.rs`, `accepted_lists.rs`, `changing_lists.rs` and `devices.rs` run whole devices against the stand-in key service. `directory.rs` holds the stand-in and the HTTP calls to the same answers.
