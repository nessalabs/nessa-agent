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
  async ({ people, world }) => {
    await asOwner(people, (first) =>
      inAnotherWindow(world, async (second) => {
        const opened = await first.issues.create({
          projectId: "default",
          title: "Two windows",
        })
        const seenBySecond = (await second.issues.read(opened.issueId)).issue
        const moved = await first.issues.update({
          issue: opened.issueId,
          version: opened.version,
          title: "First window's title",
        })
        const edit = await refusal(
          second.issues.update({
            issue: opened.issueId,
            version: seenBySecond.version,
            title: "Second window's title",
          }),
        )
        assert.equal(edit?.code, "issue_stale")
        assert.equal(edit?.details, undefined, "a stale refusal carries the issue")
        const park = await refusal(
          second.issues.setStatus({
            issue: opened.issueId,
            version: seenBySecond.version,
            action: "park",
          }),
        )
        assert.equal(park?.code, "issue_stale")
        const now = (await second.issues.read(opened.issueId)).issue
        assert.equal(now.version, moved.version)
        assert.equal(now.title, "First window's title")
        assert.equal(now.status, "todo")
      }),
    )
  },
)
