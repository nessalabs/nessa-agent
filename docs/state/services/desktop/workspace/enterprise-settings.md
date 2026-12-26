---
id: desktop-workspace-enterprise-settings
title: See the enterprise in Settings
kind: statechart
status: implemented
sourceRevision: "d50940454e47c6333ee0946f18a7b71dbcc8c8fb"
parent: desktop-workspace
summary: Settings › Enterprise reads enterprise.get from the active
  gateway when it opens and again a minute after each read settles, and shows
  what the gateway answered. An answer to an older ask, or to another gateway,
  moves nothing; a failed read again keeps what was shown and says so.
sources:
  - design/features/enterprise/enterprise-membership.md
  - docs/design/enterprise-layer/contracts.md
  - src/desktop/settings/enterprise/model/enterprise-page.ts
  - src/desktop/settings/enterprise/model/enterprise-page.test.ts
  - src/desktop/settings/enterprise/adapters/enterprise-gateway.ts
  - src/desktop/settings/enterprise/ui/enterprise-tab.tsx
  - src/desktop/settings/enterprise/ui/enterprise-page.tsx
  - src/desktop/settings/enterprise/model/org-edit.ts
  - src/desktop/settings/enterprise/model/org-edit.test.ts
  - src/desktop/settings/enterprise/ui/enterprise-org-page.tsx
  - src/desktop/teams/model/team-reads.ts
  - src/desktop/teams/ui/use-team-read.ts
  - src/clock/ui/use-visibility-poll.ts
diagramLinks: {}
---

# See the enterprise in Settings

A person opens Settings › Enterprise. The page shows the enterprise
the active gateway's organization is in, from the signed view that gateway
holds: its name, the caller's role where the gateway names one, how old the
view is, and the organizations it lists. An organization alone in its
enterprise of one shows its name and "Just this organization".

The gateway's side is the organization link (`enterprise.get`,
`crates/nessa-enterprise/src/link/`); the contract is section 7 of
`docs/design/enterprise-layer/contracts.md`, and the rule is ENTORG-015 in
`design/features/enterprise/enterprise-membership.md`.

## One owner for each fact

| Fact | Owner | The window |
| --- | --- | --- |
| Which enterprise, its name, its organizations and their state | the gateway's view cache | shows `enterprise.get` as answered, in its order |
| Whether the view is too old for work across organizations | the gateway (`view.fresh`) | says "Sharing paused" only when the gateway says so |
| How old the view is | the gateway (`view.ageMs`) | whole minutes of the last answer |
| The caller's role | the gateway (`role`, null in a served enterprise until E3) | shown only when named |
| Which answer is shown | `teamReadReducer` | the newest answered ask for the gateway asked about now |
| When to read | `useVisibilityPoll` (after settle, immediate) | every read, the first and each Try again included: on open, then a minute after each read settles, while the page is open and visible |

The window never ages the view itself and never decides whether it is fresh.
Your own organization's page changes only what the gateway offers today, the
organization rule and the leave (below); joining, people and sharing across
organizations wait for their gateway methods (ENT-2d, ENT-3, ENT-4, ENT-5).

## A read and what it shows

```mermaid
stateDiagram-v2
    [*] --> Reading: open the page, or switch the active gateway / new key
    Reading --> OfOne: answer for this key, newer than the one shown, ofOne
    Reading --> Served: answer for this key, newer than the one shown, not ofOne
    Reading --> Reading: answer for another key or an older ask / dropped
    Reading --> NotConfigured: refused not_supported
    Reading --> NoView: refused unavailable / Try again
    Reading --> Failed: any other failure / Try again
    NoView --> Reading: Try again, or the next poll
    Failed --> Reading: Try again, or the next poll
    OfOne --> OfOne: the next poll answers
    Served --> Served: the next poll answers
    OfOne --> Stale: the next poll fails / last answer kept, Try again
    Served --> Stale: the next poll fails / last answer kept, Try again
    Stale --> OfOne: a later read answers ofOne
    Stale --> Served: a later read answers not ofOne
```

A read is keyed by the active gateway's id, so an answer asked of the
gateway shown before is never shown (`useAnsweredTeamRead`). The poll makes
the first read too (the read hook does not read on mount), and Try again goes
through the poll's `readNow`, so it knows every read in flight: it asks again only after the read before it settled, showing
the window again while a read is pending does not start a second one, and the
first minute counts from when the first read settles. It stops when the page
closes. The page is keyed by the gateway's id, so a gateway switch
remounts it and the new poll reads the new gateway at once.

## Verification

`[ENTORG-015|property|newest-read-shown]` walks every order of asks for two
gateways, answers in four shapes and three kinds of failure, up to six steps,
and compares each page with an oracle written from this chart.
`[ENTORG-015|property|other-gateway-never-shown]` checks after every step that
a shown enterprise answers an ask about the gateway asked about now. Both fail
when the reducer stops dropping older answers or answers for another key.
`enterprise-tab.test.tsx` covers each page, the minute poll and that it leaves
no timer behind. The eval story `enterprise-settings-window` checks in a real
window that a gateway alone in its enterprise of one lists no Enterprise page
(WORKSP-005).

## Your organization's rule and leaving

Your own organization's row opens its page. Others' rows open nothing: the
view carries no other organization's rule.

| Fact | Owner | The page |
| --- | --- | --- |
| The rule and the registry revision | `organization.getPolicy` (the organization's registry) | shows it as read |
| Whether a change is allowed | the gateway (Cedar `organization.manage`) | offers it to everyone, shows the refusal |
| Which save or leave is in flight | `orgEditReducer` | one save and one leave, each under its own number; an answer to any other number changes nothing |
| The state after a leave | the held view | reads the status again once the leave is answered |

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Saving: switch flipped (revision read, rule changed) / save n
    Saving --> Idle: saved n / keep the saved rule, read the rule again
    Saving --> Idle: refused n / say why, read the rule again
    Saving --> Saving: switch flipped again / ignored
    Idle --> Idle: switch flipped while the rule is read again / ignored
    Idle --> Idle: the read after a save lands / switches on again
    Saving --> Saving: answer for another number / dropped
    state Leaving {
        [*] --> NotAsked
        NotAsked --> Confirming: Leave enterprise…
        Confirming --> NotAsked: Cancel
        Confirming --> Asking: Leave / ask n
        Asking --> Asked: answered n / back to the enterprise page, read the status again
        Asking --> NotAsked: refused n / say why, offer the leave again
        Asking --> Asking: answer for another number / dropped
    }
```

After a save the page keeps showing the saved rule until a read at that
revision or later arrives, so a switch never flips back for the time a read
takes. A refused save reads the rule again, so the switches show what the
registry holds. `[ENTORG-015|test|rule-saved]`, `rule-refused`, `leave-asked`
and `leave-refused` in `enterprise-tab.test.tsx` cover the page;
`org-edit.test.ts` walks every order of saves, leaves and answers up to five
steps and fails when an answer for another number moves anything, when two
saves run at once, when a leave is asked outside the confirmation or twice, or
when a read is skipped after an answered save.

One refusal line shows at a time: the last refused answer applied replaces the
one before, and a new switch change or a confirmed leave clears it. The
switches stay off from an answered save (or refusal) until the read that
follows lands, and while that read has failed, so no change goes out at a
revision the registry has moved past. A leave refused with `unavailable`, or whose answer never arrived, also
reads the status again, since the leave may still land.
