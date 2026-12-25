# A key for a program outside Nessa

## User intent

A person makes a key in Settings › Advanced › Outside apps for a program they run
outside Nessa, such as a dashboard. The key's secret is shown once and is gone
after Done. The program signs in with that key and sees only what the key
allows. When the person revokes the key, the program stops and does not
sign in again.

Sources, each quoted where a rule below rests on it:

- [Make and revoke a key for a program outside Nessa](../../../docs/state/services/desktop/workspace/outside-app-keys.md):
  "The secret | the first answer to the issue request, only | Settings shows
  it once; Done forgets it"; "so the program sees only what its key allows
  and only its own chats, never the person's"; "Revoke sends
  `credentials.revoke`. The gateway ends the key's sessions, and the
  program's next request is refused with `credential_revoked`."

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the
  owner. The program is the outside dashboard example
  (`packages/nessa-client/examples/outside-dashboard/dashboard.ts`), linked
  through `@nessa/client` with the key's secret.
- A key made without chat access may only check that Nessa is running, so
  the dashboard's summary has health and no chats.

## Requirements

- **OUTKEY-001**: A key made in Settings shows its secret once, which is gone after Done, and the key is listed; a program linked with it sees Nessa healthy and no chats; Revoke takes the key off the list, stops the program, and the program does not link again.
  Required scenarios: key-made-used-revoked

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/outside-key.ts` on a
  local world with the Chromium window. It replaces the stress step
  `outsideKey`.

## Verification

- `verification/eval/desktop/stories/outside-key.ts`
