# Feature: Join an organization card

## User intent

Joining an organization is a card, not a bare form (Saurav, 2026-12-19: "let's make this a nice card … with invite link … some isometric slightly colourful art"; mock agreed 2026-12-20: "looks good for now lets ship this properly"). The card has art across its top, one centred title for each step, a compact field with Join inside it, a back chevron in its top-left corner instead of Back or Cancel text, and compact buttons. Each step shows one thing to do, with no subtitle.

"Continue with Nessa" (finding the organizations that know your email) is left out until Nessa Cloud can list them (decision card, 2026-12-20). Issue: [#2410](https://github.com/nessalabs/nessa-agent/issues/2410).

Sources:

- [Hosted sign-in](../../../docs/state/services/auth/auth-hosted-sign-in.md)
- [Workspaces](./workspaces.md) (WORKSP-002, WORKSP-006 own first launch and the switcher's Join an organization)
- Mock: claude.ai/artifact/Fjs8wENM8JaQVGrc8EXwNQ

## Requirements

- **ORGCARD-001**: The same card joins an organization from the workspace switcher's dialog, first launch and Devices › Add device › Organization. In the dialog the card is the whole panel, the dialog keeps "Join an organization" as its accessible name on every step, and the dialog's close button and Escape close it. On first launch the back chevron on the first step returns to the choice; on the Devices page "‹ Devices" does. There is one back at a time: from the sign-in step on, the card's chevron replaces "‹ Devices", and while the organization is being added there is none.
  Required scenarios: dialog-is-the-card, leaves-from-the-first-step-only-on-a-cover, first-launch-back-returns-to-the-choice
- **ORGCARD-002** [property]: The steps are the field ("Join an organization"), the organization's sign-in ("Join {organization}", "Sign in with {provider}"), the browser ("Continue in your browser", with "Open the sign-in page again") and adding ("Signing in to {organization}"). From every reachable state, under every event, only these moves happen: back goes from the sign-in step to the field and from the browser step to the sign-in step (ending that sign-in); an answer for a step the person already left changes nothing; the organization and its sign-in carry from the sign-in step through the browser and adding and back.
  Required scenarios: only-the-drawn-moves, carries-the-organization, a-late-answer-changes-nothing, back-keeps-the-link
- **ORGCARD-003**: Join is disabled until something is typed. A problem with what was typed (not a link or address, not an organization, unreachable) shows one line under the field and clears as soon as the person types again; a failed or cancelled sign-in shows its line on the sign-in step.
  Required scenarios: notices-belong-to-their-step, a-typed-problem-clears-on-typing
- **ORGCARD-004**: The window has one Join an organization dialog (`JoinOrganizationHost`). The workspace switcher and Settings › People both ask it to open, and it opens in front of whatever asked, Settings included. Closing it leaves Settings open and returns focus to the button that opened it. If the card fails to load or draw, the window says so with a Close button and the rest of the window keeps working.
  Required scenarios: opens-in-front-of-settings, a-failed-card-can-be-closed

## Scenarios

- `back-keeps-the-link` (`ORGCARD-002`, eval story `verification/eval/desktop/stories/join-organization-card.ts`, which also covers `dialog-is-the-card`, `opens-in-front-of-settings` and `a-typed-problem-clears-on-typing`): open the switcher's Join an organization dialog and verify it is named by its title, shows the art, has no back chevron and Join is disabled; close it with Escape. Open Settings › People, press Join an organization and verify the dialog is in front of Settings, then close it with Escape and verify Settings is still open and the button has focus (`opens-in-front-of-settings`, `ORGCARD-004`). Open Devices › Add device › Organization, type text that is not an address and press Join, verify the notice, type an invite link and verify the notice is gone. Press Join against an organization whose `/.well-known/nessa-identity` names its provider, verify "Join acme.example.test" and "Sign in with idp.example.test", press back and verify the field shows the field step with the link kept, then press Join again and reach the sign-in step.
- `a-failed-card-can-be-closed` (`ORGCARD-004`, `src/desktop/workspace/ui/join-organization-host.test.tsx`): reject the card's load, open the dialog, verify the failure is shown beside the untouched window, and close it.
- WORKSP-006 (`verification/eval/enterprise/stories/workspaces-first-launch-and-switch.ts`) still joins a hosted organization end to end through the card from first launch.

## Accepted limits

- Back while the address is being checked drops the answer, but the discovery request itself (`HostedSignIn.forGateway`, one GET of `/.well-known/nessa-identity`) runs to its end: it takes no abort signal today. Its answer changes nothing.

## State

One owner: `joinStep` in `src/desktop/devices/model/join-organization.ts`, a pure reducer over the steps `address → checking → ready → waiting → adding`, plus a notice that belongs to `address` (invalid, not an organization, unreachable) or `ready` (failed). The card dispatches every event to it and draws what it returns.

```mermaid
stateDiagram-v2
  [*] --> address
  address --> address: edited (clears notice) / invalid
  address --> checking: check
  checking --> ready: found
  checking --> address: notOrganization / unreachable / back
  ready --> waiting: signIn
  ready --> address: back
  waiting --> waiting: opened (url)
  waiting --> adding: signedIn (after opened)
  waiting --> ready: failed / back
  adding --> ready: failed
```

Stale async results are dropped twice: `attempts` (`src/desktop/devices/ui/attempts.ts`) stops an await of a superseded attempt, and the reducer accepts an answer only in the step it belongs to (`found` only in `checking`, `signedIn` only in `waiting` after `opened`). Verification: `join-organization.test.ts` (the `[ORGCARD-002|property|…]` checks) walks every state reachable from the start under every event and checks that only the drawn transitions move, that notices sit only where they belong, that the organization and its sign-in carry through `ready → waiting → adding → ready`, and that the back chevron shows exactly on the steps that have one.
