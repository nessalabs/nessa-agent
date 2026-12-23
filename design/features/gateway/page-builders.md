# Building one app together

## User intent

Saurav, 2026-12-22, on apps published with Nessa: people should be able to
create, deploy, build together and use them. The plan he approved that day
says: "Invite another Nessa user as a builder. They work in their own Nessa
with their own agent, on their own copy of the app, and publish to the same
address." And: "If two people publish at once, the second is told who
published in between and can take that version in first." Builders also share
one draft with test content of its own, so nothing they try touches what
people saved.

Here a builder's Nessa is one gateway. This feature is what that gateway does
for the page's list of people, taking the live version in, copying an app,
drafts, and earlier copies of saved content. Publishing itself, with its
settings, is the publishing part's own feature. It asks this one whether a
version may go live.

The orders of steps are on two state pages:
[Build one app together](../../../docs/state/services/gateway/page-builders.md) and
[Test one draft together](../../../docs/state/services/gateway/page-draft.md).

## Observations and assumptions

- Nessa pages decides who may do what on a page. This gateway shows its answer
  and keeps no copy of the list.
- A change number that a window read a moment ago is not a sign that the person
  has the other builder's work. The model showed a window that refreshes after
  someone published, and then publishes over them with the newest number.
- An edit keeps what was there. An agent that drops part of the other's change
  while it merges is seen by the people, not by this gateway.
- An artifact is one file with a media type. A release can have up to 500
  files. Nessa publishes apps as `index.html` and docs as `index.md`.
- Nessa pages knows who made each release and has no notes. A note is known only
  on the gateway that published.
- An answer can be lost after the change was made. `temporarily_unavailable`
  says no more than that.
- Closing or replacing a draft doesn't move the page's change number. So the
  switch says that it puts the draft live, and Nessa pages refuses it when that
  draft is over ([PAGEPUB-021](page-publishing.md)).
- An artifact that a stop left without its page is the person's own. When
  somebody else takes the page in first, or the person publishes it elsewhere, it
  stays in their library.
- The part of a link after `#` is the page's name. It never leaves this
  computer, not even in a log.

## Decisions

- **A version may go live when it has the live release in it.** The gateway
  writes down the digest of each release it made or took in, with the page.
  Whether a version has one is read from the digests of the artifact's
  versions. No version is marked, so nothing has to be kept in step with the
  artifact.
- **The live version is added on top.** "Take in" writes it as the next version
  and keeps the person's own right before it. To merge, the person's chat gets
  an ordinary message to combine the two into a third. There is no agent inside
  the gateway call, so nothing is lost when the window closes.
- **Asked over a named version.** Adding over unpublished work needs the number
  of the version the person saw. A newer one makes the answer `stale_change`.
- **The draft says which live release it has in it.** Any builder may put it live
  while that is still the live one, without having the artifact here.
- **A request is remembered.** Taking in, copying, trying out a draft and
  removing someone write down what they are about to do before they do it. A
  repeat does that same thing and gets the same answer, whatever happened to the
  page since. What was already made is found before anything is read again. A
  plan to take in or copy whose release or artifact is gone is dropped and
  decided again. The
  newest 2,000 are kept. The same id for something else is refused. Not being
  able to remember an answer never turns a change that was made into a failure:
  the shelf or the service answers the repeat.
- **Who published in between is one lookup.** It reads the page, its live release
  and the name on the list. Publishing and drafts use the same one. When the
  name can't be read the answer still says that the page changed.
- **One list for apps and docs.** For a private page the key is passed on by the
  private docs part, through a port. If taking the key back fails, the person is
  still off the list, because Nessa pages checks the list first.
- **A copy is its own app.** It has no page, no saved content and no link back.
- **Copying and taking in need the right to change artifacts too.** They make an
  artifact, so the gateway asks for `artifacts.change` beside the page's own
  grant.
- **Its own crate.** `nessa-builders-core` decides, `nessa-builders` holds the
  steps, the ports and their adapters. The gateway only maps requests.

## Requirements

- **PAGEBUILD-001** [provable]: A version has a release in it exactly when it, or a version before it with none taken in between, has that release's digest.
  Proof: `proof_pagebuild_001`
