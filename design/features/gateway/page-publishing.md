# Feature: Publishing an artifact as a page

## User intent

Saurav, 2026-12-22: people create, publish and use shared apps and docs from
Nessa on nessa.page. "One app = one link = one shared state", and a private
doc's name is never told to Nessa's servers. An agent asks the person before it
publishes anything.

The shapes are in `protocol/product/v1.json`
([the app contract](nessa-cloud-app-contract.md)). Nessa pages owns the page,
its releases and its change numbers. The gateway owns which page an artifact
here has, and the one switch each request may send.

## Rules

Each check named `spec_pagepub_…` is in `crates/nessa-publish/tests/pages/`.

| ID | Rule | Check |
| --- | --- | --- |
| PAGEPUB-001 | A request puts its version live at most once: after a lost answer, a late arrival, a restart, or the same request sent again. A request belongs to the account and the change it was first sent for, and is saved before anything is sent. | Model `PublishedOnce`; Kani `proof_pagepub_001_*`; `spec_pagepub_001_*` lose the answer at every step |
| PAGEPUB-002 | An artifact has one page. Two first publishes at once, or a second try after no answer, use the same one. | Model `OnePage`; Kani `proof_pagepub_002_*`; `spec_pagepub_002_*` |
| PAGEPUB-003 | A publish replaces only what the person was looking at. If the page moved, nothing changes and they are told what is there now, and by whom. | Model `DecidedOnWhatWasSeen`; Kani `proof_pagepub_003_*`; `spec_pagepub_003_*` |
| PAGEPUB-004 | "Published" and "refused" are said only when they are known. Otherwise the answer is `publish_unconfirmed`, and the same request finds out. A refusal that follows a lost answer says nothing about the lost call, and neither does a version that is no longer listed, nor a repeat that reaches nobody. | Model `TrueAnswers`; `spec_pagepub_004_*` |
| PAGEPUB-005 | A private page's files leave this computer locked with the page's key, and its title is never sent. Model `OpenOnlyByChoice`: the gateway trusts its own record of who may open the page, never the service's word. That is everyone, whoever has the link, or only the people added. Closing counts in that record from the moment it is asked for. Opening, to everyone or by a link, counts only once the page is seen that way, under the chosen name, at the one revision the move makes. An old opening, or an old first publish, does not open the page after something newer chose its access. A name that was never sent is forgotten. | `spec_pagepub_005_*` |
| PAGEPUB-006 | What can't be a page, or a request id already used for something else, is refused before anything is sent. So is a page this computer has no key for. | `spec_pagepub_006_*`; `a_malformed_request_is_refused_before_anything_is_asked` in `crates/nessa-gateway-cloud/tests/methods/publish/mod.rs` |
| PAGEPUB-007 | Every change is recorded before it is sent and after it ends: who asked, whether an agent did, what, which change they decided on, what was there before, and how it ended. Without the first record nothing is sent. An agent's question and how it ended are recorded too, also when no card could be shown or the answer could not be checked. | `spec_pagepub_007_*`, also in `crates/nessa-gateway-cloud/tests/methods/publish/mod.rs` |
| PAGEPUB-008 | Going back puts an earlier release live, once, and only one that was live before. | `spec_pagepub_008_*` |
| PAGEPUB-009 | Taking down, options and deleting answer as they really ended after a lost answer, and change nothing when decided on an old page, also when somebody else already made the same change. | `spec_pagepub_009_*` |
| PAGEPUB-010 | Switching between public, link only and private publishes the version people had again, once. What would stop the publish is checked before the page moves, a missing key for the link too, also when the request is sent again, and once it moved, no answer says that nothing changed. When another computer switched it, nothing is sent (`access_changed`) until the person says here which it should be. | `spec_pagepub_010_*` |
| PAGEPUB-011 | Live settings have their own change number. | `spec_pagepub_011_*` |
| PAGEPUB-012 | Of two answers about a page, the one with the higher `seen` is the newer, also over a restart. An answer gets its number after the page was read, and a page that somebody was told something newer about meanwhile is read again. A repeated request shows the page as it is now. | `spec_pagepub_012_*` |
| PAGEPUB-013 | Before a page is switched between public and private, publishing asks the owner of its shared content whether that content can go along, and refuses while nothing has moved. After the move the content is settled before the version is published again, and the owner of the content hears when live settings change, also when the answer was lost. Where a gateway can't move an app's content, `accessFixed` says so before anyone presses and `pages.setAccess` refuses with `shared_content_stays`. | `spec_pagepub_013_*`; `access_and_live_settings_are_changed_on_the_page` |
| PAGEPUB-014 | An agent publishes only through `publish_page`, and only after a person allows a card that names the artifact, version, access, address and the agent's note, and says when the page is taken down now. What is published is what the card showed: with another account signed in meanwhile, or another address, nothing is (`stale_change`). No answer, "Deny", or a turn that ended before the switch is saved publishes nothing, in every access mode. | `spec_pagepub_014_*` in `crates/nessa-conversation/tests/conversation/publish_page.rs`, `crates/nessa-publish/tests/pages/` and `crates/nessa-gateway-cloud/tests/methods/publish/mod.rs`; evaluation story `publish-page-agent-asks-first` |
| PAGEPUB-015 | The person who allows it must be allowed `pages.publish` themselves, in the chat's organization, decided by Cedar when they answer. An agent can't change who may open a page that exists. | `spec_pagepub_015_*` in `crates/nessa-gateway-cloud/tests/methods/publish/mod.rs` |
| PAGEPUB-016 | A private page is locked with the one key of its room, which every computer of the person gets. The key is made by the account key of the account that publishes, and for nobody who signs in meanwhile. Its name comes from the room, so a page that gets a new room gets a new key. Before a page is moved, Nessa Cloud is asked whether the account key works here now; what was known before is not enough. Without the account key, with the vault locked, signed out, or with a history that can't be written, nothing is made, and the answer says which it was. The history of the key names the agent that asked. | `spec_pagepub_016_*` in `crates/nessa-gateway-cloud/tests/methods/computer/account_key.rs`; evaluation story `publish-page-privately` |
| PAGEPUB-017 | Somebody else's page is built on here once it is taken in: it gets one artifact here, for good while that artifact exists. Its versions leave open only when the person said they see it public and it is public, and with the key in the link only when they said they see it link only and it is. What they said last counts, an old repeat changes nothing, and the owner's own choice never changes this way. A private page's files are locked with its owner's key, also when a builder publishes, and nothing is sent when that key isn't here. | `spec_pagepub_017_*`; `PageAccess`: `OpenOnlyByChoice` |
| PAGEPUB-018 | A draft is a release of the page's own artifact that is not put live. The same request makes it once. It goes live by `pages.restoreRelease` while it is the page's draft. | `spec_pagepub_018_*` |
| PAGEPUB-019 | Before a version or a draft goes live, building together is asked whether it has the live one in it. ([PAGEBUILD-004 and 007](page-builders.md)). If not, nothing is sent, and `stale_change` names who published, the release and when. With no answer, nothing goes live. A release that was live before may always go live again. | `spec_pagepub_019_*`; `the_gate_names_builders_forgets_deleted_pages_and_is_shut_without_an_answer` |
| PAGEPUB-020 | Only someone who can read the artifact opens its page to more people: makes it public or link only, or chooses how it is used together while that is on. Everyone who manages the gateway shares its Nessa account, but may not read each other's artifacts. Closing a page needs no such reading. | `spec_pagepub_020_*` |
| PAGEPUB-021 | A draft goes live only while it is the draft, also when somebody closes or replaces it in the last instant. The switch tells Nessa pages that it puts the draft live, and Nessa pages decides on the draft it has then. A refused draft is `stale_change`, and a repeat of that request is refused too. A version that was live before still goes back live when it wasn't asked for as the draft. One limit: when a request got lost on the way, was refused on the second try, and the same release is made the draft again, the lost request can still arrive and put it live. It is the draft then. | `spec_pagepub_021_*`; model run `builders-publish-in-any-order` |
| PAGEPUB-022 | Every call to Nessa pages holds the pass of the sign-in it is made for ([KEYRUN-013](account-key-connection.md)). Signing out waits up to 10 seconds for a call under way. What was not sent by then is not sent, also not for the same person after they sign in again, until the request is repeated. | `spec_pagepub_022_*`; story `signing-out-halfway-publishes-nothing-more` |
| PAGEPUB-023 | A page that is open to anyone with its link is always locked. Its key belongs to the link, is made before the page moves, and is part of the link after `#`, which browsers never send. So whoever has the link can read the page, and Nessa Cloud can't, also while Nessa's servers may unlock other things ([ACCTKEY-032](account-key.md)). `pages.get` and `pages.list` give the link only to who may read the artifact in Nessa, and only while the page is link only. For a page made on another computer no artifact is here to ask about, so there the right to read pages is enough. When the artifact was deleted here, its page has no link here either. An agent that publishes gets no address for such a page. A key that is not this page's own link key is never put in a link or used to lock. A link that can't be read right now leaves the page as it is, without a link. The link is in no record. Link pages can't be copied or searched. | `spec_pagepub_023_*`, also in `crates/nessa-gateway-cloud/tests/methods/computer/account_key.rs`; `a_link_only_page_shows_its_link_and_gets_a_new_one` in `crates/nessa-gateway-cloud/tests/methods/publish/mod.rs` |
| PAGEPUB-024 | The owner can replace the link (`pages.replaceLink`). The earlier link stops opening the page and the new one opens it, once for one request, also after a lost answer. It keeps the key, so nothing is locked or published again: who kept the old link and the files can still read what they already have. A page without a link is not given one this way. | `spec_pagepub_024_*` |

