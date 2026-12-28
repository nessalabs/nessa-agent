# Feature: Project place switching

## User intent

From [project-place.md](../../../docs/state/services/desktop/workspace/project-place.md): switching a project's Where it runs setting to Cloud box while a session is working locally asks for confirmation, naming the running session that stays local, and cancelling leaves the project running locally.

A switch to the cloud uses the person's default cloud, the one Settings keeps, and says which cloud it is when something stops it.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| PROJPLACE-001 | Choosing Cloud box in a project's Where it runs settings while a local session is working opens a confirmation dialog stating that the running session stays local, and cancelling preserves local placement. | `spec-test: verification/eval/desktop/stories/project-place.ts` |
| PROJPLACE-002 | A switch to the cloud reads the person's default cloud once, in its first step, and every later step uses that cloud, also when the default changes on the way. A cloud that cannot be connected or asked stops the switch and is named, unless the saved sign-ins are locked or the default itself could not be read, and a cloud without a sign-in page of its own also with where to connect it. A sign-in page opens only for the newest pick. Try again reads the default again. | `spec-test: verification/eval/desktop/stories/project-place-default-cloud.ts`, `spec-test: src/desktop/workspace/model/project-place.test.ts`, `spec-test: src/desktop/workspace/adapters/store/place-commands.test.ts`, `spec-test: src/desktop/workspace/adapters/gateway/cloud-places.test.ts` |
| PROJPLACE-003 | The default cloud is the one the person chose, also while its connection is broken. While nobody chose, it is the only connected cloud, so nobody has to choose the only cloud they have, and Boat when none or several are connected. Settings offers the choice while two are connected, and while the chosen one is not connected and another is. Disconnecting a cloud forgets the choice of it, and the record says where new boxes go from then on. A record that cannot be kept never keeps the connection or the choice; the disconnect then says that it may have happened, and that change is not recorded later. | `spec-test: crates/nessa-gateway-machines/tests/cloud_accounts.rs`, `spec-test: src/desktop/clouds/ui/default-cloud-row.test.tsx` |
| PROJPLACE-004 | The copy of a project that goes to its box holds the files Git carries, the history where it fits, and the files that hold secrets by their name, such as `.env`, also where Git ignores them, because the box is the person's own. Which ones is the SDK's list, the same as for a thread that works elsewhere (AWAY-009). The copy's own list of excluded files names each of them, so Git ignores them there too, also when the copy has no history and someone starts one. When the copy has such a list already, they are added to it, and when that can't be done nothing lands. One that a `.gitignore` of the project takes back in stays, because an agent could commit it. The folder it lands in may hold rules of its own: each secret is asked about there again before it is written, and one that those rules would let in stays behind. When that list, Git's or one of the secrets cannot be read, nothing is copied. On Windows the ignored ones stay. | `spec-test: crates/nessa-conversation-stores/tests/conversation/folder_copies.rs` |

## Scenarios

- `project-place-confirms-working-session-before-switching-to-cloud` (`PROJPLACE-001`): open a project with one running local session, open its channel settings Where it runs tab, select Cloud box, verify the confirmation dialog warns about the working session staying local, and verify Cancel keeps `data-channel-where="here"`.
- `project-place-switches-to-the-default-cloud` (`PROJPLACE-002`): with Agent37 as the default and its connection gone since it was read, select Cloud box, verify the message names Agent37 and no box is asked for; connect it, try again, and verify the box asked for is Agent37's and Boat's sign-in was never started.