- **PAGEBUILD-002** [provable]: Taking the live version in never covers versions that were never live, unless the person named the newest of them. A version that is no longer the newest is refused with the one that is. When the newest already has the live version in it, nothing is added, whatever was named.
  Proof: `proof_pagebuild_002`
- **PAGEBUILD-003** [provable]: A merge waits exactly while the live version taken in over unpublished work is the newest version here. When another live version comes in on top of it, the same version still waits.
  Required scenarios: own-unpublished-work-is-still-offered
  Proof: `proof_pagebuild_003`
- **PAGEBUILD-004** [provable]: A draft goes live only while it is still the draft and the live release is the one it has in it, and it names one only when its version has it. Any other release goes live again only when it was live before.
  Proof: `proof_pagebuild_004`
- **PAGEBUILD-005** [model]: With builders publishing, editing and taking the live version in, in any order and with stops between any two steps, every edit that was ever live is in the live release, and nobody is told they are behind their own work.
  Required scenarios: nobody-is-overwritten
  Model rules: gateway-page-builders#NobodyOverwritten, gateway-page-builders#HasIsTrue, gateway-page-builders#NothingHidden, gateway-page-builders#MineIsKnown
- **PAGEBUILD-006** [model]: A draft is replaced or closed only by someone who named it, and goes live only while it is the draft and over the live release it has in it.
  Model rules: gateway-page-draft#DraftSeen, gateway-page-draft#NothingLost, gateway-page-draft#OnlyTheDraft, gateway-page-draft#OverIsTrue
- **PAGEBUILD-007**: Of two builders who publish at once, the second is refused, nothing of theirs goes live, and the answer names who published, the release and when. It is also refused after a refresh, until the live version is in theirs.
  Required scenarios: two-builders-publish-at-once, a-refreshed-window-is-still-behind, publishes-after-taking-it-in, a-name-that-cannot-be-read, an-agent-behind-another-builder-publishes-nothing
- **PAGEBUILD-008**: A release is written down before the switch. After a stop or a lost answer the gateway knows its own release when it is live, and asking again publishes no second time.
  Required scenarios: written-before-the-switch, a-lost-answer-is-not-behind, the-record-survives-a-restart, a-record-that-cannot-be-written
- **PAGEBUILD-009**: Taking the live version in makes the artifact the first time, and later adds it as the next version. The same request answers the same version, also after a lost answer.
  Required scenarios: the-first-time-makes-the-artifact, it-becomes-the-next-version, the-same-request-again, unpublished-work-is-kept, over-a-version-that-is-not-the-newest, an-edit-lands-meanwhile, a-page-with-nothing-live, an-answer-names-the-release-it-took, a-version-made-before-a-stop-keeps-its-release, a-request-is-for-one-thing, two-windows-make-one-artifact, already-in-is-remembered, what-was-made-is-found-first, a-removed-release-does-not-block-a-request, a-deleted-artifact-does-not-block-a-request, a-refused-request-can-be-decided-again, a-forgotten-request-is-not-answered-with-another-release, what-was-taken-in-is-here
- **PAGEBUILD-010**: A page that is more than one file, too large, or whose bytes do not match their digest does not become an artifact, and nothing is written.
  Required scenarios: more-than-one-file, too-large, wrong-bytes, wrong-bytes-on-a-private-page
- **PAGEBUILD-011**: Whatever follows # in a link is dropped before anything is sent, logged or recorded. A link that is not one of the pages service this gateway uses (its scheme, host and port) is refused and nothing is sent.
  Required scenarios: the-name-after-the-hash-goes-nowhere, not-a-page-link, a-link-is-of-the-pages-service-this-gateway-uses
- **PAGEBUILD-012**: A copy is a new artifact with no page, in the folder or project the person chose. The Library's own rules say who may put something there and whose it is then ([FOLDER-009](library-folders.md)). When that place is gone or not theirs to change, the answer is `folder_not_found` or `project_not_found` and nothing is made. When the owner does not allow copies the answer is `copies_off` and nothing is made. A repeat gets its first answer, which names the copy and shows nothing of it.
  Required scenarios: a-copy-has-no-page, a-copy-is-made-in-the-folder-that-was-chosen-or-not-at-all, a-place-that-is-gone-makes-nothing-and-can-be-tried-again, copies-are-off, the-same-copy-again, the-same-copy-after-a-new-release, a-removed-release-does-not-block-a-copy
