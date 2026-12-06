---
id: auth
title: Identity and access
kind: service
status: implemented
summary: "Nessa checks who can access a gateway and its conversations."
parent: nessa
sources:
  - crates/nessa-auth/README.md
diagramLinks:
  Owner0: "auth-admission"
  Owner1: "auth-credential"
  Owner2: "auth-registry-refusal"
  Owner3: "auth-group-registry"
  Owner4: "auth-group-access"
  Owner5: "auth-resource-shares"
  Owner6: "auth-shared-use-credential"
  Owner7: "auth-hosted-sign-in"
  Owner8: "auth-directory-feed"
  Owner9: "auth-guest-session"
  Owner10: "auth-guest-settle"
  Owner11: "auth-org-attest"
  Owner12: "auth-guest-bridge"
  Owner13: "auth-membership-sources"
---

# Identity and access

Nessa checks who can access a gateway and its conversations. Credentials, current membership and permissions determine whether an action is allowed.

These pages explain credential lifetime, sign-in checks and safe refusal of damaged credential storage.

## Owner map

These boxes open related pages. They are parts of the system, rather than mutually exclusive runtime states.

```mermaid
flowchart TB
    Owner0["Authentication admission and credential receipts"]
    Owner1["Credential lifecycle and access"]
    Owner2["Registry refusal evidence"]
    Owner3["Change an organization's groups"]
    Owner4["Reach work owned by a group"]
    Owner5["Share work with a person or another team"]
    Owner6["What a shared chat's agent runs on"]
    Owner7["Sign in to a hosted org gateway"]
    Owner8["Follow the identity provider's directory"]
    Owner9["Reach a teammate's personal chat as a guest"]
    Owner10["Stop a guest's turn on a personal chat"]
    Owner11["Vouch for a guest and admit them at the org relay"]
    Owner12["Bridge a teammate's window to a personal chat"]
    Owner13["One membership model for every identity provider"]
```

## Browse this area

- [Authentication admission and credential receipts](auth-admission.md)
- [Credential lifecycle and access](auth-credential.md)
- [Registry refusal evidence](auth-registry-refusal.md)
- [Change an organization's groups](auth-group-registry.md) (proposed)
- [Reach work owned by a group](auth-group-access.md) (proposed)
- [Share work with a person or another team](auth-resource-shares.md) (proposed)
- [What a shared chat's agent runs on](auth-shared-use-credential.md)
- [Sign in to a hosted org gateway](auth-hosted-sign-in.md) (proposed)
- [Follow the identity provider's directory on the leader](auth-directory-feed.md) (proposed)
- [One membership model for every identity provider](auth-membership-sources.md) (proposed)
- [Reach a teammate's personal chat as a guest](auth-guest-session.md) (proposed)
- [Stop a guest's turn on a personal chat](auth-guest-settle.md) (proposed)
- [Vouch for a guest and admit them at the org relay](auth-org-attest.md) (proposed)
- [Bridge a teammate's window to a personal chat](auth-guest-bridge.md) (proposed)

## Model coverage

Component index. This page groups independent owners; its component arrows are not a lifecycle or a model proof. Open the feature pages for exact checked scope and exclusions.
