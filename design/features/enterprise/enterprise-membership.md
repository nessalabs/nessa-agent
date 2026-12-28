# Enterprise membership and views

## User intent

Saurav (2026-12-06): "I do want to have a concept of an enterprise, and that
has several organizations ... if most companies have one enterprise, one org,
and several teams, then we can fit that easily. And if they have one company,
three different orgs, which might have different isolation criteria within the
orgs, we can handle that properly ... We do need that shim layer on top of
organizations to say which organizations belong to which company." He chose
the shape where the enterprise owns who a person is (Slack Enterprise Grid),
and asked for a plan with contracts and parallel work streams before code.

The goal: one enterprise above one or more organizations, without weakening
the organization as the boundary of work, keys, budgets and audit. A solo
organization must keep working exactly as today. The suggested approach ("a
shim layer") holds: this feature is that layer, plus each organization's
signed copy of it.

This feature owns which organizations an enterprise holds, and how an
organization keeps its copy of enterprise facts current. Contracts:
`docs/design/enterprise-layer/contracts.md`. Decision record:
`docs/adr/todo/1884-enterprise-above-organizations.md`. Tracking issue:
nessa-agent#1884.

## Requirements

- **ENTORG-001** [model]: An organization is joined to exactly one enterprise at every moment; joining needs an enterprise admin's invite and the organization admin's acceptance of that same invite, an acceptance is never reused, and an organization whose leave finishes is at once an enterprise of one.
  Model rules: enterprise-org-set#OneEnterprisePerOrg, enterprise-org-set#EveryOrgInOneEnterprise, enterprise-org-set#JoinNeedsBothSides, enterprise-org-set#AcceptanceNotReused, enterprise-org-set#InviteUsedOnce
- **ENTORG-002** [model]: Every enterprise change commits only against the revision its writer read, and the revision never goes down.
  Model rules: enterprise-org-set#NoLostUpdate, enterprise-org-set#RevisionNeverLowered
- **ENTORG-003** [property]: The authority's one write rule, `decide`, answers by the order contracts section 3 states, and every commit writes exactly what that section says (including the enterprise of one a join retires and a finished leave creates), for every change over a small domain of orgs, invites, people and revisions, from every record reachable within five changes of a new served enterprise or of one holding two joined organizations.
- **ENTORG-004** [model]: An organization applies only a view signed by its pinned enterprise key (which key it pins is ENTORG-013), and only a newer one: a higher revision, or the same revision signed later. Its held revision never goes down, and nothing a view it applied removed is ever treated as present again.
  Model rules: enterprise-view#OnlyPinnedKeyAccepted, enterprise-view#ViewNeverGoesBack, enterprise-view#RemovalAppliedSticks, enterprise-view#QuietEnterpriseStaysFresh
- **ENTORG-005** [model]: While the held view is past its maximum age, the organization admits no visitor, vouches for no one, grants no cross-organization share and ends every visitor session, and age alone never refuses its own members.
  Model rules: enterprise-view#CrossOrgNeedsFreshView, enterprise-view#OldViewEndsVisitors, enterprise-view#OwnMembersNotCutByAge, enterprise-visitor-session#VouchNeedsFreshView, enterprise-cross-org-share#GrantNeedsFreshView
- **ENTORG-006** [property]: `view_for(org)` over a small domain of orgs, people, policies and needs sends exactly the records, membership rows and team names the contract's filter allows, and nothing else.
- **ENTORG-007**: Every adapter of `EnterpriseStore` (memory, SQLite, Postgres) answers as `decide` does, and commits exactly one of several changes racing on one revision.
  Required scenarios: contract-memory, racing-changes-memory, contract-sqlite, racing-changes-sqlite, contract-postgres, racing-changes-postgres
- **ENTORG-008**: An organization joins an enterprise and leaves it again through the product methods, with the key proof checked, a second enterprise's join refused while the first holds it, and the organization working as an enterprise of one afterwards.
  Required scenarios: join-two-orgs, join-refused-while-held, leave-becomes-solo, invite-expired, acceptance-for-old-invite-refused, join-refused-identity-mismatch
- **ENTORG-009**: A solo organization behaves exactly as today: no new process, no new sign-in, the same people, shares and settings, and `enterprise.get` shows an enterprise of one.
  Required scenarios: fresh-local-gateway, fresh-hosted-gateway, status-of-one
- **ENTORG-010**: With the authority unreachable past the view's maximum age, an organization keeps serving its own members, refuses cross-organization work with `enterprise_view_too_old`, and recovers on the next signed view.
  Required scenarios: authority-down, authority-back
- **ENTORG-011** [model]: A finished leave keeps every person the organization bound, with the same id and record. The store keeps one carried set per organization: a bind by the organization adds the person (while Joined or Leaving), a join sets it to the people the join listed, and a leave or removal adds every member of the kept publication in the same commit. The enterprise of one a finished leave makes holds exactly that set. A Leaving organization cannot publish. A person added from the directory is kept only if a publication listed them before the leave started; the organization's link publishes before it asks to leave (held by ENT-2b), so its own leave keeps all its members. Nobody else is carried: not a member dropped before the last publication, not a person another organization bound.
  Model rules: enterprise-leave-carry#KeepsEveryoneBound, enterprise-leave-carry#KeepsLastPublication, enterprise-leave-carry#KeepsNobodyElse
  Required scenarios: bound-while-leaving, leave-hands-over, last-publication-kept, join-listed-kept, dropped-member-left-behind, other-binds-left-behind
- **ENTORG-012** [model]: A join never undoes a standing decision. The store reads who holds the organization inside the join, with each person's standing in the enterprise of one, and refuses the join with `standing_relaxed` while any listed person is less restricted in the destination (Active, then Suspended, then Removed).
  Model rules: enterprise-join-standing#JoinKeepsStanding
  Required scenarios: suspended-after-acceptance, removed-after-acceptance, stricter-destination-joins

- **ENTORG-013** [model]: The authority signs every view with its keyring's current key and sends the newest rotations it keeps, one unbroken chain to that key; two replicas rotating from one keyring make one rotation and a deposed replica makes none; an organization follows the kept chain to the newest key, and one further behind than the chain reaches is told so rather than reading the view as a forgery; it only ever pins a key the authority made, never one it dropped, whatever a forger, a late view or a dropped key sends.
  Model rules: enterprise-authority-key-rotation#PinnedOnlyHonest, enterprise-authority-key-rotation#OneKeyPerGeneration, enterprise-authority-key-rotation#DeposedNeverRotates, enterprise-authority-key-rotation#ChainLinked, enterprise-authority-key-rotation#CurrentViewNeverUnknown, enterprise-authority-key-rotation#GapOnlyPastTheChain, enterprise-authority-key-rotation#OldViewNeverBehind

- **ENTORG-014**: An organization drops a view or rotation changed after signing, or signed by a key it does not pin, never again accepts a key a rotation replaced, and signer and verifier agree on the canonical bytes the protocol vectors name.
  Required scenarios: signed-view-applies, altered-view-dropped, altered-rotation-dropped, unpinned-key-dropped, rotation-followed, dropped-key-refused, replayed-rotation-changes-nothing, stale-view-after-rotation, rotation-race-once, deposed-rotation-refused, kept-rotations-bounded, behind-rotations-reported, behind-rotations-need-every-check, forged-chain-pins-nothing

- **ENTORG-015**: Settings › Enterprise, listed only in an enterprise of more than one organization (WORKSP-005), shows what the active gateway's `enterprise.get` answers: an organization alone shows its name and "Just this organization"; a served enterprise shows its name, the person's role as the gateway reads it from the view's enterprise admins, the view's age in whole minutes, "Sharing paused" only when the gateway says the view is too old, and its organizations in the gateway's order; a gateway with no organization link yet (no native enrollment) says it is not set up for an enterprise. It reads when opened and again a minute after each read settles while open, one read at a time, shows only the newest answer for the gateway asked about now, keeps the last answer when a later read fails and says so, and decides nothing itself. Your own organization's row opens its page, which shows the organization's rule as `organization.getPolicy` answers it and changes it only with `organization.setPolicy` at the revision it read, one save at a time, showing the rule being saved and then the saved rule until a read at that revision or later arrives, and reading the rule again after every answered save; a refused save says why. "Leave enterprise…" asks `enterprise.leave` once, only after the confirmation, and reads the status again once answered; a refusal says why and offers the leave again, and an answer to any earlier ask changes nothing. A leave answered returns to the enterprise page and reads the status again whatever read was in flight. A change builds on the rule shown and the newest revision known, the switches stay off from an answered save until the read that follows it lands, the newest refusal replaces an older one, and a leave refused as unavailable, or whose answer was lost, reads the status again. Others' organizations open nothing: the view does not carry their rule.
  Required scenarios: newest-read-shown, other-gateway-never-shown, view-age, of-one-page, served-page, view-too-old, reads-again, refusals, stale-kept, settings-window-of-one, org-page, rule-saved, rule-refused, leave-asked, leave-refused, stale-answer-dropped, one-save-one-leave, leave-after-confirmation, reread-after-save, saved-rule-shown, next-change-on-saved, newest-refusal, no-change-while-rereading, org-page-switches-and-leave-lifecycle
- **ENTORG-016** [model]: An organization's own leave keeps every member its registry had when the leave was asked. The link holds the registry still from the snapshot it publishes until the leave is answered, publishes that snapshot first and asks to leave only once the publication committed; while Leaving it binds each new member and publishes nothing. This holds with answers that arrive late, after the link gave up, or never, assuming the authority finishes a leave no sooner than the view's maximum age after the leave commits.
  Model rules: enterprise-org-link-leave#AnsweredLeaveKeepsMembers, enterprise-org-link-leave#LeaveKeepsEveryMember
- **ENTORG-017**: The organization publishes its members, admins, teams with their members and rule at its registry revision, at start and whenever the registry changes. Each member's enterprise person is the one the held view lists as the organization's member with that member's sign-in binding; a member it does not list is bound first, so the enterprise record stays the one place that maps a member to a person and the gateway keeps no map of its own. A registry write that changes nothing the enterprise sees publishes nothing.
  Required scenarios: publish-at-start, listed-not-rebound, unchanged-not-republished, dropped-member-leaves-the-publication, member-of-another-issuer-not-bound, member-without-sign-in-bound-only-under-the-local-issuer, removed-person-left-out, registry-down-publishes-nothing, too-large-binds-nobody, no-view-publishes-nothing
- **ENTORG-018**: The organization's rule (listed or hidden in the directory, sharing out, sharing in) lives in its registry, is set only by an active organization admin who manages credentials (Cedar `organization.manage`) at the revision they read, keeps who set it, and reaches the enterprise only through the organization's next publication.
  Required scenarios: rule-set-by-admin, rule-reaches-the-enterprise-by-publication
- **ENTORG-019**: `enterprise.leave`, by an organization admin, records in the registry who asked (and, once answered, what came of it; a leave whose outcome could not be recorded is answered `unavailable`, not `leaving`), publishes first and records the leave, answering `leaving`; asking again, also after a restart, answers the state the enterprise record shows and changes nothing, because the link keeps no lifecycle state of its own; a publication that did not commit sends no leave; an enterprise of one cannot be left.
  Required scenarios: leave-publishes-first, binds-while-leaving, leave-again-unchanged, leave-again-after-restart, no-leave-without-publication, of-one-cannot-leave, leave-timeout-reads-the-state, leave-committed-then-timed-out-answers-leaving, leave-records-who-asked, leave-unsettled-is-not-reported-done
- **ENTORG-020** [model]: The authority finishes an organization's leave once, and only when no view that shows the organization Joined can still be fresh: only strictly after the due time stamped at the Leave or RemoveOrg commit (that commit's time read by the store under its write row, which every view read also takes, plus the maximum age then in force, plus twice the clock skew). A replica that lost the lease finishes nothing, and the due time survives a restart, a change of leader and a change of the maximum age because the record holds it. A second Leave or RemoveOrg while Leaving answers `Unchanged` and writes nothing.
  Model rules: enterprise-authority-leave-finish#NoFreshJoinedAtFinish, enterprise-authority-leave-finish#FinishedOnce, enterprise-authority-leave-finish#DeposedNeverFinishes, enterprise-authority-leave-finish#RepeatLeaveChangesNothing
  Required scenarios: repeat-leave-unchanged-memory, repeat-leave-unchanged-sqlite, repeat-leave-unchanged-postgres, remove-while-leaving-unchanged-memory, remove-while-leaving-unchanged-sqlite, remove-while-leaving-unchanged-postgres, finish-before-due-refused-memory, finish-before-due-refused-sqlite, finish-before-due-refused-postgres, finish-past-due-commits-memory, finish-past-due-commits-sqlite, finish-past-due-commits-postgres, due-kept-when-max-age-changes-sqlite, due-kept-when-max-age-changes-postgres, due-counts-from-the-commit-memory, due-counts-from-the-commit-sqlite, due-counts-from-the-commit-postgres, view-waits-for-the-write-row-sqlite, view-waits-for-the-write-row-postgres, due-read-once-the-row-is-held-sqlite, due-read-once-the-row-is-held-postgres, leave-waits-for-a-view-holding-the-row-sqlite, leave-waits-for-a-view-holding-the-row-postgres, leave-at-the-last-instant-memory, finisher-finishes-at-due, finisher-survives-restart, finisher-after-leader-change, deposed-finisher-commits-nothing, finished-elsewhere-dropped, finisher-never-audits-not-due
