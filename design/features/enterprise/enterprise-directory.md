# Enterprise people directory

## User intent

Saurav (2026-12-06): "by default we do allow seeing other people in the
company, right? Like when we search in our catalog, we should be able to see
people from other organizations as well." And: "each org can still own that,
and what becomes searchable across orgs is kind of like by default we allow
that to be searchable. And if a particular org doesn't want that to be
searchable across company, then the company wouldn't show it based on what the
org defines."

So: people are findable across the enterprise by default; an organization can
hide itself; the organization's rule decides and the enterprise only applies
it. Seeing a person never shows their work.

## Requirements

- **ENTDIR-001** [model]: An organization's publication of its members, team names, rule and needs is accepted only from a Joined organization and never replaced by an older one.
  Model rules: enterprise-org-publication#OnlyJoinedOrgsPublish, enterprise-org-publication#PublicationNeverGoesBack
- **ENTDIR-002** [model]: A Hidden organization's people, membership rows and team names reach another organization only for people that organization already shares with (its needs), and those keep arriving while they are members of any Joined organization.
  Model rules: enterprise-org-publication#HiddenPeopleNotSent, enterprise-org-publication#HiddenMembershipOnlyForNeeds, enterprise-org-publication#HiddenTeamsNotSent, enterprise-org-publication#NeededPeopleStillSent, enterprise-org-publication#NeededMembershipStillSent
- **ENTDIR-003** [model]: A need is accepted only while the enterprise holds a live offer from that organization to that person or team, stays accepted after their organization hides, and lapses when the offer is withdrawn; a withdrawn or left offer never comes back when an old offer arrives late or again; so a sibling cannot keep receiving a Hidden organization's rows without a share.
  Model rules: enterprise-org-publication#NeedsOnlyWithLiveOffer, enterprise-org-publication#OfferedNeedsKept, enterprise-org-publication#HiddenNeedsTheirOffer, enterprise-offer-delivery#NoWithdrawnOfferLive
- **ENTDIR-004**: `enterprise.searchPeople` reads only the view the gateway holds: it finds the people that view holds (the organization's own members, members of Joined Listed organizations, and people it shares with) by name or verified email, case and surrounding spaces ignored, never a Removed person, sorted by name and then person id, in pages of at most 32 (fewer when the next would not fit the page's bytes); each person comes with their organizations the caller may see (its own first, then Joined Listed ones, at most 32), never a Hidden one; it is refused `directory_view_too_old` while the held view is older than its maximum age, and `not_allowed` to a paired device.
  Required scenarios: finds-sibling-person, hidden-org-not-found, needed-person-still-shown, pages-of-32, stale-view-refused, query-matches-name-or-email, search-in-enterprise-of-one
- **ENTDIR-005**: Turning an organization Hidden removes its people and teams from other organizations' search on their next view, ends no share and no live session, and turning it Listed again brings them back.
  Required scenarios: hide-removes-from-search, hide-keeps-shares, list-again
- **ENTDIR-006**: Owned by ENTORG-018 (the organization's rule lives in its registry, only an organization admin sets it, and the enterprise's default applies while none is set); this rule names no check of its own.
- **ENTDIR-007** [model]: A search a page at a time never sends a person twice, never sends someone the view held at that page does not hold, and finds everyone every view during the search held, because each page starts strictly after the last key sent in the view held then; a person's name can change, which moves their key, so every cursor of one search carries the revision of the view its first page was read from and a page is refused `page_expired` (the client starts again) when the held view is older than that or a person the query matches changed after it.
  Model rules: enterprise-directory-paging#NoDuplicate, enterprise-directory-paging#OnlyHeldPeople, enterprise-directory-paging#FoundEveryStablePerson, enterprise-directory-paging#NeverBack, enterprise-directory-renames#NoDuplicate, enterprise-directory-renames#FoundEveryStablePerson
  Required scenarios: view-changes-between-pages, rename-between-pages, change-outside-the-query-keeps-the-cursor
