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
          await first.calls.issues.create({ projectId: "default", title: "Two windows" })
        ).issue
        const seenBySecond = (await second.calls.issues.get({ issue: opened.issueId }))
          .issue
        const moved = (
          await first.calls.issues.update({
            issue: opened.issueId,
            version: opened.version,
            title: "First window's title",
          })
        ).issue
        const edit = await refusal(
          second.calls.issues
            .update({
              issue: opened.issueId,
              version: seenBySecond.version,
              title: "Second window's title",
            })
            .then(({ issue }) => issue),
        )
        assert.equal(edit?.code, "issue_stale")
        assert.equal(edit?.details, undefined, "a stale refusal carries details")
        const park = await refusal(
          second.calls.issues
            .setStatus({
              issue: opened.issueId,
              version: seenBySecond.version,
              action: "park",
            })
            .then(({ issue }) => issue),
        )
        assert.equal(park?.code, "issue_stale")
        const now = (await second.calls.issues.get({ issue: opened.issueId })).issue
        assert.equal(now.version, moved.version)
        assert.equal(now.title, "First window's title")
        assert.equal(now.status, "todo")
      }),
    )
  },
)