- **ENTORG-021** [property]: Every wire call answers as the authority call it stands for. A call acting for an organization goes to the enterprise that holds the caller, whatever organization the call names; `unknown_enterprise` means nothing holds the caller, and a holder that disappears before the change commits answers `unavailable`. A join goes to the enterprise its acceptance names and an admin change to the enterprise the admin acts on; there `unknown_enterprise` means that enterprise does not exist. An admin call from an organization caller, or another call from an admin caller, is `malformed`. A write still conflicting after the retries answers `busy`. An admin change at a stale revision answers `conflict`. A store that cannot be read or written answers `unavailable`. A view of another organization answers `not_allowed`, decided by Cedar (`org.own_link`, action `view`), and a view the authority sends is signed by its key.
  Required scenarios: busy-after-retries-memory, busy-after-retries-sqlite, busy-after-retries-postgres, stale-admin-conflict-memory, stale-admin-conflict-sqlite, stale-admin-conflict-postgres, unread-store-unavailable-memory, unread-store-unavailable-sqlite, unread-store-unavailable-postgres, holder-gone-after-lookup-unavailable-memory, holder-gone-after-lookup-unavailable-sqlite, holder-gone-after-lookup-unavailable-postgres, other-org-view-forbidden-memory, other-org-view-forbidden-sqlite, other-org-view-forbidden-postgres, unread-record-view-unavailable-memory, unread-record-view-unavailable-sqlite, unread-record-view-unavailable-postgres, caller-kind-must-match-the-call-memory, caller-kind-must-match-the-call-sqlite, caller-kind-must-match-the-call-postgres, other-org-leave-forbidden-memory, other-org-leave-forbidden-sqlite, other-org-leave-forbidden-postgres, other-org-join-forbidden-memory, other-org-join-forbidden-sqlite, other-org-join-forbidden-postgres, missing-enterprise-unknown-memory, missing-enterprise-unknown-sqlite, missing-enterprise-unknown-postgres