## Assumptions

- Nessa pages keeps the request ids of `createPage` and `startRelease`, and
  makes a change that names a revision at most once, ever
  ([releases](https://github.com/nessalabs/nessa-pages/blob/build/nessa-cloud/contract/releases/releases.md)).
- Whether an app has shared content is Nessa pages' to say (`hasContent`).
  An app it says nothing about counts as having some.
- Content written between the last look and the switch is not lost: Nessa pages
  keeps the old room for its owner for 7 days.

- A room's key can only be made once the room exists, so a page that turns
  private is down for that moment. If the key can't be had just then, the answer
  is `publish_unconfirmed`, and the same request sent again finishes it. When something
  else changed the page meanwhile, publishing it again is what brings it back.
- The gateway knows a link key by its name, which only this page's links get.
  It doesn't know which of several is the newest: another computer of the same
  person may have made it. So a service that lies could name the key of a link
  that ended, and who had that link could read on with the service's help.
- `nessa call` and `nessa mcp` read pages only with a credential that may manage
  credentials. Such a credential gets the link too, as the window does.
- A key that someone replaced answers `account_key_missing` here. What to do
  about it is said by `accountKey.getStatus`.

## Plan

- Models: [`PagePublish`](../../../docs/state/services/gateway/page-publish.md)
  and [`PageAccess`](../../../docs/state/services/gateway/page-access.md), with a
  negative control for each rule.
- `crates/nessa-publish-core`: the decisions, with no I/O. `nessa-publish`: the
  steps, ports, the HTTP client, the ledger (SQLite) and a stand-in for Nessa
  pages that can refuse, go quiet, lose an answer or deliver late. The same
  tests run over the stand-in and the real client.
- `crates/nessa-gateway-cloud/src/nessa_cloud/publish`: adapters to the signed-in
  account, the account key, artifacts, the audit files and Cedar. `methods/pages/`: the answers to the app.
- Work is O(bytes of the version) for a publish and O(rows of a page) for a
  list. One artifact's changes take turns; others don't wait for them.
- Left to others: the card's words and look in the window, from `publish` on the
  approval (D3; until then the window shows the tool's name and what it asked), moving shared content (G7),
  people and copies (G8).
