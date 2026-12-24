# Encrypted copies in Nessa Cloud

## User intent

Your artifacts stay readable when the computer that made them is off, and Nessa
can't read them. You turn this on yourself. When you turn it off or sign out,
this computer's copies go, and the artifacts stay here.

Saurav picked end-to-end encryption, and that copies are off until turned on.
The formats and the cloud's rules are the
[copies contract](https://github.com/nessalabs/nessa-pages/blob/build/nessa-cloud/contract/copies/copies.md).
This page is the gateway's side: deciding what to copy, sending it, and reading
the copies of a computer that is off.

The sending itself is the sync engine's publisher, `nessa_sync::publishing`. It
decides what happens next, in which order, and what is tried again. Its two
charts and their checked models say what an entry and a run may do:
[one published item](https://github.com/nessalabs/sync-engine/blob/71dd64ee76f12bc5e82a0198a78f8adaba070efa/docs/state/published-item.md) and
[a publishing run](https://github.com/nessalabs/sync-engine/blob/71dd64ee76f12bc5e82a0198a78f8adaba070efa/docs/state/publishing-run.md). An
entry there is a copy here, the shelf is Nessa Cloud and the source is the
artifact store. The gateway brings the artifacts, the keys, the cloud's requests
and the database.

## Observations and assumptions

- The artifact store gives each artifact a `change` number that never goes back,
  and sends a hint after a commit (ARTSTORE-027). A hint can be lost, so the numbers decide.
- The cloud's shelf has a run, and each artifact an attempt and a revision. What
  arrives for an earlier one is refused.
- One gateway at a time owns the store.
- The cloud remembers a request id for seven days. After that the same request
  would count as a new one.
- The gateway keeps its device id across sign-ins, because it comes from its own
  key. The cloud lets only that device start its copies.
- A removal ends the attempt in hand and counts as a revision, and a copy's sealed
  details carry the artifact's `change` (COPIES-011 in nessa-pages).
- A request can be done though its answer is lost, and can arrive after the
  gateway gave up on it.
- A write to the copies store can land after the gateway gave up on it, because the
  database already had it.
- The sign-in token is gone after signing out, and the stop has at most 10
  seconds before that.

## Who owns what

| Fact | Owner |
| --- | --- |
| What an artifact says, whose it is and its change number | The artifact store |
| The next step of a run or a copy, the waits, and that signing out lets only the stop through | The sync engine, `nessa_sync::publishing` |
| What a reader holds, for how long, and that nothing is shown after a sign-out or a lock | The sync engine's `ShelfReader` |
| Whether this computer keeps copies, which artifacts are left out, and what each copy is known to say | The copies store, `crates/nessa-copies` |
| What the cloud holds, its run, attempts and revisions | Nessa pages |
| How much may be kept | Nessa cloud. The gateway only passes on the refusal |
| Keys, and signing | The account key, `crates/nessa-account-key` |
| Who signed in to Nessa Cloud here | The sign-in kept in the vault |
| Who may turn copies on or read them | Cedar, `copies.read`, `copies.change` and `nessa_account.its_person_only` |

## Decisions

- **Send and read with the sync engine.** Saurav asked for one engine under all syncing.
  What it decides is written and checked there, and not again here. The gateway
  keeps what only it knows: which artifacts are wanted, what a copy is made of,
  what a person is told, and the records.
- **Follow state, not events.** The gateway compares change numbers and makes the
  copy right. Nothing has to be replayed after a stop.
- **One thing at a time.** One artifact is sent or removed at once, together with
  locking copies again for a new key. So two of the gateway's own writes never
  meet, and memory is one part at most.
- **The cloud's copy says which parts are there.** Before saving, the gateway
  reads the copy it made before and uses its parts again. It keeps no list of
  parts of its own.
- **Older versions come along if they fit.** The newest content and its comments
  always come first. If the limit has no room for the older versions, the newest
  is sent alone.
- **Only the person's own artifacts.** Copied is what belongs to the person who
  turned copies on. Artifacts of a team or shared by others are not.
- **Signing out always finishes.** If the cloud can't be reached, the copies are
  noted as still to be deleted, and are deleted when the same account signs in
  here again. Any other device of the person can delete them sooner.
- **Signing out shuts the door first.** From its first moment the only work left is
  the stop: the sending rests, copies can't be turned on, and locking again is
  put off. The door opens when the gateway says the sign-in changed, which it does
  after every sign-out, also one that failed.
- **Signing in as someone else counts as leaving.** It ends the work of the
  sign-in before it, as KEYRUN-013 says, but doesn't delete that account's copies, so
  the gateway looks at which account is signed in when the connection changes and
  when it starts. What another account had on becomes a stop that is owed.
- **The cloud's list is compared, not trusted.** At the start and every 6 hours
  the gateway lists its copies. A missing one is sent again and one that shouldn't
  be there is removed. A copy older than the one this computer made last counts as
  missing, so a cloud restored from a backup is brought up to date. The computer
  saves it again until its revision is past the last one it knows of, because
  devices that saw a newer one refuse anything older. For `g` revisions behind, that
  is O(g) small requests, and the parts are sent once. A device that saw a revision
  made elsewhere, by locking the copy again, waits until the copy passes that one too. While copies are off the gateway doesn't ask the
  cloud anything, so copies that a restored backup brings back after turning off stay
  until they are turned on and off again. Nessa Cloud must not restore stopped shelves.

## Requirements

- **COPY-001**: Once copies are off or the person signed out, and the cloud answered, none of this computer's copies is there and nothing sent before can bring one back.
  Required scenarios: nothing-after-sign-out, a-late-save-after-stopping, turned-off-while-sending
- **COPY-002**: A stop at any step repeats safely. An artifact is called copied only when the cloud holds that change of it, and a copy that may exist is never forgotten. A write to the store that was given up on changes nothing once another one was made: each says which version of the facts it read, and a version is never used twice.
  Required scenarios: every-step-broken, crash-between-save-and-record, changed-while-sending, late-removal, already-removed, comment-changed-then-crash, late-store-write
- **COPY-003**: When changes and failures end, each copy says what its artifact says, and artifacts deleted, given away or left out have no copy.
  Required scenarios: catches-up, deleted-artifact, left-out, given-away, lost-hint, a-copy-that-should-not-be-there, random-days
- **COPY-004**: Copies stopped from another device turn off here too, at the next save or the next comparison, within 6 hours, also when there is nothing to send. They stay off until the person turns them on.
  Required scenarios: stopped-elsewhere, stopped-elsewhere-with-nothing-to-send
- **COPY-005**: Signing out, or signing in as someone else, drops the work in hand. Signing out tries the stop up to three times within 10 seconds, 2.5 seconds each, with a failed write to the store counting as a failed try, with the sign-in it was handed, and then finishes. A stop that failed stays owed for that account and is done first when it signs in here again. Another account never stops or sends anything for it. While signing out, nothing else is sent, apart from a key change that had already begun, and copies can't be turned on; a request asked before or during the sign-out, or before another account signed in, changes nothing after it. A start whose answer was lost is sent again with its own request id before the stop.
  Required scenarios: sign-out-offline, sign-out-while-starting, switched-account, sign-out-without-record, a-start-too-old-to-repeat, owed-stop-on-sign-in, another-account, turned-on-while-signing-out, lock-again-while-signing-out, requests-that-hang
- **COPY-006**: Only artifacts of the person who turned copies on are sent, and only sealed.
  Required scenarios: only-own-artifacts, only-sealed-leaves
- **COPY-007** [provable]: For every set of versions that aren't empty, the files chosen fit the contract's 256 parts, 64 MiB for each file and the room for details, keep the newest content last with its comments after it, and leave out only the oldest versions. An artifact whose newest version is empty or over 64 MiB is `failed`.
  Proof: `proof_copy_007`
  Required scenarios: files-that-fit, too-large-to-copy, empty-version
- **COPY-008**: A new version sends only the parts the last copy doesn't have, and its comments, which are sent whole each time. A copy that already says the artifact's change is not sent again.
  Required scenarios: only-new-parts, already-there
- **COPY-009**: When the limit is reached, older versions are left out first. If the newest doesn't fit either, that artifact waits, the others go on, and the status says full.
  Required scenarios: limit-leaves-out-history, full
- **COPY-010**: When the cloud can't be reached, the vault is locked or the account key is missing, nothing is lost: the status says waiting, and it goes on when that ends. Tries wait longer each time, up to 5 minutes, or up to the hour the copies or key service may ask for. A refusal about one artifact marks only that one failed. One that can't be read or sent now is tried again later while the others go on; after three in a row the computer waits, and next time begins after the last one tried.
  Required scenarios: offline-then-back, vault-locked, key-missing, one-artifact-refused, one-artifact-unreadable, slow-down, key-service-slow-down
- **COPY-011**: A copy is shown only if its signature is right, its key belongs to its owner, each part has its digest, and it isn't older than one this computer has seen. Anything else is `copy_unreadable`, and a list says how many it left out. Locking again and sending trust a copy by the same rule.
  Required scenarios: bad-signature, wrong-part, older-copy, unknown-key, how-many-were-left-out
- **COPY-012**: Reading a version in pieces gives that version's bytes, 32 KiB each until the end, even if the copy is replaced in between, or says it is gone. A copy that was looked up is used for 10 seconds, so a long file asks the cloud once for each part, and a removal shows within that time. A read or a list that ends after signing out, a new sign-in or a locked vault shows nothing, also when the same account is back by then.
  Required scenarios: replaced-while-reading, removed-while-reading, one-request-for-each-part, signed-out-or-locked-while-reading, signed-in-again-while-reading, computers-after-a-switch
- **COPY-013**: Locking copies again for a new key keeps what each copy says, takes its turn with ordinary sends, and works for copies of a computer that is off. It saves only over the revision it read, and stops when the copy is gone.
  Required scenarios: sealed-again, signed-again, lock-again-meets-a-new-version, lock-again-meets-a-removal
- **COPY-014**: Turning copies on or off, leaving an artifact out, removing a copy, starting, stopping, and their failures are recorded with who asked and why. The gateway's own failures are recorded once until something changes. A change a person asked for that is refused is recorded each time, with what they asked, for which account and why; without a sign-in the account is not known. If that record can't be written, it goes to the log and the person still gets the refusal. A change that can't be recorded isn't made. The change and its record are one write. Once it is made, the answer says so, even if the counts can't be read. A key that is being made or removed ends on record, also when the copies stop meanwhile. When a sign-out can't be written, it finishes, and the stop is recorded as that person's as soon as the store works again. After a restart in between, it is recorded as `not_signed_in` without a person.
  Required scenarios: each-change-is-recorded, refused-change, no-record-no-change, failed-stop-recorded-once, failed-start, failed-removal, unwritten-sign-out, made-but-status-unread, key-change-ends-on-record
- **COPY-015**: The same request sent again gives the first answer. The same id with another change is refused `request_conflict`.
  Required scenarios: the-same-request, reused-request, longest-request-id
- **COPY-016**: Another computer of the person lists what this one copied and reads each version kept, also while this one is off. `copies.find` leaves out artifacts that aren't the person's.
  Required scenarios: another-computer-reads
- **COPY-017**: A copy carries every comment with every reply, up to 8 MiB of comment text, in the shape `artifact.comments` answers with. If there is more, `next` says where it was cut. If the names or the chat's title can't be read now, the copy waits instead of leaving them out.
  Required scenarios: every-comment-and-reply, names-that-were-not-read
- **COPY-018**: Through the real gateway, copies stay off until turned on, go on after a restart, and are gone after signing out. Copies and the account key are both done before the sign-in is deleted, and a key change that had begun ends first, within the time KEYRUN-013 gives it. Every way a sign-out can end is told to them after that, so copies can start again.
  Required scenarios: turned-on-kept-and-signed-out, sign-out-leaves-no-copy, sign-out-whose-history-failed, sign-out-waits-for-a-key-change, every-end-of-a-sign-out-is-told
- **COPY-019**: Replacing the account key locks this person's copies again for the new one, and they stay readable.
  Required scenarios: a-new-account-key
- **COPY-020**: Each refusal has its own code, and params outside the contract are refused. A store that can't be read is never called a locked vault, and copies aren't turned on where artifacts can't be read.
  Required scenarios: each-refusal, params-outside-the-contract, storage-is-not-a-locked-vault, on-without-a-store
- **COPY-021**: Copies that wait for the account key or the vault start by themselves once they are there.
  Required scenarios: a-key-made-later, an-opened-vault, a-change-of-the-key-wakes
- **COPY-022**: All of a person's artifacts are walked, each once, through every app they came from.
  Required scenarios: every-app-once
- **COPY-023**: A copy whose key this computer can't trust or read any more, such as one locked while somebody else had replaced the account key, is sent again from the artifact itself under the new key. Only the computer that keeps the artifact does this, only while its copies are on, and doing it twice sends nothing twice. If it doesn't fit, that shows like any other copy that doesn't fit, and the other copies go on. While the account key is replaced and the person hasn't answered yet, copies wait as they do without a key.
  Required scenarios: sent-again-after-the-key-was-taken-back, kept-on-another-computer, sent-again-twice, sent-again-does-not-fit, sent-again-breaks-anywhere
- **COPY-024**: A change of an artifact, also a file published in a chat, starts being copied about 2 seconds after it, or when the work in hand is done. Changes in between are taken together. If the hint is lost, it is copied within 10 minutes.
  Required scenarios: written-while-resting, published-in-a-chat
- **COPY-025**: Only the person who signed in to Nessa Cloud here sees the copies or changes them, or changes the account key. Another admin of the same gateway is refused with `forbidden` for every call about the copies and every change of the account key. They can still see the state of the account key, its computers and who waits to be let in, but not act on it. Who that person is, is kept with the sign-in. The address of a sign-in that is still waiting is shown only to the person who started it, so nobody finishes it for another. When somebody else signs in while something is read, the answer is not given. A change is made only in the sign-in it was allowed for: when somebody else signs in just before it lands, it is refused. A refused change of copies is recorded as in COPY-014, and a change of the account key refused because of who is signed in is kept in the account key's history with who asked. Both name the account the change was asked for, not the one that signed in meanwhile. Any admin can still sign this computer out or sign in as themselves, which ends the copies as COPY-005 says. The owner's terminal counts as another person than their window, as it does for chats.
  Checked in Cedar's table of requests too: `nessa_account.its_person_only`.
  Required scenarios: another-admin, only-the-person, a-new-sign-in-in-between, a-new-sign-in-while-reading, a-refused-key-change-is-kept, another-admins-window, another-admins-window-in-webkit
- **COPY-026**: Every call about copies holds the pass of the sign-in it is made for. Once somebody is signing out no new call is made for them, except the ones that end this computer's copies.
  Required scenarios: leaving-at-any-step-of-sending-a-copy-sends-nothing-more

## Order

| When | And | Then |
| --- | --- | --- |
| The gateway stops | after the cloud saved, before the record | The next start reads the copy, sees it says this change, and only records it |
| The artifact changes | while its copy is being sent | The copy is recorded with the change that was read, so the newer one is sent next |
| The artifact is deleted | while its copy is being sent | The copy is saved or not. Then a new attempt starts and the copy is removed |
| A save arrives late | after a newer attempt or a removal | The cloud refuses it |
| A removal arrives late | after the artifact is copied again | The copy has a newer revision, so the cloud refuses it |
| The person signs out | while a part is on its way | The work is dropped and the run is stopped. The part is refused, or deleted with the run |
| Another device locks the copy again | while it is being sent | One of the two is refused `attempt_replaced` or `changed` and reads again |
| The person signs out | while a start is on its way | The same start is sent again to learn its run, which is then stopped. The late one opens nothing |
| The gateway stops | while a copy is sent again under a new key | What the copy says is forgotten first, so it is sent as usual once the key is settled |
| The cloud says `copies_stopped` | the shelf is open with another run | Start again. The copies are still there and are compared |
| The cloud says `copies_stopped` | the shelf is closed | Another device stopped them. Copies turn off here |

## Bounds

With `a` artifacts and `p` parts of one (at most 256): following is done at most once every 2 seconds while artifacts change, and otherwise every 10 minutes. It is O(a) time in
pages of 200 of the artifacts and of what is kept about copies, with one page of each in memory, also after many were deleted. Comparing with the cloud's list, at the
start and every 6 hours, first finds this computer among the `c` open shelves, O(c), and then is O(a) time and memory in pages of 50 from the cloud, and
gives up after 2,000 pages or a cursor that repeats. Sending one artifact is O(p) time and one part of
8 MiB in memory. A part may take 10 minutes to send, and is sent twice before the artifact waits. Choosing its files is O(v) for its `v` versions, at most 200.
Reading a piece costs at most two parts, and the last one is kept.

## Plan

- [x] `core` `crates/nessa-copies-core`: the files chosen, with a Kani proof.
- [x] `engine` `crates/nessa-copies/src/application/engine`: the artifacts, the
  sealing, the cloud and the store as the sync engine's ports.
- [x] `copies` `crates/nessa-copies`: what a person can ask, the counts, the SQL
  store, the service over HTTP, stand-ins, and reading.
- [x] `gateway` `nessa_cloud/copies`: the `copies.*` methods, sign-out, and the
  artifact store and account key behind their ports.

## Known limits

- When Nessa Cloud's copies are put back from a backup, the run count of every device
  and its open run need a much higher number before devices connect again, and runs
  that were stopped since the backup have to be stopped again. Otherwise a computer
  could take an older copy that was sealed again elsewhere for its own newer one. That
  is a step of the restore, not of this gateway. A computer that turned copies on after
  the backup turns them off, and the person has to turn them on again.
- The store is open only on a gateway that has agents. Without it copies
  can't be turned on, and the methods that need it answer `copies_storage_unavailable`.

## Verification

- The sync engine's models, with a control for each rule: `NothingAfterOff`,
  `SignedOutIsOwed`, `LeavingOnlyStops`, `StoppedElsewhereStays`,
  `OnlyTheSignedIn`, `OwedStopsEnd`, `PublishedIsThere`, `NoneForgotten` and
  `CatchesUp`. COPY-001 to COPY-005.
- `crates/nessa-copies-core/tests` and its proof: COPY-007.
- `crates/nessa-copies/tests/copies/broken.rs` breaks every call to the cloud, the
  keys, the artifacts and the store in turn: refused, answer lost, arriving late,
  nonsense, and stopping before or after it. It also signs out at every call.
  COPY-001, COPY-002, COPY-003 and COPY-005.
- `following.rs`: COPY-003, COPY-004, COPY-006, COPY-008, COPY-009 and COPY-010.
- `leaving.rs`: signing out while a copy, a stop or locking again hangs, and
  while copies are turned on. COPY-001 and COPY-005.
- `changes.rs`: COPY-001, COPY-005, COPY-014 and COPY-015.
- `reading.rs`: COPY-006, COPY-011 and COPY-012. `locking.rs`: COPY-013 and COPY-023.
- `http.rs` runs the story over HTTP. `store.rs` holds SQLite and Postgres to
  the same rules, with the engine's own check of what it needs from a store.
- `crates/nessa-gateway-cloud/tests/methods/computer/copies/`: COPY-010, COPY-011, COPY-014 and
  COPY-016 to COPY-021, COPY-023 to COPY-025 with the real methods, account key and artifact store, and a cloud in memory.
  `tests/nessa_cloud/enrollment.rs`: the order of a sign-out.
- `crates/nessa-artifacts/tests/artifacts/store.rs`: COPY-022.
- `verification/eval/desktop/stories/another-admins-cloud.ts` and `another-admins-cloud-webkit.ts`: COPY-025 in another admin's window, in Chromium and in WebKit.
- `verification/eval/turns/stories/cloud-copies.ts`: COPY-018 through a real gateway.
  `cloud-copies-of-chat-files.ts`: COPY-024, a file an agent publishes in a chat.

## Adversarial review

- The plan's review found that a removal and another device's late save could leave
  a stray copy, and that switching accounts runs no sign-out. Both are in the models now.
- Breaking every call showed that one hanging request used up a sign-out's whole
  10 seconds. Each try has its own 2.5 seconds now, which leaves time to record that it failed.
- The first code review found one cause behind most of its findings: the model
  only lets a stop happen while signing out, and the code didn't hold that door
  shut. One place does now, today in the sync engine, and `LeavingOnlyStops` states it. The other
  causes were three places deciding whether to trust a copy, one artifact holding up
  all others, and an older copy after a restore counting as there.
- The second review found that a change asked during a sign-out could still land after
  it, that one failed store call ended a sign-out before its first try, and that a part
  had to be sent within 30 seconds. A pass can't be had while the door is shut now,
  leaving an artifact out goes through the door too, and each try covers the write.
- The outside review found failures that were answered or tried again but not
  recorded. Each kind now has one place that records it: a person's request in
  `control.rs`, and a start, a stop or an artifact in what the engine gives the store.
  It also found that a pass held across a switch of accounts, and that a stop from
  another device went unseen while there was nothing to send.
- The gateway's reviews found one cause behind most of their findings: a failure
  turned into an ordinary answer where two parts meet, such as a missing name, a
  locked vault or "nothing left out". Each part says what failed now, and every match on
  a key problem names all of them. They also found that opening the vault woke nobody,
  and that stopping the copies could cut off a key change before its record. Every
  call to the account key runs to its end in one place now, and a sign-out waits for them.
- The review of the move to the sync engine found that a removal took its reason
  from the end instead of the start, that a refusal whose record failed was no longer
  in the log, and that copies could be turned on once the stop was done while the key
  work of the same sign-out went on. The counts still go over the artifacts and the
  store here, not over the engine's `sides`, because a person sees left-out artifacts
  apart from missing ones.