- **ENTORG-032** [property]: Settings › Enterprise runs one admin change at a time across the whole page. An answer or failure for any call but the one in flight changes nothing; a refusal is said where the change was asked, and a gateway that answers `method_not_found` for a screen's method hides that screen without an error. A change refused because the enterprise moved since the page was read reads the page again.
  Required scenarios: one-call-at-a-time, sections-hidden-until-backend, refusal-shown, moved-rereads, one-change-across-the-page
- **ENTORG-029** [property]: Joining an enterprise from the window asks `enterprise.getInvite` for the pasted token, shows the enterprise, the organization and the fingerprint the gateway computed, and calls `enterprise.join` only after that review, for the token that was reviewed. It starts from the Organization page's header, offered only to an admin of an organization that is alone in its enterprise. A refusal is said on the step that asked, and an answer to a step the person left moves nothing.
  Required scenarios: join-review-before-join, join-review-then-join, join-refusal-on-token-step, join-from-the-organization-page, join-is-for-admins
- **ENTORG-030**: An enterprise admin sees the organization invites (withdrawing one asks the gateway and rereads), the enterprise's people with search and Show more, and can invite an organization: the gateway's token and fingerprint are shown once with Copy. Nothing derives a fingerprint or reads the token.
  Required scenarios: sections-shown, withdraw-invite, sections-hidden-until-backend, refusal-shown
- **ENTORG-031**: Every member sees the enterprise admins; an enterprise admin adds one by search (offered only after the admins were read) or removes one. The window never decides whether the last admin may go: it asks and says the gateway's `enterprise_last_admin`. An admin the held view does not name (their organization is hidden) is listed as an admin in another organization, never by id. A list the gateway had to cut is not shown for editing, because a change sends the whole list back.
  Required scenarios: last-admin-refusal-from-gateway, add-needs-admins-read, add-picker-follows-pages, search-clears-pick, picker-read-failure, members-see-admins-only, hidden-admin-has-no-id, cut-admins-are-not-edited
- **ENTORG-033** [property]: An enterprise admin's change in a served enterprise carries a sign-in made for that change alone. The window asks `enterprise.prepareChange` with exactly the change it will send, and stops before any sign-in when the enterprise moved past the revision shown or names a sign-in source the gateway does not use. It then signs the person in at that source in their browser with the nonce the gateway gave, and sends the change once with the ID token, which it keeps nowhere. No nonce (an enterprise of one) means no sign-in. Cancelling, or leaving the screen, ends the sign-in, sends nothing and is not shown as a refusal. The authority refuses a sign-in by anyone else (ENTORG-022).
  Required scenarios: proof-carries-the-nonce, cancelled-sign-in-is-not-a-refusal, served-change-carries-proof, no-proof-without-a-nonce, moved-before-sign-in, sign-in-names-the-change, sign-in-cancelled, other-provider-refused, sign-in-waits-and-cancels, leaving-cancels-the-sign-in, admin-signs-in-from-the-window

