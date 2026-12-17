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
- **ENTDIR-004**: `directory.search` finds people across the enterprise by name or email with their Listed organizations, pages of 32, and never returns a person or organization the caller's view does not hold.
  Required scenarios: finds-sibling-person, hidden-org-not-found, needed-person-still-shown, pages-of-32, stale-view-refused
- **ENTDIR-005**: Turning an organization Hidden removes its people and teams from other organizations' search on their next view, ends no share and no live session, and turning it Listed again brings them back.
  Required scenarios: hide-removes-from-search, hide-keeps-shares, list-again
- **ENTDIR-006**: An organization admin sets the organization's rule; a member cannot; the enterprise default applies where the organization has set none.
  Required scenarios: org-admin-sets-rule, member-refused, default-applies

## Plan

- [x] `model` OrgPublication with negative controls (E0a).
- [x] `model` OfferDelivery with negative controls (E0b, after Codex found a replayed offer came back).
- [ ] `publish` publication and the rule in the organization link (E2).
- [ ] `search` `directory.search` and `directory.teams` (E5).
- [ ] `stress` steps `enterpriseDirectory`, `orgHidden` (E5).

## Adversarial review

See the contracts doc, section "Review". The model found that sending no
membership rows for a Hidden organization ends access for people already
shared with, which breaks "hiding stops discovery only"; and that checking a
need against what an organization can see now loses a need that races with
hiding. Both are fixed in the rules above. The authority review then found
that "a need for anyone ever sent" let a sibling keep a Hidden organization's
rows without any share; needs are now tied to live offers.

## Verification

Model: `docs/state/services/enterprise/org-publication.md`, controls in
`scripts/state-docs/probes/org-publication.mjs`; offers out of order:
`docs/state/services/enterprise/offer-delivery.md`, controls in
`scripts/state-docs/probes/offer-delivery.mjs`. The rule in code:
`crates/nessa-enterprise/tests/decide.rs` checks every reachable record keeps
no live offer at or below its withdrawal mark.
