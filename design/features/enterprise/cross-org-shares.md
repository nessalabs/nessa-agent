# Sharing work across sibling organizations

## User intent

Saurav (2026-12-06): "yeah lets have the ability to share with other org".
Organizations in one enterprise share chats, projects and issues with each
other's people and teams, with the same roles as today (read, comment, use),
and each organization can turn sharing in or out off. Outside contractors are
not the primary case now.

This extends phase 8 resource shares
(`docs/state/services/auth/auth-resource-shares.md`), which today allow only
subjects of the resource's own organization.

## Requirements

- **XSHARE-001** [model]: A cross-organization grant commits only while, in the resource organization's held view, both organizations are Joined, its sharing out is On and the subject's organization has sharing in On; and every access checks the same at that moment, so a rule turned Off refuses access without deleting the share.
  Model rules: enterprise-cross-org-share#GrantNeedsBothRules, enterprise-cross-org-share#AccessNeedsBothRulesNow, enterprise-cross-org-share#GrantNeedsFreshView
- **XSHARE-002** [model]: When the resource organization applies a view where a sibling is no longer Joined, every share to that sibling's teams ends, and every share to a person ends unless the person is a member of the resource organization or of another Joined sibling with sharing in On. This is decided at that moment and is not undone if another sibling later turns sharing in back on.
  Model rules: enterprise-cross-org-share#NoShareAfterLeave, enterprise-cross-org-share#TeamShareStaysWithItsOrg
- **XSHARE-003** [model]: A share to a person is usable by that person as a member of the resource organization or as a visitor vouched by any Joined sibling that lists them, and by nobody else; roles are respected; a visitor never grants or revokes.
  Model rules: enterprise-cross-org-share#PersonShareFollowsThePerson, enterprise-cross-org-share#RoleRespected, enterprise-cross-org-share#NoResharing
- **XSHARE-004** [model]: A turn a visitor drives is charged to the resource organization and recorded under the visitor's org-qualified principal, never under one of its own people.
  Model rules: enterprise-cross-org-share#ResourceOrgPays
- **XSHARE-005** [model]: A subject organization turning Hidden ends no share and refuses no access.
  Model rules: enterprise-cross-org-share#HidingKeepsShares
- **XSHARE-006**: `shares.getCandidates` offers people and teams across the enterprise, each tagged with its organization, never a Hidden organization's people or teams unless already shared with, and `shares.set` accepts a person (enterprise id) or a team (organization and group).
  Required scenarios: candidates-across-orgs, hidden-not-offered, grant-person, grant-team, grant-refused-sharing-off
- **XSHARE-007**: A chat, project and issue shared from B to a person of A are read, commented and used from A's window; a reshare is refused; stopping the share, A leaving, or B turning sharing out off ends or refuses access.
  Required scenarios: read-chat, comment-chat, use-chat, read-issue, project-tabs, reshare-refused, stop-share, home-leaves, sharing-out-off
- **XSHARE-008**: Every cross-organization share change is audited with target, before and after, cause and initiator, including ends caused by a view.
  Required scenarios: grant-audited, end-by-view-audited

## Plan

- [x] `model` CrossOrgShare with negative controls (E0a).
- [ ] `subjects` share subjects, Cedar for chats, projects and issues, candidates, ending rules (E4 PR 2).
- [x] `desktop` other organizations in the Share dialog, Shared with you across organizations (E6b).
- [ ] `stress` steps `crossOrgShare`, `orgSharingOff`, `orgLeaves`, `orgHidden` (E4, E5).

## Adversarial review

See the contracts doc, section "Review". The model found that a Hidden
organization's membership rows must still reach the resource organization for
people and team members it shares with, or hiding would end access; and that
needs must list the members of shared teams.

## Verification

Model: `docs/state/services/enterprise/cross-org-share.md`, controls in
`scripts/state-docs/probes/cross-org-share.mjs`.