- **ENTORG-022**: The served authority acts for an organization only on a caller proof that passes ENTORG-027's check, and on an enterprise admin's change only with an ID token from the enterprise's sign-in source whose nonce is that change's intent and whose person is an Active member of the relaying organization. A missing, bad, expired, replayed or mismatched proof is refused `unauthenticated`, an invalid admin session is refused `session_invalid`, and neither changes anything.
  Required scenarios: no-proof-refused, proof-for-another-request-refused, proof-on-another-channel-refused, proof-for-another-authority-refused, proof-expired-refused, proof-unknown-key-refused, statement-for-another-org-refused, nonce-replayed-refused, join-signed-by-held-of-one-key, join-signed-by-acceptance-key-refused, admin-token-for-other-change-refused, admin-session-other-issuer-refused, admin-not-member-of-via-refused, replayed-write-after-new-term-unchanged

- **ENTORG-023**: An invite token names its enterprise, invite, organization name, expiry, the authority's address with the hash of its TLS root, and the view key current when it was made. It is not signed: its integrity comes from the channel the admins hand it over, checked by a fingerprint of its enterprise, view key and TLS root that both admins' screens show. An organization that reads it pins exactly that key, root and enterprise, so a first view under another key is dropped (`UnknownKey`), a server under another root fails TLS, and a view signed after later rotations is followed (`receive`). The organization then follows the TLS roots the latest verified view names (`authorityTlsRoots`), and views name open invites only by `InviteRef`, never the raw invite id. A token past its bounds is refused.
  Required scenarios: token-round-trip, token-pins-its-key, first-view-other-key-dropped, token-after-rotation-followed, invite-answer-carries-token, fingerprint-changes-with-key-or-root, tls-root-followed-from-view, out-of-bounds-token-refused

- **ENTORG-034** [property]: An invite is enough to join: nobody registers the organization first. A new served enterprise names no admin; the first join makes the person who accepted it the only one, and is refused `acceptance_stale` when that person is not among the people it lists or is not Active. That first admin counts as listed until the enterprise's directory says otherwise, so an enterprise that follows a directory has an admin before it has read one. Later joins name no admin. A person keeps the standing their organization had for them: one it suspended, or its directory no longer lists, joins suspended, and so does one it removed, since removal from one organization is not removal from the enterprise; an enterprise admin can restore them. A join that lists someone as less than Active whom the enterprise holds as Active is refused `standing_relaxed`. A spent invite is refused before anything is written.
  Required scenarios: first-join-names-the-admin, first-join-needs-a-listed-active-person, later-join-names-no-admin, unknown-organization-joins-with-an-invite, unknown-organization-keeps-the-standings-it-brings, removed-by-the-organization-joins-suspended, spent-invite-leaves-no-audit

- **ENTORG-035**: A gateway may be told where the first invite of an enterprise that was set up beside it is kept. An organization admin is then offered to start that enterprise, and sees its name and fingerprint before they do, without typing the invite. They can still join another enterprise instead. The invite is offered only while it can still be used: the organization is alone in its enterprise, and the invite decodes and has not expired. A member is refused, and a gateway that was told of none, or whose file is gone or unreadable, offers nothing and says no more. Starting is the same join as with a typed invite (ENTORG-034). Once the authority says the invite was used, the gateway puts it away, so an organization that leaves later is not offered a spent one.
  Required scenarios: start-what-waits, used-invite-is-put-away, waiting-only-for-an-admin, nothing-waits-once-joined, expired-or-unreadable-offers-nothing, a-waiting-invite-is-read-whole

- **ENTORG-024**: The organization's link reaches a served authority only through one client, which answers as the in-process adapters do for the same authority answer: retries outlasted by contention are `Busy`, an unavailable store, a holder lost after lookup and any broken transport are `Unreachable`, a missing holder is `NotJoined` or `NotHeld`, and every refusal is `Refused` with its code. The link's own rules hold over it unchanged.
  Required scenarios: same-answers-as-in-process, transport-down-unreachable, busy-after-retries, holder-gone-after-lookup-unreachable, malformed-answer-unreachable, unauthenticated-refused, pinned-from-invite, wrong-tls-root-unreachable, join-port-mapping

- **ENTORG-025**: `nessa enterprise serve` keeps every record, audit entry and key across a restart. Only the replica that holds the deployment lease answers writes or signs views; a replica that lost it answers `unavailable` and writes nothing. A frame it cannot decode gets no frame back; a caller it cannot prove is `unauthenticated`; a proven caller Cedar refuses is `not_allowed`. `nessa enterprise found` founds an enterprise once, with its first invite and no admin (ENTORG-034), and refuses an id already used. A client certificate names nobody: any is accepted, and none fails the handshake. Since anyone may then connect, serve bounds how many connections it holds, how long each lasts, and how many bytes of request bodies it keeps at once.
  Required scenarios: restart-keeps-records, deposed-replica-writes-nothing, standby-takes-over, found-once, stalled-stranger-is-dropped, bodies-at-once-are-bounded, views-signed-by-the-keyring, http-answers-per-case

- **ENTORG-026** [model]: The authority's audit records every rotation of its view key with who asked for it. A rotate-key run appends RotationAsked naming its operator and the key it read before it rotates, and KeyRotated naming that ask after; a rotation a crashed run left is settled at the next run's start against the newest open ask from the same key, keeping that ask's operator, or recorded as found with no operator, and every ask still open is settled as deposed. The store gives each entry its number and time, appends only under its fence (SQLite and Postgres answer `Deposed` to a writer whose epoch was raised past; the in-memory store has no fence), and refuses an entry that would make an impossible history: a settlement naming a missing or settled ask, another operator or another starting key, an ask with no operator, a found rotation with an operator but no ask, a second rotation from a key already audited, or a KeyRotated whose keyring revision does not move forward. A batch of entries, such as a reconcile plan, is written whole or not at all. This holds assuming every run reconciles before it rotates, so a rotation leaves the keyring's kept chain only after it is audited.
  Model rules: enterprise-authority-rotation-audit#EveryRotationAudited, enterprise-authority-rotation-audit#InitiatorNeverInvented, enterprise-authority-rotation-audit#EveryRotationAttributed, enterprise-authority-rotation-audit#AuditNamesOnlyMade, enterprise-authority-rotation-audit#DeposedNeverAudits, enterprise-authority-rotation-audit#SettledOnce
  Required scenarios: ask-then-rotated-memory, ask-then-rotated-sqlite, ask-then-rotated-postgres, impossible-refused-memory, impossible-refused-sqlite, impossible-refused-postgres, kept-after-reopen-sqlite, kept-after-reopen-postgres, deposed-appends-nothing-sqlite, deposed-appends-nothing-postgres, reconcile-settles-a-crashed-run-memory, reconcile-settles-a-crashed-run-sqlite, reconcile-settles-a-crashed-run-postgres, codec-round-trip, rotation-recorded-with-initiator, no-login-refused, replica-running-refused, audit-down-rotates-nothing, moved-keyring-recorded-not-made, deposed-after-ask-appends-nothing, crash-after-rotate-reconciled, restored-history-checked
