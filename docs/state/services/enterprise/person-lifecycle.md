---
id: enterprise-person-lifecycle
title: "Own who a person is across the enterprise"
kind: statechart
status: proposed
parent: enterprise
summary: "The enterprise mints person ids, binds each (issuer, subject) pair to
  one person, and owns each person's standing. A suspension or removal commits
  at once, re-checking that an enterprise admin remains. If that leaves an org
  with no Active admin, an enterprise admin can appoint one of its Active
  members. Orgs apply revisions at their own pace, keep only a newer one, and
  stop serving a person as soon as they apply the revision that took that person
  out."
sources:
  - docs/state/tla/services/enterprise/PersonLifecycle.tla
  - docs/design/enterprise-layer/contracts.md
  - design/features/enterprise/enterprise-identity.md
diagramLinks: {}
model:
  spec: tla/services/enterprise/PersonLifecycle.tla
  config: tla/services/enterprise/PersonLifecycle.cfg
  steps:
    Init: "Two Joined orgs. o1 has admins pa and pb; o2 has admin pb. pa and pb are
      members of both orgs and are the enterprise admins. Everyone is Active.
      Pair k is not bound."
    Ask: "An enterprise admin asks to suspend or remove pa, if another Active
      enterprise admin remains. No org is asked."
    Commit: "The enterprise checks again that another Active enterprise admin
      remains. If so, the change commits as the next revision; if not, it is
      refused."
    Reinstate: "An enterprise admin puts a Suspended pa back to Active."
    EDemote: "pb stops being an enterprise admin, if another Active one remains."
    SignIn: "Pair k signs in at an org for the first time. The org asks the
      enterprise, which returns the person already bound or mints and binds
      one."
    Recover: "An Active enterprise admin appoints an Active member of o1 as its
      admin, when o1 has no Active admin at the current revision. The enterprise
      audits it."
    Apply: "o1 applies a signed view: the current one, or an old one again. It keeps
      only a newer one, and ends pa's sessions and vouching if pa is out."
    Demote: "o1 demotes pb as admin, if its view shows another admin Active."
    Admit: "o1 admits a session for pa, or signs a visitor statement for pa, if its
      view shows pa Active."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-07T01:43:12.898Z
  config: tla/services/enterprise/PersonLifecycle.cfg
  modelDigest: 88fa69efd2d757699be6d2676a98a1a219c72dc4124516d433869b4867af5307
  states: 1264
  held:
    - TypeOK
    - OneBindingOnePerson
    - RemovedIsTerminal
    - RemovedNotAdmitted
    - OrgAdminRecoverable
    - EnterpriseKeepsAnAdmin
    - StandingNeverGoesBack
    - Witness
  broke: []
  unchecked: []
---
# Own who a person is across the enterprise

A person is one record in the enterprise, whichever org they sign in
through. The enterprise:

- mints the person id,
- binds each (issuer, subject) sign-in pair to one person,
- owns the person's standing: Active, Suspended or Removed,
- owns who the enterprise admins are. Enterprise admins are people too.

Each org owns who is a member of it and with what role, admin or member.
Every enterprise change commits as the next enterprise revision. Each org
holds a signed view at some revision and applies a newer one at its own
pace. A view older than the one held is dropped.

## Who owns what

- **The enterprise**: person ids, bindings, standing, enterprise admins, and
  the audit of every recover-admin action.
- **Each org**: its memberships and roles, the view it holds, the sessions
  it admits and the visitor statements it signs.

## Standing

```mermaid
stateDiagram-v2
    [*] --> Active: first bind mints the person
    Active --> Suspended: suspend commits
    Suspended --> Active: reinstate
    Active --> Removed: remove commits
    Suspended --> Removed: remove commits
    Removed --> [*]
```

Offboarding is immediate. An enterprise admin asks to suspend or remove a
person, and the change commits at once at the enterprise. No org is asked
first. At commit the enterprise checks again that another Active enterprise
admin remains. If not, the change is refused.

## When an org loses its last admin

A suspension or removal can leave an org with no Active admin. Then any
Active enterprise admin can **recover** the org: appoint an Active member of
that org as its admin. The enterprise audits each recovery.