- **PAGEBUILD-013**: Trying out a version replaces the draft the person saw or none, and a draft someone else set meanwhile is answered with `stale_change`. A repeated request is done, and when it arrives twice at once both use the release that was remembered first. Closing another draft than the one there is `draft_not_found` and closes nothing.
  Required scenarios: the-first-draft, replaces-the-one-seen, someone-else-set-one, the-same-draft-again, the-same-draft-after-someone-published, closing-an-older-draft, a-closed-or-replaced-draft-does-not-go-live, a-draft-without-the-live-version-does-not-go-live, a-refused-draft-can-be-decided-again
- **PAGEBUILD-014**: Each person on the list is shown as invited, joined or waiting for the key. When it is not known whether they have the key, they are shown as joined with no check code.
  Required scenarios: who-waits-for-the-key, key-state-not-known, a-public-page-has-no-key
- **PAGEBUILD-015**: Removing someone is done when Nessa pages has closed it for them. The key is taken back after that, and a failure there does not undo the removal. When Nessa pages does not answer, the key stays theirs and the caller is told it is not confirmed; a repeat takes it back, unless they were invited again meanwhile. Whose key it is is read first, and without that nothing is removed.
  Required scenarios: removed-then-the-key, the-key-cannot-be-taken-back, removal-not-answered, whose-key-it-is-comes-first, someone-invited-again-keeps-the-key, a-key-still-owed-is-taken-back-by-a-repeat, someone-who-joined-meanwhile-loses-the-key, a-removal-whose-key-holder-is-not-known-says-so, a-key-is-owed-after-the-service-forgot, an-account-found-late-is-remembered, not-found-alone-is-no-removal
- **PAGEBUILD-016**: The whole list of a page is answered whole or as not known, never cut short.
  Required scenarios: many-pages-of-people, a-page-of-the-list-fails, a-list-that-never-ends
- **PAGEBUILD-017**: Putting an earlier copy back keeps the content it replaces as a copy and names it. A page changed meanwhile refuses it.
  Required scenarios: puts-a-copy-back, changed-meanwhile, a-copy-that-is-gone
- **PAGEBUILD-018**: Every change is written to the audit log before it is asked for and after it ended, with who asked, the page and what happened, also when it was refused or not confirmed. If the first record can't be written, nothing is asked. If the last one can't, the answer is that it is not confirmed. An email address is not in it.
  Required scenarios: before-and-after, refused-is-recorded, audit-unavailable, an-ending-that-cannot-be-recorded-is-not-confirmed, the-role-before-stays-in-the-audit, a-role-that-was-not-known-stays-not-known, a-change-that-could-not-be-remembered-is-done, no-email-in-the-audit
- **PAGEBUILD-020**: Taking a page in passes on whether the person saw it public or private, when an artifact is made, gets a version, or already has the live one. A page that is now the other is refused with `stale_change` and nothing is made. Nessa pages' word alone never makes it public here.
  Required scenarios: what-was-seen-goes-along, seen-the-other-way
- **PAGEBUILD-021**: Someone just invited can start building with no other step: reading the live page accepts the invitation. Someone who was not invited gets `page_not_found`.
  Required scenarios: the-first-use-accepts, not-invited
- **PAGEBUILD-022**: What someone takes in is an artifact of their own in the gateway's artifact store. The first version of a page is made once, also when a stop came before the page was linked to it or two people asked at once. A version goes only over the newest one of an artifact they may change, and its owner can't change until the version is written, and a repeat finds what it made. A Markdown document goes through its live text ([LIVEDOC-017](live-docs.md)): what someone is typing becomes a version first, and the request answers that there is a newer one.
  Required scenarios: the-first-version-is-the-persons-own-artifact, a-repeat-finds-what-it-made, a-stop-before-the-page-is-linked, two-people-at-once-leave-one-artifact, a-deleted-artifact-is-made-again, an-artifact-that-got-a-page-of-its-own-is-left-alone, who-may-not-edit-changes-nothing, the-next-version-goes-over-the-newest, a-document-is-added-to-under-the-people-typing, a-copy-is-made-once-and-has-no-page, a-gateway-without-a-store-says-so