- **ENTORG-027** [model]: The served authority acts only on a caller proof signed by a key the store holds for the acting organization or, for an organization it does not hold, by a key the join itself brings, over this connection's client certificate, this authority's origin, this exact request, a fresh nonce and, for an enterprise admin, this exact change at this revision in this enterprise at this authority, relayed by an organization the admin is a member of. When the store holds the joining organization's enterprise of one, a join is signed by a key held there, never by one the acceptance brings. An organization the store does not hold may only join, with an invite of the enterprise it names,. The claim's canonical bytes and the admin intent are the same in Rust and Node, each field changed alone changes them, and every admin change encodes as it decodes.
  Model rules: enterprise-caller-proof#ChannelBound, enterprise-caller-proof#OrganizationBound, enterprise-caller-proof#AdminIntentBound, enterprise-caller-proof#AdminRelayedByOwnOrg, enterprise-caller-proof#NewcomerInvited, enterprise-caller-proof#NewcomerKeysProven, enterprise-caller-proof#OnceWithinTerm
  Required scenarios: claim-bytes-match-the-shared-vectors, each-field-changed-alone-changes-the-claim, admin-intent-matches-the-shared-vectors, every-admin-change-encodes-as-it-decodes

- **ENTORG-028**: An organization gateway inspects an invite token offline (returning its fingerprint without touching the network), joins a served enterprise through `JoinTarget` and repins its `ViewCache` on commit (until the new enterprise's first view lands, a running gateway keeps each person at the standing the last view gave them, so the join itself signs nobody out). A join that was cut off after the enterprise recorded it is finished by trying again: whatever the enterprise answers then, a gateway still alone in its own enterprise reads the new one's signed view and, when that lists the organization as joined, takes the link over. It also repins an existing enterprise after a missed TLS root rotation without changing membership, lists open invites from its held view by `InviteRef`, prepares admin changes with the expected revision and OIDC `admin_intent` nonce (or null in an enterprise of one), relays admin changes through the contracts section 5 mapping table, and refuses `NESSA_IDENTITY_*` settings that name another sign-in than the served enterprise it is linked to. A gateway that joined but never saved a first view starts and reads it, since it cannot know the sign-in before; a view that arrives only later is compared at the next start.
  Required scenarios: inspect-invite-decodes-without-network, join-accepts-repins-and-refreshes, repin-updates-pins-for-same-enterprise, prepare-admin-nonce-for-served-and-null-for-of-one, admin-relay-mapping-matches-contract, served-authority-relays-admin-over-mtls, served-enterprise-refuses-identity-env

## Plan

- [x] `model` EnterpriseOrgSet and EnterpriseView with negative controls (E0a).
- [x] `contracts` domain types, `decide`, `view_for`, `apply_view`, wire schema and vectors, in-memory authority with Cedar (E0b).
- [x] `model` AuthorityStoreWrite with negative controls: one write row, fence and audit inside the transaction, retired ids kept (E1a).
- [x] `authority` SQL stores on SQLite and Postgres with the shared store suite (E1a).
- [x] `model` OrgLeaveCarry and JoinStanding with negative controls (E2, the two handoff rules).
- [x] `handoff` a finished leave carries exactly the carried set; a join keeps standings (E2, PR ENT-2a).
- [x] `model` OrgLinkLeave with negative controls: publish before leave, the registry held still, binds while Leaving, late and lost answers (ENT-2c).
- [x] `handoff-link` the organization's link publishes before it asks to leave (model rules enterprise-leave-carry#OwnLeaveKeepsMembers and enterprise-org-link-leave#*, ENT-2c).
- [x] `model` AuthorityKeyRotation with negative controls: the keyring written by compare-and-set under the fence, an unbroken kept chain, falling behind reported (E1b).
- [x] `authority` view signer on the `nessa-secrets` rotating signer (DSEC-008) and key rotation, verified with `receive` on the organization side (E1b).
- [x] `model` AuthorityRotationAudit with negative controls, and the authority audit (`AuthorityAuditEntry`, `AuthorityHistory`, reconcile) on every store (ENT-1c-viii-a, ENTORG-026).
- [x] `authority` `nessa enterprise rotate-key` records each rotation (from, to, keyring revisions, initiator) in the authority's audit (ENT-1c-viii-b).
- [x] `model` AuthorityLeaveFinish with negative controls: the due time stamped in the record at the leave, finish only past it, views stamped before their read (E1c, PR ENT-1c-i).
- [x] `authority` the leave due time and repeat leave `Unchanged` on every store (E1c, PR ENT-1c-i).
- [x] `authority` `nessa enterprise serve` and `nessa enterprise found` (ENT-1c-vi, ENTORG-025); the embedded enterprise of one on the gateway's SQL store is E3's first pull request (contracts section 2).
- [x] `authority` serve finishes leaves when they are due, under the lease (ENT-1c-vii, ENTORG-020's scenarios).
- [x] `stress` the eval world runs serve and the stand-in is deleted (ENT-1c-ix).
- [x] `contracts` the contracts every remaining E1 piece builds against: caller proof, invite token and fingerprint, the organization ports' move and their one answer mapping, the `nessa enterprise` commands, the rotation audit entry, serve's eval surface, and the product methods for invite, join, admins, people and the directory (contracts sections 2, 5, 6, 7 and 10, PR ENT-1c-c).
- [x] `authority` caller proof: domain, vectors and model `CallerProof` (ENT-1c-ii-b, ENTORG-027).
- [x] `authority` the caller proof on the wire, checked by `CallerCheck` (ENT-1c-iii, ENTORG-022).
- [x] `authority` invite token, its fingerprint, `InviteRef` and the view's TLS roots (ENT-1c-iv, ENTORG-023).
- [x] `org-link` the organization ports move into `nessa-enterprise` with one answer mapping, the join port and the served client (ENT-1c-v, ENTORG-024).
- [ ] `org-link` the organization's journal records each authority key rotation its view cache follows (from, to); until then the gateway logs it (ENT-2d).
- [x] `org-link-cache` the view cache, the maximum-age gate, `SiblingTrust.vouches`, the link's refresh and `enterprise.get` from the gateway's embedded enterprise of one (E2, PR ENT-2b). A gateway without native enrollment has no organization key yet, so it answers `not_supported`; scenario fresh-local-gateway stays open until the gateway key is restored outside native enrollment.
- [x] `org-link` publication, `organization.*` and `enterprise.leave` from the organization side over the in-process authority (ENT-2c).
- [ ] `org-link` a team newly asked for by an offer reaches the enterprise only at the next registry write, because the publication revision is the registry revision; no gateway sends team offers yet, so fix it with the first that does (ENT-5).
- [ ] `org-link` after a finished leave the link follows its organization into the new enterprise of one (pins it, publishes there); until then the held view stays at Leaving. Only a served enterprise can be left, so this lands with ENT-2d's join, which pins a new enterprise the same way.
- [x] `org-link` join, repin, invite inspection, open invites, and admin relay over `ServedAuthority` and `InProcessAdmin` (ENT-2d, ENTORG-028).
- [x] `org-link` `enterprise.get` reads the caller's role from the held view's enterprise admins, and `enterprise.listAdmins` lists them (ENT-6c); an enterprise of one's role stays the organization role.
- [x] `desktop` Settings › Enterprise reads `enterprise.get` and your organization's page changes its rule and leaves (E6b, ENTORG-015); the other changes come with the methods of ENT-2d, ENT-3, ENT-4 and ENT-5.
- [x] `desktop` join, invite, invited, people and admins screens against contracts section 7 (ENT-6b, ENTORG-029..032), behind the `EnterpriseAdmin` port.
- [x] `desktop` the adapter that connects the join, invite, people and admins screens to the active gateway, with the admin sign-in that fetches the ID token for `enterprise.prepareChange` (ENT-6c, ENTORG-033).
- [ ] `stress` eval stories `enterprise-of-one`, `enterprise-join`, `authority-down` in `verification/eval/enterprise/stories/` (placeholders from E0b; filled by E1 and E2).

## Adversarial review

See `docs/design/enterprise-layer/contracts.md` section "Review". Model
findings folded in before review: an acceptance carried over to a later join
(now void once refused, expired, withdrawn or used); a Left organization had
no enterprise (now an enterprise of one in the same step); a quiet enterprise
aged out (now re-signed at the same revision); live visitor sessions on an
old view (now ended).

## Verification

Models: `docs/state/services/enterprise/org-set.md` and `view.md`, controls in
`scripts/state-docs/probes/org-set.mjs` and `view.mjs`.

- ENTORG-003: `prop_entorg_003` in `crates/nessa-enterprise/tests/decide.rs`
  walks every record reachable within five changes (enterprises of one
  included), compares each answer of `decide` with an oracle written from the
  stated order, and checks each commit's writes against section 3.
- ENTORG-006: `prop_entorg_006` in `crates/nessa-enterprise/tests/view.rs`
  checks every field of `view_for` (people, rows, teams, team members, offers,
  entries, recovery) against the filter written from section 3, over every
  combination of the small domain.
- ENTORG-007: `spec_entorg_007_contract_{memory,sqlite,postgres}` (each store
  answers as `decide`) and `spec_entorg_007_racing_changes_{memory,sqlite,postgres}`
  (four changes on one revision from four threads: one commits, the rest
  conflict) in `crates/nessa-enterprise/tests/authority.rs`, where every other
  authority test also runs on all three stores (`memory::`, `sqlite::`,
  `postgres::`). `prop_entorg_007_sql_answers_as_memory_{sqlite,postgres}`
  runs 24 seeded programs of 60 changes each against the memory store and a
  SQL store and requires the same answers, records, versions, audit logs,
  holders and views, and that the programs commit joins, leaves, finished
  leaves, binds, publications and offers. SQL only: a deposed replica commits
  nothing, a failed audit insert rolls the whole change back, everything
  survives a restart, and a bind racing a join loses nobody. A stored audit body that no transition makes (a founding that commits, a denied request that changes something, a commit that is not the next revision of the enterprise asked, a retirement or split naming another source) is refused on read by `AuditEntry::restored`, the one constructor the codec uses (`a_stored_audit_entry_that_no_transition_makes_is_refused`). A request can hold only values the audit reads back: revisions, times, a publication's revision and the people joining are domain types with the codec's ranges (`a_request_value_the_audit_could_not_read_back_cannot_be_built`), and the store writes no audit entry that does not read back as written, answering unavailable instead (`an_audit_entry_that_would_not_read_back_is_never_written`). Model:
  `docs/state/services/enterprise/authority-store-write.md`, controls in
  `scripts/state-docs/probes/authority-store-write.mjs`. The whole crate runs in
  the `conversation-checks` job of `local-auth.yml`, against its Postgres service.
- ENTORG-009: `verification/eval/enterprise/stories/enterprise-of-one.ts` (status-of-one, a local gateway with native enrollment, capability `enterprise.get`); `link::tests` in `crates/nessa-enterprise` cover the cache, the maximum age and `status_of`.
- ENTORG-015: `src/desktop/settings/enterprise/model/org-edit.test.ts` (every order of
  saves, leaves and their answers up to five steps), `src/desktop/settings/enterprise/model/enterprise-page.test.ts`
  (every order of asks, answers and failures for two gateways up to six
  steps against an oracle), `src/desktop/settings/enterprise/ui/enterprise-tab.test.tsx`,
  and the eval story `verification/eval/enterprise/stories/enterprise-settings-window.ts`
  (settings-window-of-one: a window alone lists no Enterprise page). The organization page's switches, leave confirmation and focus run in Chromium
  and WebKit in `verification/eval/enterprise/stories/enterprise-org-page-ui.ts`
  (the fixture page, as `teams-preview-ui.ts` does); a window on a served
  enterprise waits for the eval world's served authority (ENT-1c-ix). The gateway side of the rule and the leave
  runs in `enterprise-of-one-rule.ts` and `enterprise-of-one-leave.ts`. Model:
  `docs/state/services/desktop/workspace/enterprise-settings.md`.
- ENTORG-029..032: `src/desktop/settings/enterprise/model/admin-call.test.ts`, `join-flow.test.ts` (every order of events against the charts), `ui/admin-sections.test.tsx`; the join's place in Settings in `src/desktop/settings/ui/settings-workspace-split.test.tsx`. Model: `docs/state/services/desktop/workspace/enterprise-admin-screens.md`.
- ENTORG-033: `adapters/enterprise-admin-gateway.test.ts` and `adapters/admin-sign-in.test.ts` under `src/desktop/settings/enterprise/`, `packages/nessa-client/src/application/hosted-sign-in.test.ts`, `model/admin-call.test.ts` (every order of events), and the eval story `verification/eval/enterprise/stories/enterprise-admin-window.ts`: a window on a running gateway joins the served authority, shows the admins and people, invites an organization and withdraws the invite with a sign-in each, and is refused with another account's sign-in.
- ENTORG-011: `spec_entorg_011_*` in `crates/nessa-enterprise/tests/handoff.rs`
  run each scenario through the in-memory authority; `prop_entorg_003` also
  computes each change's carried set on its own (a bind adds the binder's
  person outside an enterprise of one, a join sets the listed people, a
  leave or removal adds the kept publication's members, a finished leave
  clears it, nothing else changes it) and checks every finished leave holds
  exactly that set. Model: `leave-carry.md`, controls in
  `scripts/state-docs/probes/leave-carry.mjs`.
- ENTORG-012: `spec_entorg_012_*` in `crates/nessa-enterprise/tests/handoff.rs`;
  `prop_entorg_003` compares each join with holders whose standings are Active,
  Suspended and Removed. Model: `join-standing.md`, controls in
  `scripts/state-docs/probes/join-standing.mjs`.
- ENTORG-013: model `docs/state/services/enterprise/authority-key-rotation.md`,
  controls in `scripts/state-docs/probes/authority-key-rotation.mjs`; the
  keyring itself is DSEC-008's contract.
- ENTORG-014: `spec_entorg_014_<scenario>` in
  `crates/nessa-enterprise/tests/signer.rs`, on a real keyring in the memory
  secret store: a view, a rotation or a signature changed by one field or
  byte is dropped, a key a rotation replaced signs neither a view nor a
  rotation that counts, and the race scenario lets a second replica rotate
  between the first one's read and its write, which must then write nothing.
  Each check `receive` makes has an input that fails only that check
  (`behind_rotations_need_every_check`: one rotation's signature flipped, two
  rotations swapped, the view signed by a key that is not the chain's last),
  and `an_organization_is_behind_only_past_a_checked_linked_chain_that_names_no_key_it_knows`
  in `src/domain/view_tests.rs` breaks each condition of `PinnedKeys::behind`
  alone. `a_known_ed25519_signature_over_the_rich_view_checks_and_decodes`
  checks the framing against a signature made by an independent signer from
  a fixed seed, which the Node test makes again.
  `signed_bytes_are_the_canonical_bytes_the_vectors_name` in `tests/wire.rs`
  and `scripts/enterprise-vectors.test.mjs` hold both sides to the `signing`
  vectors.
- ENTORG-016: model `docs/state/services/enterprise/org-link-leave.md`, controls
  in `scripts/state-docs/probes/org-link-leave.mjs` (publishing members
  without binding them, asking to leave without a committed publication, not
  holding the registry, not binding while Leaving, finishing the leave at
  once: each breaks a rule; five witnesses show the late and in-flight cases
  are reached).
- ENTORG-017: `spec_entorg_017_*` in `crates/nessa-enterprise/tests/link/link_tests.rs`,
  a link over the in-process authority on the memory store, joined to a
  served enterprise, recording every call it makes.
- ENTORG-018: `verification/eval/enterprise/stories/enterprise-of-one-rule.ts`
  (rule-set-by-admin); `spec_entorg_018_rule_reaches_the_enterprise_by_publication`
  in `link_tests.rs`; the registry's own checks in
  `crates/nessa-auth-adapters/src/local/registry/org_rules_tests.rs` and the
  Cedar table in `policy_table_tests.rs`.
- ENTORG-020: model `AuthorityLeaveFinish` (probe
  `scripts/state-docs/probes/authority-leave-finish.mjs`: every control breaks
  its rule); `spec_entorg_020_*_{memory,sqlite,postgres}` in
  `crates/nessa-enterprise/tests/authority.rs` (a store that commits later
  than the leave was asked still stamps from the commit; a view read waits
  while a write holds the write row; a leave queued behind a write or a view
  holding the row stamps from a reading taken once the row is free); `prop_entorg_003` checks the
  repeat-leave `Unchanged`, the `leave_not_due` step and that only the leave
  stamps the due time, at instants either side of it and under two maximum
  ages.
- ENTORG-021: `prop_entorg_021_calls_answer_as_the_authority_{memory,sqlite,postgres}`
  in `crates/nessa-enterprise/tests/calls.rs` runs seeded programs of admin
  invites (some at a stale revision), joins, leaves, views (some of another
  organization) and binds through `AuthorityCalls` and through a direct oracle
  over `Authority` on a twin store, and requires the same answers, records and
  audit; `spec_entorg_021_*_{memory,sqlite,postgres}` cover each required
  scenario with a store that always conflicts, cannot be read, or names a
  holder that is gone, and the Cedar `view` rows (the enterprise policies
  have no row table; the `view` rows are asserted in
  `spec_entorg_021_other_org_view_forbidden_*`). Leaves and publications in
  the programs name other organizations too, joins carry acceptances for
  another organization or a missing enterprise, and admin callers sometimes
  act on a missing enterprise, so routing by a named organization or taking
  the actor from anything but the caller fails the property.
- ENTORG-022: `spec_entorg_022_*` in `crates/nessa-enterprise/tests/served.rs`
  run `ServedCallerCheck` over the in-memory authority with real Ed25519
  statement signatures (`NativeIdentity` + `StatementSigner`), distinct channel
  hashes, and a fake `AdminSessions` verifier, covering missing/mismatched
  proofs, wrong channel/authority/key/org, expiry, nonce replay within a term,
  join signed by the held enterprise of one versus acceptance keys, an unknown
  organization with and without an invite,
  admin token intent/issuer/membership checks, and replayed write after a new
  term answering `Unchanged`. `tests/wire.rs` and
  `scripts/enterprise-vectors.test.mjs` hold the request frame and request
  digest vectors on both sides.
- ENTORG-034: `spec_entorg_034_*` in `crates/nessa-enterprise/tests/decide.rs`
  and `tests/served.rs`; `prop_entorg_003` walks every record reachable from an
  enterprise nobody has joined; `verification/eval/enterprise/stories/enterprise-join.ts`
  joins two gateways nobody registered with invites alone and finds the first
  admin running the enterprise, and `enterprise-admin-window.ts` does it in the window.
- ENTORG-035: `spec_entorg_035_*` in `crates/nessa-gateway-people/tests/enterprise.rs`
  and, for the member, `crates/nessa-gateway/tests/product/people.rs`;
  `model/join-flow.test.ts`, `adapters/enterprise-admin-gateway.test.ts` and
  `ui/admin-sections.test.tsx` under `src/desktop/settings/enterprise/`;
  `verification/eval/enterprise/stories/enterprise-start-waiting.ts` starts one
  in the window from the invite a file holds.
- ENTORG-023: `spec_entorg_023_*` in `crates/nessa-enterprise/tests/invite_token.rs`
  cover invite token round-trip, strict decoding (duplicate keys, extra fields,
  wrong version, out-of-bounds), key pinning and rotation following through
  `receive`, `AuthorityCalls` returning `Answer::Invited` and resolving
  `InviteRef` on withdrawal, fingerprint sensitivity to key/root/enterprise,
  and signed views carrying `authorityTlsRoots` and open `invites` by
  `InviteRef`; `tests/wire.rs` and `scripts/enterprise-vectors.test.mjs` verify
  the shared `inviteTokens` vectors in Rust and Node.
- ENTORG-024: `spec_entorg_024_*` in `crates/nessa-enterprise/tests/served.rs`
  run `ServedAuthority` over a loopback mTLS server (using `served::tls` with
  rcgen certificates and `ServedCallerCheck`) and verify identical answer
  mapping to `InProcessApply`/`InProcessFeed` (which share the same mapping
  functions over `AuthorityCalls::answer`), unreachable on transport/TLS/malformed
  faults, busy after retries, holder-gone-after-lookup unreachable, unauthenticated
  refused, invite-token pinning, wrong TLS root rejected, and `JoinTarget` mapping.
- ENTORG-025: `spec_entorg_025_*` in `crates/nessa-enterprise/tests/serve_authority.rs`
  run `serve_on` over fenced `SqlEnterpriseStore` (SQLite) and persistent
  `AuthoritySigner::ensure` keyrings with mTLS client certificates, verifying
  record/audit/key persistence across restart, deposed replica refusal and
  zero writes under both the SQL epoch fence and lease-loss flag, standby
  takeover at a higher epoch, found-once refusal on duplicate enterprise id,
  views signed by the persistent keyring, raw HTTP 400 on undecodable frames,
  HTTP 200 error frames for `unauthenticated`/`not_allowed`/`unavailable`, no
  answer without a client certificate, and `OidcAdminSessions` nonce, `azp`,
  `nbf`, and 10-minute `iat` verification.
- ENTORG-027: model `CallerProof`
  (`docs/state/services/enterprise/caller-proof.md`; probe
  `scripts/state-docs/probes/caller-proof.mjs`: each control breaks only its
  own rule, and every witness is reached);
  `spec_entorg_027_*` in `crates/nessa-enterprise/tests/caller_proof.rs`
  rebuild every claim and admin intent in `protocol/enterprise/vectors.json`
  (`callerProofs`, `adminIntents`) and check that each field changed alone
  changes the claim; `scripts/enterprise-vectors.test.mjs` rebuilds the same
  vectors in Node. The statement that carries the claim is nessa-auth's
  `StatementKind::EnterpriseCall` (at most 60 seconds), checked in
  `adapters/org_statement_tests.rs`. The check itself runs from ENT-1c-iii.
- ENTORG-028: `spec_entorg_028_*` in `crates/nessa-enterprise/tests/served.rs`
  (every row of contracts section 5's admin relay mapping table, plus mTLS
  `ServedAuthority::relay_admin`), `crates/nessa-enterprise/tests/link/link_tests.rs`
  (`inspect_invite` offline decode & fingerprint, `join` accept/repin/refresh,
  `repin` same-enterprise guard, `invites` from held view, `prepare_admin`
  nonce for served vs null for of-one, and `relay_admin`), and
  `crates/nessa-server/src/composition/enterprise_link.rs`
  (a joined gateway starts without its first view, and refuses `NESSA_IDENTITY_*`
  only when they name another sign-in).
- ENTORG-019: `spec_entorg_019_*` in `link_tests.rs` (a fake registry fence
  records that every call of a leave ran while it was held; the finished leave
  is read from the enterprise of one it made);
  `verification/eval/enterprise/stories/enterprise-of-one-leave.ts`
  (of-one-cannot-leave).
- Wire: `crates/nessa-enterprise/tests/wire.rs` and
  `scripts/enterprise-vectors.test.mjs` hold the Rust decoder and the schema
  `protocol/enterprise/v1.json` to the same vectors.