The org checks "I have no Active admin" against the revision the enterprise
admin names, not against its own held view. A lagging view may still show
the old admin as Active, and would refuse the recovery.

## How long a lagging org serves a removed person

An org stops serving a person as soon as it applies the revision that took
them out. Until then it keeps serving them. Cross-org work is bounded by the
view's maximum age: past it, the org refuses all cross-org work. The
[view](view.md) owns that rule. Its own members are not bounded by age: an
org that cannot reach the enterprise keeps serving them until it applies a
newer view or its admin ends the membership locally. Contracts rule 6 owns
these bounds.

## First sign-in

A first sign-in of a pair at an org asks the enterprise to bind it. The
enterprise decides in one write: if the pair is bound, it returns that
person; otherwise it mints a person and binds the pair. Two orgs can ask at
once. They get the same person, because only the enterprise decides.

## Rules

- `OneBindingOnePerson`: a pair resolves to at most one person, and every
  org that resolved it has that person.
- `RemovedIsTerminal`: once Removed, a person stays Removed. Coming back
  means a new person.
- `RemovedNotAdmitted`: an org that has applied the revision that took a
  person out admits no session for them and signs no statement for them.
  The model checks this for Suspended too.
- `OrgAdminRecoverable`: whenever a Joined org has an Active member but no
  Active admin, some enterprise admin can recover it.
- `EnterpriseKeepsAnAdmin`: the enterprise always has an Active enterprise
  admin.
- `StandingNeverGoesBack`: an org never applies an older revision over a
  newer one.

## What the model shows

- **The last-enterprise-admin check must run again at commit.** pa's
  suspension is asked while pb is an enterprise admin. pb is then demoted,
  which is allowed because pa is still Active. If the commit does not check
  again, no Active enterprise admin is left, and no org can be recovered.
- **Recovery must use the named revision.** o1 demotes pb while its view
  shows pa Active. pa is then suspended. Until o1 applies that revision, a
  check against o1's view says pa is still an Active admin and refuses the
  recovery.

## Bounded rule model

Two Joined orgs and two people. pa can be suspended, put back, or removed;
pb's standing never changes. o1 is the org that lags: its view is a
variable. Only o1's roles change: it can demote pb, and recovery can make pb
its admin again. o1's sessions for pa and the statements it signs for pa
take the same check, so they are one flag. One sign-in pair; the bind is a
separate enterprise write that the model does not count in the revision,
since no view in the model carries bindings. At most three revisions.

The model does not cover an org leaving, an org promoting someone on its
own, the view's maximum age, visitor admission at the other org
([the visitor session](visitor-session.md)), or how a binding reaches an
org's view.

## Negative controls and witnesses

`scripts/state-docs/probes/person-lifecycle.mjs` turns off one guard at a
time.

| Probe | Expected to break |
| --- | --- |
| Mint a second person for a pair that two orgs bind at once | `OneBindingOnePerson` |
| Put a removed person back to Active | `RemovedIsTerminal` |
| Apply an older view over a newer one | `StandingNeverGoesBack` |
| Keep sessions and vouching when a view takes the person out | `RemovedNotAdmitted` |
| Admit or vouch without checking standing in the view | `RemovedNotAdmitted` |
| Check the last enterprise admin only when the removal is asked | `EnterpriseKeepsAnAdmin`, `OrgAdminRecoverable` |
| Offer no way to appoint an admin for an org that has none | `OrgAdminRecoverable` |
| Allow recovery only while the org still has an admin | `OrgAdminRecoverable` |
| Check recovery against the org's held view, not the named revision | `OrgAdminRecoverable` |
| Witness: a person is removed | `Witness` |
| Witness: a suspended person is put back while an org still holds the suspension | `Witness` |
| Witness: both orgs resolve the same pair | `Witness` |
| Witness: a lagging org still serves a person the enterprise took out | `Witness` |
| Witness: the org's last admin is removed | `Witness` |
| Witness: an enterprise admin is demoted | `Witness` |
| Witness: an org is left with no Active admin | `Witness` |
| Witness: an enterprise admin recovers an org's admin | `Witness` |
| Witness: a request is refused at commit because it would leave no enterprise admin | `Witness` |
