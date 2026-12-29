# The account key

## User intent

My things in Nessa Cloud can be opened only by me and the people I share them
with, and by Nessa only if I choose that. A new computer, browser or server of mine gets in when I say so on one I
already use, and both show the same number. If I lose every device, my recovery
code still gets me in.

The formats and the service's own rules are in the
[keys contract](https://github.com/nessalabs/nessa-pages/blob/build/nessa-cloud/contract/keys/keys.md).
This file holds what the gateway decides. The charts and models are in
[Let a new device into the account key](../../../docs/state/services/gateway/account-device-approval.md),
[Keep and replace the account key](../../../docs/state/services/gateway/account-key-keeping.md),
[Turn server access on and off](../../../docs/state/services/gateway/account-key-choices.md),
[Which of your devices the others trust](../../../docs/state/services/gateway/account-device-trust.md),
[When somebody replaced the account key](../../../docs/state/services/gateway/account-key-takeover.md) and
[Whose key an artifact key is locked for](../../../docs/state/services/gateway/account-key-people.md).

## Requirements

- **ACCTKEY-001** [provable]: A device lets another one in only after the person entered the number shown on it, before the approval ends, and only with the key and nonce that fit the promise it kept.
  Proof: `proof_acctkey_001`
- **ACCTKEY-002** [provable]: Each device keeps the first value it reads from the other and never takes a second.
  Proof: `proof_acctkey_002`
- **ACCTKEY-003** [provable]: A new device counts as in only after the person confirmed on it, and only with a secret that gives the public key it was answered with.
  Proof: `proof_acctkey_003`
- **ACCTKEY-004** [model]: A dishonest service never gets the account secret, unless the person let Nessa open it (ACCTKEY-035), and never makes a new device join an account of its own, restarts included, unless that device opens things with Nessa's help. It gets no more guesses at a number by ending approvals early.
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
  Required scenarios: a-key-another-device-replaced-meanwhile-is-not-replaced-again
  Proof: `proof_acctkey_009`
- **ACCTKEY-010** [model]: A new recovery code is never lost to an older one, offline or after a crash, and a vault without the mark has a code the cloud has held.
  Model rules: gateway-account-key-keeping#UnmarkedMeansStored, gateway-account-key-keeping#NewCodeIsKept
- **ACCTKEY-011**: Both devices show the same six digits. The new one is in only after the person entered them on both, within ten minutes. Either side can stop. Restarts, lost answers and slow answers lose nothing.
  Required scenarios: both-devices-show-the-same-number-and-the-new-one-gets-in, a-wrong-number-lets-nobody-in, an-approval-ends-after-ten-minutes, either-side-can-stop, restarts-and-lost-answers-do-not-break-an-approval, a-device-let-in-twice-or-again-keeps-working, waiting-work-is-told-when-the-key-is-ready-and-when-it-is-gone, both-sides-end-an-approval-on-their-own-clock, an-approval-another-device-answered-is-not-shown, a-device-that-was-shut-out-forgets-its-approvals
- **ACCTKEY-012**: When the service swaps a key, a device's signing key or an answer, the numbers differ or no number is shown. A record of a stranger's account is refused even after the numbers matched. An approval is trusted once and ends by itself.
  Required scenarios: a-swapped-key-changes-the-number, a-swapped-signing-key-changes-the-number-or-shows-none, a-key-that-breaks-its-promise-is-never-shown-a-number, a-strangers-account-is-refused-after-the-numbers-matched, a-promise-or-name-of-another-shape-is-not-kept, a-finished-approval-is-not-trusted-a-second-time, an-approval-that-met-a-stranger-ends-by-itself
- **ACCTKEY-013**: The first account key needs a recovery code. Two devices making it at once end with one. A crash at any write, or a lost answer, still ends in a key this device can use. When the person makes a new recovery code after a failed try, the next try locks the key for the new code. A failed try that arrives late is still this device's key, and the new code then waits like any other new code.
  Required scenarios: the-first-key-needs-a-recovery-code, two-devices-making-the-first-key-end-with-one, a-crash-at-any-write-or-answer-leaves-a-key-to-go-on-from, a-code-made-after-a-failed-try-is-the-one-that-works, a-failed-try-that-arrives-late-is-still-this-devices-key
- **ACCTKEY-014**: With every device lost, only the person's recovery code gets a new device in. When the record has no place left, it does so with a new account key. Another computer takes the person's one code when its vault was just opened. A new code replaces the old one when the person orders it, through crashes and offline times.
  Required scenarios: losing-every-device-takes-the-recovery-code, a-second-computer-takes-the-persons-one-code, a-new-code-replaces-the-old-one-through-crashes-and-offline-times, the-code-works-with-an-earlier-key-or-every-place-spoiled, a-code-made-without-the-old-one-works-with-every-place-taken
- **ACCTKEY-015**: Removing a device makes a new account key. The removed device drops what it holds at its next contact and can't open keys made later. The last device can't be removed. Each attempt uses its own new secret.
  Required scenarios: long-runs-end-with-everybody-in-and-the-removed-out, a-removed-device-is-out-and-things-made-later-stay-closed-to-it, a-crash-while-removing-a-device-finishes-with-one-new-key, the-last-or-an-unknown-device-is-not-removed, a-removal-the-service-held-back-helps-no-device-removed-later, a-removed-device-drops-the-key-when-the-audit-is-full
- **ACCTKEY-016**: An older, unsigned, missing or strange record changes nothing on a device that is in, and gives a device that was shut out no older start.
  Required scenarios: an-old-or-strange-record-is-refused, a-device-that-was-shut-out-does-not-start-from-an-older-record, another-record-in-the-place-of-an-accepted-one-is-refused, a-device-that-joins-again-does-not-start-from-an-older-record, an-answer-with-another-change-is-not-taken
- **ACCTKEY-017** [model]: A shared key opens for the person it is locked for and nobody else. A replaced key goes on to the people who still have access, for the key the signed list names. No device takes a new person on the service's word unless the person here shares with them. A person whose key changed without a signature from the old one is not shared with until the person here enters the new code they compared. A person taken off stays off: that is always written, and a device refuses an older list or another one in the place of one it accepted. Nobody is taken back to a key they left behind, and one person's trouble never stops the others.
  Model rules: gateway-account-key-people#ComparedStays, gateway-account-key-people#NothingInvented, gateway-account-key-people#TakenOffStaysOff, gateway-account-key-people#SharedMeansLocked, gateway-account-key-people#NeverGoesBack
  Required scenarios: a-shared-key-opens-for-the-person-and-nobody-else, people-keep-access-when-keys-are-replaced-and-leave-when-removed, a-person-whose-key-was-swapped-is-not-shared-with-until-trusted-again, sharing-twice-leaves-one-entry-and-both-see-the-same-code, a-key-the-service-made-or-changed-is-never-used, a-persons-next-key-counts-only-when-the-old-one-signed-it, a-key-that-only-pretends-to-follow-is-not-shared-with, another-device-never-locks-a-shared-key-for-a-key-the-service-made, a-late-answer-never-replaces-a-person-trusted-meanwhile, a-code-that-does-not-fit-is-refused-for-a-person-already-known, sharing-after-trusting-the-right-key-locks-for-the-right-key, sharing-never-signs-a-person-back-who-was-taken-off, an-older-key-of-a-person-changes-nothing, a-person-two-devices-know-by-different-keys-is-left-out, a-friends-next-key-is-followed-from-the-list, taking-a-person-off-is-written-also-when-the-list-does-not-name-them, another-list-in-the-place-of-an-accepted-one-is-refused, a-run-never-goes-on-from-an-older-list, a-persons-entry-never-goes-back-to-a-key-they-left, a-person-stays-when-this-device-can-not-say-whether-they-still-read, a-removed-device-never-puts-back-a-person-taken-off-with-the-new-key, a-run-never-signs-back-a-person-taken-off-while-it-waited, a-person-with-an-unusable-key-is-left-out-and-stops-nothing, a-full-store-of-people-stops-no-key-from-being-replaced, an-answer-with-another-signature-is-never-taken, sharing-again-never-goes-back-to-a-key-the-person-left, a-named-version-is-the-one-that-was-asked-for, a-list-is-read-again-when-a-newer-one-was-noted-meanwhile, sharing-never-puts-an-older-key-in-the-place-of-one-it-can-not-check, a-shared-list-is-read-again-when-a-newer-one-was-noted-meanwhile, a-named-version-is-not-another-list-than-the-one-seen, a-change-is-not-done-when-another-list-was-seen-in-its-place, nobody-is-added-to-a-key-that-still-has-to-be-replaced, a-newer-key-this-device-kept-is-not-given-up-for-the-one-on-the-list, a-key-the-person-replaced-while-sharing-waited-is-not-locked-for, a-person-is-not-trusted-again-while-a-list-with-them-is-sent, a-list-opened-only-by-its-version-is-noted-too
- **ACCTKEY-018**: Nothing is asked, sent or kept while the vault is locked or nobody is signed in, and nothing is sent when the audit can't be written. An answer that arrives after signing out is dropped. What a device does by itself is on record too, with how it ended.
  Required scenarios: nothing-happens-while-locked-signed-out-or-unaudited, signing-out-while-waiting-keeps-nothing-for-the-next-person, an-answer-after-signing-out-gives-no-key-and-keeps-nobody, work-that-ends-after-signing-out-settles-nothing, what-a-device-does-by-itself-is-on-record-with-its-outcome, a-list-of-people-is-not-told-after-signing-out, approvals-are-not-told-after-signing-out, nothing-is-removed-after-the-vault-was-locked, no-approval-is-answered-or-kept-while-the-audit-is-full, nothing-is-sent-when-the-vault-locks-after-the-audit, late-work-of-the-person-before-does-not-take-back-that-the-key-is-ready, a-key-is-not-given-when-the-person-signs-out-while-the-list-is-noted, a-person-is-not-kept-after-signing-out-while-the-audit-was-written, no-key-is-given-after-signing-out-or-locking-while-the-outcome-is-written
- **ACCTKEY-019**: Turning server access on reaches every artifact key but a link's (ACCTKEY-032). Turning it off keeps the account key. It gives each of them a new version without servers, and removes the old one only when nothing uses it. From then on nothing goes to the servers, and no device hands out a key they can open. Any device can finish it, and keys that fail do not stop the others. Work that uses a key is told when keys were replaced.
  Required scenarios: server-access-reaches-every-key-and-leaves-with-a-new-one, a-version-a-copy-still-uses-is-never-lost, a-choice-made-while-keys-are-locked-again-is-not-lost, a-key-the-servers-can-open-is-not-given-out-once-access-is-off, a-key-made-while-access-is-turned-on-reaches-the-servers, a-device-that-gets-in-finishes-what-a-lost-one-started, one-key-that-fails-does-not-stop-the-others, an-old-list-does-not-bring-back-a-key-the-servers-had, nothing-more-goes-to-the-servers-once-access-is-off, a-run-that-missed-a-key-does-not-count-as-finished, keys-that-always-fail-do-not-keep-the-others-waiting, open-work-is-told-when-its-key-is-replaced-on-every-device, a-run-sends-no-key-to-the-servers-after-off-was-done, making-a-key-sends-nothing-to-the-servers-after-off-was-done, a-key-made-while-access-went-on-reaches-the-servers-when-the-audit-fails, a-key-the-service-hid-from-a-run-is-not-forgotten, a-choice-made-on-another-device-stops-a-run-here, a-key-made-while-access-was-on-for-a-moment-leaves-the-servers
- **ACCTKEY-020**: One key id gives one artifact key, through crashes, races and two devices asking. The caller picks the id and keeps it. While keys are being replaced, the old one is not handed out for new things. Removing a key removes every version. A key is for copies or for a page, never both.
  Required scenarios: one-key-id-gives-one-key-through-crashes-and-races, a-race-for-the-first-version-ends-with-the-stored-key, a-key-made-while-access-was-turned-off-is-made-again, a-key-for-copies-never-opens-as-a-key-for-a-page, a-key-for-copies-never-opens-as-a-page-through-an-earlier-version, a-new-key-with-another-signature-is-never-taken, a-key-the-service-hides-is-not-made-again
- **ACCTKEY-021**: A copy counts as the owner's only when the owner's account key signed exactly those words. While keys are being replaced, the owner's device also accepts the versions since it last finished. Once it finished, only the newest counts, so a removed device can sign nothing more: no copy, no key, and nobody it adds to one. An older signature is not an answer: the copy still waits to be signed again.
  Required scenarios: a-copy-is-the-owners-only-when-the-owner-signed-those-words, a-removed-device-signs-nothing-once-its-removal-is-finished, a-run-for-an-older-account-key-never-brings-old-signatures-back, a-removed-device-can-not-make-a-key-for-the-owner, a-removed-device-can-not-add-a-person-to-a-key, a-list-of-a-removed-device-does-not-block-the-real-key, a-named-version-of-a-removed-device-does-not-open, an-earlier-version-a-page-still-uses-keeps-opening, an-earlier-version-a-removed-device-signed-opens-only-for-a-page-in-use, a-run-that-ends-late-settles-nothing-for-a-newer-account-key
- **ACCTKEY-022** [provable]: A device answers at most eight approvals in its own ten minutes, whatever the service says about them.
  Required scenarios: ending-approvals-early-gives-the-service-no-more-guesses
  Proof: `proof_acctkey_022`
- **ACCTKEY-023** [model]: A choice that failed, on this device or another, can't come back after the person made the opposite one: server access that was turned off stays off, also when the key is taken back. A device whose yes may still land can't just be turned away: it is listed with the others, the person removes it, with the code, and it stays out. A choice is done only when the change this device wrote is stored. Artifact keys count as finished only for the record they were locked for.
  Model rules: gateway-account-key-choices#ChoiceStays, gateway-account-key-choices#NothingSentAfterOff, gateway-account-key-choices#ServersCannotOpenNewThings, gateway-account-key-choices#SettledMeansLocked
  Required scenarios: a-choice-that-failed-can-not-come-back-after-the-opposite-one, a-device-turned-away-after-a-failed-yes-stays-out, a-failed-yes-can-be-taken-back-after-the-service-calls-the-approval-closed, a-failed-yes-can-be-taken-back-after-ten-minutes, off-on-another-device-also-stops-an-on-that-failed-here, on-also-stops-an-off-that-failed-on-another-device, a-failed-yes-is-over-once-the-account-key-changed, a-yes-is-not-sent-for-a-key-it-was-not-noted-for, no-more-yeses-are-sent-than-can-be-noted, off-is-written-also-after-the-service-said-that-something-changed, off-is-written-also-when-another-device-changed-something-first, a-removal-is-written-also-after-something-changed, a-yes-is-written-also-when-the-device-is-named-already, taking-the-key-back-never-turns-the-servers-on-again
- **ACCTKEY-024** [provable]: A device trusts the devices whose number the person compared on it, and whoever those introduced, one after the other. A lock whose name, signing key or sealing key nobody it trusts signed for counts for nothing.
  Required scenarios: a-lock-somebody-changed-is-not-trusted, devices-learn-of-each-other-through-the-one-that-let-them-in, a-comparison-stays-when-another-device-writes-first
  Proof: `proof_acctkey_024`
- **ACCTKEY-025** [model]: Removing a device locks the new account key only for devices the remover trusts without the removed one, so no device a thief wrote into the record with a stolen one survives it. A device that vanished from the record without a new version is still listed and can still be removed. A device can't remove itself when it knows no other. A record with two locks for one device is refused. A device introduces only itself and those the person compared on it. A comparison ends once the device is no longer in the record. Every other change keeps the devices, except taking the key back (ACCTKEY-027). The history names each device that was left out.
  Model rules: gateway-account-device-trust#ThiefIsOut, gateway-account-device-trust#TheirOwnStay, gateway-account-device-trust#NobodyHides
  Required scenarios: a-stolen-devices-own-devices-leave-with-it, a-comparison-ends-when-the-device-is-removed-anywhere, a-device-the-remover-does-not-know-is-let-in-again, nobody-passes-on-a-device-they-only-heard-of, turning-servers-off-keeps-every-device, a-device-that-hides-itself-can-still-be-removed, a-second-lock-for-one-device-is-refused, a-device-that-removes-itself-says-who-else-was-left-out, a-device-that-knows-no-other-cannot-remove-itself, a-thief-who-changed-another-devices-lock-is-still-removed, the-code-never-changes-within-a-version
- **ACCTKEY-026** [provable]: A device goes on to a new account key by itself only when the recovery code signed every step since the key it goes by, or since the last one the code approved. Otherwise it keeps what it has, says that the key was replaced, and makes, opens and shares nothing until the person decides. A device the new key leaves out, whose lock in it does not open, or that knows no version it follows from, does the same. A device goes by its own copy of the key, of the earlier ones and of the code, and puts them back into the record with every change it makes. An earlier key it finds only in the record is kept once it fits that version's public key. One that doesn't open is waited for, and counts as lost only when a new key is made with this device alone. So a change to the version it already holds never takes anything away from it. The vault takes no recovery code from such a key.
  Model rules: gateway-account-key-takeover#ThiefIsNeverFollowed, gateway-account-key-takeover#VaultKeepsTheirCode
  Required scenarios: a-key-somebody-replaced-without-the-code-is-not-followed, every-step-since-the-last-known-key-is-checked, a-replacement-the-code-signed-is-followed-without-asking, a-device-the-replacement-leaves-out-keeps-its-key-until-somebody-decides, nobody-is-let-in-while-the-key-is-somebody-elses, a-thief-can-not-shut-a-device-out-of-the-key-it-has, a-key-that-hides-an-earlier-one-is-refused, a-place-that-does-not-open-makes-a-device-ask, only-the-codes-own-signature-counts
  Proof: `proof_acctkey_026`
- **ACCTKEY-027** [model]: With the recovery code, a device takes the key back from the last one the code approved, also after a yes that was a mistake, and also on a new computer. Nothing a thief wrote or spoiled stops that. The new key is only for that device, and the history names the others. They are let in again with the number, also a device that was let in under the key that was taken back. A key the service calls approved counts only when this device can reach it from the one it knows.
  Model rules: gateway-account-key-takeover#TheCodeCanTakeItBack, gateway-account-key-takeover#OneLine
  Required scenarios: the-code-takes-the-key-back, the-code-also-takes-the-key-back-after-a-mistaken-yes, a-new-computer-with-the-code-goes-on-from-the-approved-key, an-approved-key-the-service-made-up-is-not-gone-on-from, taking-back-survives-lost-answers-and-crashes, a-lock-the-thief-spoiled-does-not-stop-the-code, more-replacements-than-a-device-reads-do-not-stop-the-code, a-device-let-in-under-the-key-that-was-taken-back-gets-in-again, a-replacement-without-any-code-does-not-stop-the-code, an-earlier-key-the-thief-spoiled-is-put-back, the-code-goes-on-from-a-newer-approved-key, the-history-names-the-devices-a-thief-added, a-spoiled-earlier-key-never-drops-people-or-sticks, a-record-nobody-here-can-read-does-not-stop-the-code, a-replacement-the-service-calls-approved-is-not-gone-on-from, servers-turned-on-by-a-thief-do-not-come-back-with-the-key
- **ACCTKEY-028**: Someone who lost the code makes a new one on a device that is in. The key is then replaced without the old code, and every other device asks. The person says yes there to the version that was shown, and to no later one. A device that key leaves out then lets go of its own.
  Required scenarios: a-lost-code-is-replaced-and-every-other-device-asks, a-yes-on-a-device-that-is-left-out-lets-go-of-the-key, a-yes-never-reaches-a-replacement-nobody-saw, a-yes-does-not-reach-a-replacement-that-came-meanwhile, a-yes-reaches-a-key-that-took-too-long-to-follow, a-code-is-replaced-only-by-one-that-waits-here
- **ACCTKEY-029**: Removing a device takes the recovery code. Without it, or with a wrong one, nothing is sent. A new code made with the old one ends the old one.
  Required scenarios: removing-a-device-takes-the-code, the-old-code-ends-with-a-new-one, a-code-is-not-replaced-without-a-new-one
- **ACCTKEY-030** [model]: Nothing signed or locked with an account key that was skipped counts. An artifact key made for a skipped one is made again for the people the last good list names. A copy only a skipped key opens, or one whose secret this device could not open, is uploaded again by a device that keeps the original.
  Model rules: gateway-account-key-takeover#ThiefSignsNothing
  Required scenarios: what-a-skipped-key-signed-counts-for-nothing, a-copy-only-a-skipped-key-opens-is-uploaded-again-where-it-is-kept, people-named-before-the-thief-keep-access, people-keep-a-page-after-a-mistaken-yes, what-is-gone-for-good-stops-no-device-let-in-later, what-is-gone-for-good-is-known-after-a-lost-answer, a-key-that-was-put-back-still-counts-for-what-it-signed
- **ACCTKEY-031**: Someone a person shares with follows that person's key by the same rule. They are asked to compare the code again when a step was not approved, and go back to the person's own key once it was taken back.
  Required scenarios: a-friend-does-not-follow-a-thief-either, a-friend-who-was-told-the-new-number-still-goes-back, a-friend-stays-when-reading-their-keys-took-too-long
- **ACCTKEY-032**: The key of a page's link says in its name that it is one. It is part of every link people already have, so it is not replaced: when the account key changes, the same key is locked for the new one and signed again, and builders go on with it. Nessa's servers never get it, also while server access is on. Only a key whose list no longer counts, because a removed or a thief's device signed it, is replaced. A removed device that knew the link still knows the key.
  Required scenarios: a-links-key-stays-the-same-and-goes-to-no-server, a-removed-device-can-not-choose-a-links-key
- **ACCTKEY-033**: What one person sends another under an invitation opens only for that person, on any of their devices, and only when the sender's account key signed exactly it, for that invitation and that way. A person whose key changed is asked about again first, by the rule for sharing. What was locked for a key that was replaced since still opens. What the older key signed doesn't open, and says so. Work that comes back is then sent again; a chat that is offered has to be cancelled and offered again.
  Required scenarios: a-parcel-opens-for-the-person-it-is-for-and-only-from-who-sent-it, a-key-that-was-replaced-since-opens-what-was-locked-and-signs-nothing
- **ACCTKEY-034**: A person who lost every device and the code can start over. It needs their yes and a recovery code in the vault, and only a device that is not in can do it. It first deletes what only the old key opens: every synced copy of every computer, and every locked page the person owns (a page for whoever has its link is locked too). Then it removes the artifact keys and makes the next version of the account key, for this device alone, with nothing earlier. Pages open to anyone, other people's pages and what is on the computers stay. A try that stopped halfway goes on where it was. The yes names the version of the key that was lost, as the screen showed it, so asking again never reaches a newer key. Before each thing it deletes, it checks that the lost key is still the newest; a key made meanwhile by another computer stops it. Each thing is on record, and so is the version each try named. Other devices of the account are told that the key was replaced and are let in again with the number.
  Required scenarios: starting-over-gives-a-new-key-with-every-device-and-code-lost, the-new-code-opens-and-the-old-one-does-not, nothing-is-removed-while-this-device-is-in-or-has-no-code, a-try-that-stopped-halfway-goes-on, another-device-asks-and-gets-in-again-with-the-number, starting-over-is-on-record, the-record-names-each-thing-also-when-it-stops-halfway, a-key-made-meanwhile-by-another-computer-stays, a-yes-counts-only-for-the-key-it-was-said-for, a-lost-answer-leaves-a-key-to-go-on-from, every-computer-stops-and-nothing-stays-on-the-shelves, only-locked-pages-are-deleted, a-page-somebody-else-owns-stays, starting-over-deletes-what-nobody-opens-and-makes-a-new-key
- **ACCTKEY-035**: Nessa can open the account key only after the person's yes, given when the key is made or later. Where Nessa Cloud does not offer it, a yes is refused before anything is made. With the yes, a new computer signed in to the account gets in without another device or the code, with the same key, and reads everything. Turned off, nobody gets in that way. A new recovery code keeps the choice, for the key Nessa Cloud offers now, and ends it where nothing is offered any more. A new version of the key that leaves a device out always ends it: removing a device, taking the key back, starting over. Otherwise that device, still signed in, could ask Nessa for the new key. Turning off the servers' access ends it too: "Only me" is one answer. The choice and each try to get in are on record. A device that was let in this way is listed with the time, also when it hides, and can be removed.
  Required scenarios: without-a-yes-nessa-can-open-nothing, a-new-computer-gets-in-with-nessas-help-and-reads-everything, said-when-the-key-is-made-it-is-one-step, turned-off-nobody-gets-in-that-way, not-offered-it-is-refused-before-anything-is-made, a-new-code-keeps-the-choice-for-what-nessa-offers-now, starting-over-ends-the-choice, the-choice-and-each-opening-are-on-record, a-computer-that-took-the-key-and-hides-is-listed-and-can-be-removed, taking-back-ends-the-help-so-nobody-left-out-returns, only-me-ends-the-help-and-the-servers-together, an-offer-taken-back-is-not-shown-after-a-yes-was-refused

### Starting over, step by step

| Step | If it stops here | What the next try does |
|---|---|---|
| Check: not in, a code in the vault, the version the yes was said for is still the newest | Nothing happened | Starts again |
| Stop one computer's copies, or delete one page | That one is gone or not; its record says which, or that nobody knows | Lists what is left and goes on |
| Remove one key and its versions | The same | Lists the keys that are left |
| Store the next version | The answer is lost: the key waits on this device | Finds its own key stored, and is in |
| Another computer stored a newer version first | Stops with "changed meanwhile" | Asks to be let in, or starts over from that newer key after a new yes |

## Letting Nessa help

A person who fears losing every device and the code can let Nessa open the account
key. It is one more lock of the account secret in the record, made for Nessa Cloud's
own key and signed by the account like every other lock. That lock is the whole
choice: with it Nessa can open everything the person keeps private, without it nobody
at Nessa can. The app never picks it for the person.

| What happens | The lock |
|---|---|
| The key is made, or Nessa's help is turned on, with the person's yes | Added |
| Help or the servers' access is turned off | Removed, in the same version of the key |
| The recovery code is replaced | Kept, for the new key and what Nessa Cloud offers now |
| A device is removed, or the key is taken back with the recovery code | Gone, until the person allows it again |
| Starting over | Gone |

```mermaid
sequenceDiagram
    participant New as New computer
    participant Cloud as Nessa Cloud
    participant Old as The person's other device
    New->>Cloud: read the newest record
    Cloud-->>New: record with a lock for Nessa
    New->>Cloud: open it (revision, this device's key)
    Cloud->>Cloud: write down device, version and time
    Cloud-->>New: the account secret, locked for this device
    New->>New: check it against the record
    New->>Cloud: save the record with a lock for this device
    Old->>Cloud: which devices may have the key?
    Cloud-->>Old: every opening of the newest version
    Old->>Old: list the new computer: let in by Nessa, and when
```

A device that Nessa let in counts as one that has the key from that moment, also when
it never saved its own lock or signed out since. It is in the list, and removing it
makes a new key without Nessa's lock. The window says so before.

## Known limits

- Starting over reads the newest key before each thing it deletes. Something another computer locks with a newer key in the moment between that read and the deletion can still go: a computer that turns syncing on in that moment has to turn it on again.
- A device that got in with only the recovery code is a stranger to the others. When one of them removes a device, it is left out too and has to be let in again, with the number.
- An introduction has no end. With two stolen devices, the second can write the first one back after it was removed, with an old introduction from a device that is still trusted. Whoever trusts that device then trusts the first one again.
- A thief who holds a stolen device can replace the account key at any time until it is removed. Your devices then stop and ask, and only the recovery code gets the key back. Without the code, and with a thief who replaced the key first, the old things can't be opened again.
- A code that was replaced without typing it still takes the key back, for whoever finds it and can sign in. The new code can't take the key back from a later thief. Only starting over ends a lost code.
- A stolen device can spoil the earlier keys in the record. Every device that was in already puts them back with its next change; until then a device let in meanwhile says "changing". A new computer that comes in before that, with every other device lost, can't open what was locked only with those.
- What a thief locked again and then removed the old version of is not known any more, nor whom it was shared with. The things themselves are uploaded again by a device that keeps them, and sharing is done again.
- A device that was let in after server access was turned off can be shown an older list of an artifact key, from before it was on. The servers have that key. A device that was there before remembers the newer list.
- Someone who gets in with only the recovery code can't tell a swapped account key from the real one until their old things fail to open. The contract accepts this.
- The first time you share with a person, the service tells you their key. It is kept from then on. If it was a wrong one, what you shared until you compared codes stays open to the service.
- Only the device where you said yes to another one can take a failed yes back before that one shows up in the list.
- Nessa's servers may have seen a key they were given. Turning server access off protects what is made or sealed again afterwards.
- A device follows at most 256 new versions of an account key at once, for at most a minute. One that was away for longer says that the key was replaced, and is let in again after a yes.
- A device answers eight requests in ten minutes. A ninth person asking is not shown, and nobody is told why.
- A device that was just let in accepts signatures from every earlier account key version until it has finished locking the keys again.
- Someone added on a device that had not yet heard of a new account key is left out again when the keys are locked. They have to be added again.
- An earlier version of a page's key keeps opening after the account key changed, because the page still uses it. New things never use it.
- Until this device has finished locking the keys again after a removal, a removed device and a service that helps it can still change which secret a link's key has. Making the page open by a link again ends that.
- When somebody replaced the account key and it was taken back, a link's key that was signed in between can't be opened any more. The page then shows no link, and the owner makes it open to only people they add and then by a link again.
- A person who reads a page can't open it with an earlier version of its key after the owner's account key changed. The page has to be published again with the newest one.
- When the list names a newer key for a person than the one this device keeps, and the service doesn't show how they belong together, the person here has to stop sharing and share again.
- A service can hide the newest record from a device, or show two devices different ones. Each device keeps to what it accepted.
- Starting over deletes what the old key opened. Whoever signs in as the person can do it too: it deletes things, and shows them to nobody.
- While Nessa may help, whoever signs in as the person gets the key, and so does Nessa. The question says so. The person hears of it only from the list of devices, not at once.
- A new device that opens things with Nessa's help has nothing of the person's to check the key against. It believes the record Nessa Cloud shows it, that the person chose the help included. A number compared on another device, or the recovery code, needs no such trust.
- A device that was removed but is still signed in gets in again once the person lets Nessa help again. The window asks to sign it out right after removing it.
- A yes whose answer was lost can still arrive after the person started over with "Only me". The key is then there with the help on; Settings shows it and turns it off.
- The history names the change that ended the help (a device removed, the key taken back, the servers' access turned off), not the end itself. A new code made while Nessa Cloud offers nothing ends it with no word of it there.
- Turning the help off takes Nessa's lock out of the newest record. What was opened before that stays opened; removing the device that was let in makes a new key.
- Nessa keeps the last 100 openings. A device let in before those is listed only while its own lock is in the record.

## Plan

- [x] `formats` The locks, signatures and numbers, held to the contract's test values, in `nessa-cloud-sealing`.
- [x] `models` Six TLA+ models with their controls.
- [x] `rules` The decisions, without any I/O, in `nessa-account-key-core`.
- [x] `service` What runs them, the calls to the key service and a stand-in for it, in `nessa-account-key`.
- [x] `gateway` The saved state in the vault, the `accountKey.*` methods, audit and wiring.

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
- TLC on the six models, and every control in `scripts/state-docs/probes/`.
- `crates/nessa-account-key/tests/approval.rs`, `keeping.rs`, `interruptions.rs`, `accepted_lists.rs`, `changing_lists.rs`, `devices.rs` and `replaced.rs` run whole devices against the stand-in key service. `directory.rs` holds the stand-in and the HTTP calls to the same answers.

Round 1 of the recovery code change, at 2fd1955cf, by two fresh reviewers: 14
findings. Two causes were behind the five serious ones. Taking the key back
first read and trusted what the thief had written, so a spoiled lock, too many
versions or a device let in at the wrong version could stop it. And what goes
on from the last approved key took its server access and its finished work
from the wrong record. Now a record that can't be followed only means "ask",
the code needs nothing the thief locked, and server access stays on only where
every record agrees.

Round 2, at 0cdb1aaad, by a fresh reviewer: 5 findings, three serious. All
three had the cause that round 1 fixed only in part: a device still copied
into its next change what the record said about it, where a thief can write.
Now it keeps its own secrets, the earlier ones too, and writes from those. Any
newer version it can't follow, for whatever reason, only makes it ask.

Round 3, at 135a6364, by a fresh reviewer: 5 findings, four serious. Two came
from what round 2 added: a secret read from the record became this device's own
word without a check, and "can't open it" was taken for "never belonged". An
earlier key now is open, unread or lost, and is checked before it is kept. The
other three were places where one record this device couldn't read stopped
everything: a signature the service takes and this code refused, a full record,
and a history that takes too long to read. The code and a yes now get past all
of them.

Round 4, at 0ba3e2af, by a fresh reviewer: 1 finding. That an earlier key is
lost for good was known only in the memory of the device that made the next
one. It now keeps the key it is about to make before it sends it. A device let
in later doesn't need to know: a copy it can't open is uploaded again by a
device that keeps the original, whether its key is lost or only unread.

Round 5, at 8c858cb8, by a fresh reviewer: 2 findings, one serious, none a way
in for a thief. "Nothing left to do here" also said "older signatures no longer
count", which is wrong for a key that comes back later. The version that still
counts now goes back with it. A lost answer is remembered for each of the last
eight attempts, not only the last.
