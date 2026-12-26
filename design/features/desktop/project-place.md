# Feature: Project place switching

## User intent

From [project-place.md](../../../docs/state/services/desktop/workspace/project-place.md): switching a project's Where it runs setting to Cloud box while a session is working locally asks for confirmation, naming the running session that stays local, and cancelling leaves the project running locally.

A switch to the cloud uses the person's default cloud, the one Settings keeps, and says which cloud it is when something stops it.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| PROJPLACE-001 | Choosing Cloud box in a project's Where it runs settings while a local session is working opens a confirmation dialog stating that the running session stays local, and cancelling preserves local placement. | `spec-test: verification/eval/desktop/stories/project-place.ts` |
| PROJPLACE-002 | A switch to the cloud reads the person's default cloud once, in its first step, and every later step uses that cloud, also when the default changes on the way. A default cloud that is not connected stops the switch with its name and where to connect it; Try again reads the default again. | `spec-test: verification/eval/desktop/stories/project-place-default-cloud.ts`, `spec-test: src/desktop/workspace/model/project-place.test.ts`, `spec-test: src/desktop/workspace/adapters/store/place-commands.test.ts`, `spec-test: src/desktop/workspace/adapters/gateway/cloud-places.test.ts` |

## Scenarios

- `project-place-confirms-working-session-before-switching-to-cloud` (`PROJPLACE-001`): open a project with one running local session, open its channel settings Where it runs tab, select Cloud box, verify the confirmation dialog warns about the working session staying local, and verify Cancel keeps `data-channel-where="here"`.
- `project-place-switches-to-the-default-cloud` (`PROJPLACE-002`): with Agent37 as the default and not connected, select Cloud box, verify the message names Agent37 and no box is asked for; connect it, try again, and verify the box asked for is Agent37's and Boat's sign-in was never started.
