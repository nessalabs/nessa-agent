---
id: enterprise
title: Enterprises above organizations
kind: service
status: proposed
summary: "An enterprise holds one or more organizations and owns who a person is.
  Each organization keeps its own members' roles, teams, work and rules, and can
  share with its sibling organizations' people and teams."
parent: nessa
sources:
  - docs/design/enterprise-layer/contracts.md
  - design/features/enterprise/enterprise-membership.md
  - design/features/enterprise/enterprise-identity.md
  - design/features/enterprise/enterprise-directory.md
  - design/features/enterprise/visitor-sessions.md
  - design/features/enterprise/cross-org-shares.md
diagramLinks:
  OrgSet: "enterprise-org-set"
  View: "enterprise-view"
  Publication: "enterprise-org-publication"
  Offers: "enterprise-offer-delivery"
  People: "enterprise-person-lifecycle"
  Visitor: "enterprise-visitor-session"
  Connection: "enterprise-visitor-connection"
  Shares: "enterprise-cross-org-share"
  StoreWrite: "enterprise-authority-store-write"
  Carry: "enterprise-leave-carry"
  Standing: "enterprise-join-standing"
  Faults: "enterprise-authority-under-faults"
  KeyRotation: "enterprise-authority-key-rotation"
  LinkLeave: "enterprise-org-link-leave"
  LeaveFinish: "enterprise-authority-leave-finish"
  Directory: "enterprise-directory-paging"
  Renames: "enterprise-directory-renames"
  CallerProof: "enterprise-caller-proof"
  RotationAudit: "enterprise-authority-rotation-audit"
  IdentityLift: "enterprise-identity-lift"
  OfOneRestart: "enterprise-of-one-restart"
  PersonFacts: "enterprise-person-facts"
  SignInCatchUp: "enterprise-sign-in-catch-up"
---

# Enterprises above organizations

An enterprise holds one or more organizations. Every organization is in
exactly one; a solo organization is an enterprise of one. The enterprise owns
who a person is: the id, sign-in bindings, verified email, display name and
standing. Each organization owns what that person may do in it: membership,
role, teams, work, shares, keys, budgets, audit, and its own rule for being
listed and for sharing in and out. This is proposed (nessa-agent#1884); nothing
here is built yet.

An organization's gateway decides from its own signed copy of the enterprise
facts, its view. The enterprise never decides access to an organization's
work.

## Owner map

These boxes open related pages. They are parts of the system, rather than mutually exclusive runtime states.

```mermaid
flowchart TB
    OrgSet["Say which organizations an enterprise holds"]
    View["Keep an organization's copy of enterprise facts current"]
    Publication["Publish an organization's people and rule to the enterprise"]
    Offers["Carry an organization's offers to the enterprise in any order"]
    People["Own who a person is across the enterprise"]
    Visitor["Admit a sibling organization's person as a visitor"]
    Connection["Connect a visitor's window to a sibling organization"]
    Shares["Share work with a sibling organization's people and teams"]
    StoreWrite["Write an enterprise change to the authority's SQL store"]
    KeyRotation["Rotate the key the enterprise authority signs views with"]
    RotationAudit["Record every rotation of the authority's key, with who asked"]
    RotationAudit --> KeyRotation
    StoreWrite --> OrgSet
    StoreWrite --> People
    Carry["Keep everyone an organization bound when it leaves"]
    Standing["Keep standing decisions when an organization joins"]
    Faults["Judge an authority's answers while it is paused, refusing writes or raced"]
    LinkLeave["Publish an organization's members and leave without losing anyone"]
    LeaveFinish["Finish an organization's leave once no view still says it is joined"]
    Directory["Search the enterprise directory a page at a time while views change"]
    Renames["Search the enterprise directory while people are renamed"]
    CallerProof["Accept a call to the served authority only from who it proves to be"]
    IdentityLift["Sign a person in to an organization once the enterprise owns people"]
    OfOneRestart["Keep an enterprise of one's people across gateway restarts"]
    PersonFacts["Keep what the provider says apart from what admins decide"]
    SignInCatchUp["Sign in while the enterprise's directory follower catches up"]
    KeyRotation --> View
    OrgSet --> View
    Publication --> View
    Offers --> Publication
    People --> View
    View --> Visitor
    Connection --> Visitor
    Visitor --> Shares
    OrgSet --> Carry
    OrgSet --> Standing
    People --> Standing
    Faults --> OrgSet
    LinkLeave --> Publication
    LinkLeave --> Carry
    LinkLeave --> LeaveFinish
    LeaveFinish --> OrgSet
    View --> Directory
    Directory --> Renames
    CallerProof --> OrgSet
    People --> IdentityLift
    View --> IdentityLift
    OfOneRestart --> IdentityLift
    PersonFacts --> IdentityLift
    People --> PersonFacts
    IdentityLift --> SignInCatchUp
```

## Browse this area

- [Say which organizations an enterprise holds](org-set.md) (proposed)
- [Keep an organization's copy of enterprise facts current](view.md) (proposed)
- [Publish an organization's people and rule to the enterprise](org-publication.md) (proposed)
- [Carry an organization's offers to the enterprise in any order](offer-delivery.md) (proposed)
- [Own who a person is across the enterprise](person-lifecycle.md) (proposed)
- [Admit a sibling organization's person as a visitor](visitor-session.md) (proposed)
- [Connect a visitor's window to a sibling organization](visitor-connection.md) (proposed)
- [Share work with a sibling organization's people and teams](cross-org-share.md) (proposed)
- [Write an enterprise change to the authority's SQL store](authority-store-write.md) (proposed)
- [Keep everyone an organization bound when it leaves](leave-carry.md) (proposed)
- [Keep standing decisions when an organization joins](join-standing.md) (proposed)
- [Judge an authority's answers while it is paused, refusing writes or raced](authority-under-faults.md) (proposed)
- [Rotate the key the enterprise authority signs views with](authority-key-rotation.md) (proposed)
- [Publish an organization's members and leave without losing anyone](org-link-leave.md) (proposed)
- [Finish an organization's leave once no view still says it is joined](authority-leave-finish.md) (proposed)
- [Search the enterprise directory a page at a time while views change](directory-paging.md) (proposed)
- [Search the enterprise directory while people are renamed](directory-renames.md) (proposed)
- [Accept a call to the served authority only from who it proves to be](caller-proof.md) (proposed)
- [Record every rotation of the authority's key, with who asked](authority-rotation-audit.md) (proposed)
- [Sign a person in to an organization once the enterprise owns people](identity-lift.md) (proposed)
- [Keep an enterprise of one's people across gateway restarts](of-one-restart.md) (proposed)
- [Keep what the provider says apart from what admins decide](person-facts.md) (proposed)
- [Sign in while the enterprise's directory follower catches up](sign-in-catch-up.md) (proposed)

## Model coverage

Component index. This page groups independent owners; its component arrows are not a lifecycle or a model proof. Open the feature pages for exact checked scope and exclusions.