- **PAGEBUILD-023**: Everyone who may publish on a gateway uses its one Nessa account, so Nessa pages can't tell them apart. Inviting someone, changing a role and putting back an earlier copy ask first whether the caller may read the page's artifact here. When that artifact is gone nobody may, until the person who published or first took in the page takes it in again, which makes it a new one. Nobody else here can: they would get a page they may not read. Publishing answers the same way when a page is opened to more people (PAGEPUB-020). A page this gateway has no record of can't be checked and is left to Nessa pages. Removing someone is always allowed.
  Required scenarios: only-who-may-read-it-opens-a-page-to-others, a-colleagues-page-is-not-opened-to-others
- **PAGEBUILD-019**: The stand-in for Nessa pages and the adapter that builds each HTTP request pass the same tests, with answers that are slow, lost, refused and malformed.
  Required scenarios: same-answers, lost-answers, malformed-answers

- **PAGEBUILD-024**: One request works for one sign-in from start to end, and holds its pass ([KEYRUN-013](account-key-connection.md)). After signing out it sends nothing more, also when somebody else signs in meanwhile. The next request works for whoever is signed in then. The sign-in is opened once, and the download, the record of whose page it is, a release that is made, the keys of a private page and the page in the answer all use that one. So a page that is taken in while the sign-in changes is never filed for the next person.
  Required scenarios: one-request-never-works-for-two-sign-ins, nobody-signed-in-opens-nothing, a-page-is-filed-for-the-person-who-asked, the-gate-asks-as-the-sign-in-that-publishes, every-part-uses-the-sign-in-that-was-opened, someone-else-signs-in-during-the-download, someone-else-signs-in-during-a-removal, keys-work-only-for-the-sign-in-of-the-request, signing-out-waits-for-the-keys

## Bounds

With v versions of the artifact (at most 200), t taken releases written down for
the page and p people on the list:

| Work | Cost |
|---|---|
| Whether a version has a release | O(v · t) comparisons of digests, no file is read |
| Take in, copy | One file, at most the size an artifact may have |
| Whole list | O(p), at most 200 pages of 50 |
| Records for a page | One row per release made or taken in here |
| Remembered requests | 2,000 rows |

A person is waited for at Nessa pages at most as long as the HTTP client allows.
No lock is held while it answers. Two requests for one page are put in order by
Nessa pages' revision and the artifact's newest version, not by this gateway.

## Plan

- [x] `models` Both state pages, with fourteen planted mistakes that the models catch.
- [x] `core` `nessa-builders-core` with its proofs.
- [x] `steps` `nessa-builders`: ports, stand-ins, the record of releases, people, taking in, copying, drafts and saves.
- [x] `adapter` The same port tests on the stand-in and through the requests and answers of the contract. The HTTP client itself is the publishing part's.
- [x] `gateway` The handlers in `product/page_people.rs` and `product/page_builds.rs`, and `page.standing`.
- [x] `join` The server builds `PageBuilders` over the artifact store, publishing and the signed-in account.
- [x] `keys` Private pages: `BuilderKeys` of shared documents answers `PageKeys`. When shared documents could not start, `PageKeysNotReady` refuses what needs a key.

## Verification

- `node scripts/state-docs/check.mjs --models --page=gateway-page-builders --page=gateway-page-draft`
- `node scripts/state-docs/probe-models.mjs --page=gateway-page-builders --page=gateway-page-draft`
- `cargo kani` in `crates/nessa-builders-core`
- `cargo test -p nessa-builders`
- `cargo test -p nessa-gateway --lib page_builders`
- `node verification/eval/src/run.ts --only PAGEBUILD-005`: 40 steps in random order with restarts, on a real gateway
- `node verification/eval/src/run.ts --only PAGEBUILD-007`: an agent in the window that is behind another builder