- **ENTDIR-008**: `enterprise.listTeams` answers the caller's own organization's teams from its registry, each member named by the person id the held view lists (a member the enterprise has not bound yet is left out), and another organization's teams only while the held view names them (that organization Joined and Listed), with members only for a team the caller's organization shares with (`null` otherwise); sorted by name, cut to one frame with `complete` false.
  Required scenarios: own-teams-from-registry, sibling-teams-only-while-listed, own-teams-in-enterprise-of-one

## Plan

- [x] `model` OrgPublication with negative controls (E0a).
- [x] `model` OfferDelivery with negative controls (E0b, after Codex found a replayed offer came back).
- [x] `publish` publication and the rule in the organization link (E2, ENT-2c).
- [x] `model` DirectoryPaging with negative controls (E5).
- [x] `model` DirectoryRenames with negative controls (E5, after Codex found renames move the sort key).
- [x] `search` `enterprise.searchPeople` and `enterprise.listTeams` (E5).
- [x] `eval` `enterprise-directory-search.ts` and `enterprise-directory-teams.ts` in an enterprise of one (E5).
- [x] `eval` searching a sibling organization through a served authority, and hiding it mid-run, once a gateway can join one (`verification/eval/enterprise/stories/enterprise-directory-cross-org.ts`).
- [x] `contracts` §5 and §7 say what the directory reads and answers (agreed with the contracts owner).

## Adversarial review

See the contracts doc, section "Review". The model found that sending no
membership rows for a Hidden organization ends access for people already
shared with, which breaks "hiding stops discovery only"; and that checking a
need against what an organization can see now loses a need that races with
hiding. Both are fixed in the rules above. The authority review then found
that "a need for anyone ever sent" let a sibling keep a Hidden organization's
rows without any share; needs are now tied to live offers.

## Verification

- ENTDIR-004: `prop_entdir_004` and `spec_entdir_004_*` in
  `crates/nessa-enterprise/tests/view.rs` (every reachable view of a three
  organization enterprise against the contract's reading);
  `verification/eval/enterprise/stories/enterprise-directory-search.ts`
  (search-in-enterprise-of-one);
  `verification/eval/enterprise/stories/enterprise-directory-cross-org.ts`
  (finds-sibling-person, hidden-org-not-found).
- ENTDIR-005: `spec_entdir_005_*` in `crates/nessa-enterprise/tests/view.rs`;
  `verification/eval/enterprise/stories/enterprise-directory-cross-org.ts`
  (hide-removes-from-search, list-again).
- ENTDIR-006: ENTORG-018's checks.
- ENTDIR-007: models `docs/state/services/enterprise/directory-paging.md`
  and `docs/state/services/enterprise/directory-renames.md`, controls in
  `scripts/state-docs/probes/directory-paging.mjs` and
  `scripts/state-docs/probes/directory-renames.mjs`;
  `spec_entdir_007_view_changes_between_pages`,
  `spec_entdir_007_rename_between_pages` and
  `spec_entdir_007_change_outside_the_query_keeps_the_cursor` in
  `crates/nessa-enterprise/tests/view.rs`.
- ENTDIR-008: `spec_entdir_008_sibling_teams_only_while_listed` in
  `crates/nessa-enterprise/tests/view.rs`;
  `spec_entdir_008_own_teams_from_registry` in
  `crates/nessa-enterprise/tests/link/link_tests.rs`;
  `verification/eval/enterprise/stories/enterprise-directory-teams.ts`;
  `verification/eval/enterprise/stories/enterprise-directory-cross-org.ts`
  (sibling-teams-only-while-listed).

Model: `docs/state/services/enterprise/org-publication.md`, controls in
`scripts/state-docs/probes/org-publication.mjs`; offers out of order:
`docs/state/services/enterprise/offer-delivery.md`, controls in
`scripts/state-docs/probes/offer-delivery.mjs`. The rule in code:
`crates/nessa-enterprise/tests/decide.rs` checks every reachable record keeps
no live offer at or below its withdrawal mark.
