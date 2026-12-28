import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asOwner, inAnotherWindow, refusal } from "../client.ts"
import { GATEWAY_ONLY, gatewayWorld } from "../world.ts"

export default story(
  {
    rule: "ISSUE-003",
    scenario: "second-window-edit-is-refused-stale",
    needs: GATEWAY_ONLY,
    world: gatewayWorld(),
  },
  async ({ people }) => {
    await asOwner(people, (first) =>
      inAnotherWindow(people, async (second) => {
        const opened = (
          await first.issues.create({ projectId: "default", title: "Two windows" })
        ).issue
        const seenBySecond = (await second.issues.get({ issueId: opened.issueId })).issue
        const moved = (
          await first.issues.update({
            issueId: opened.issueId,
            ifRevision: opened.revision,
            title: "First window's title",
          })
        ).issue
        const edit = await refusal(
          second.issues
            .update({
              issueId: opened.issueId,
              ifRevision: seenBySecond.revision,
              title: "Second window's title",
            })
            .then(({ issue }) => issue),
        )
        assert.equal(edit?.code, "revision_moved")
        assert.equal(edit?.details, undefined, "a stale refusal carries details")
        const park = await refusal(
          second.issues
            .setStatus({
              issueId: opened.issueId,
              ifRevision: seenBySecond.revision,
              action: "park",
            })
            .then(({ issue }) => issue),
        )
        assert.equal(park?.code, "revision_moved")
        const now = (await second.issues.get({ issueId: opened.issueId })).issue
        assert.equal(now.revision, moved.revision)
        assert.equal(now.title, "First window's title")
        assert.equal(now.status, "todo")
      }),
    )
  },
)
