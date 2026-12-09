# Feature: Project place switching

## User intent

From [project-place.md](../../../docs/state/services/desktop/workspace/project-place.md): switching a project's Where it runs setting to Cloud box while a session is working locally asks for confirmation, naming the running session that stays local, and cancelling leaves the project running locally.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| PROJPLACE-001 | Choosing Cloud box in a project's Where it runs settings while a local session is working opens a confirmation dialog stating that the running session stays local, and cancelling preserves local placement. | `spec-test: verification/eval/desktop/stories/project-place.ts` |

## Scenarios

- `project-place-confirms-working-session-before-switching-to-cloud` (`PROJPLACE-001`): open a project with one running local session, open its channel settings Where it runs tab, select Cloud box, verify the confirmation dialog warns about the working session staying local, and verify Cancel keeps `data-channel-where="here"`.
