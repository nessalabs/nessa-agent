import assert from "node:assert/strict"
import type { Issue } from "@nessa/client/internal"
import { story } from "../../src/index.ts"
import { asOwner, everyIssue } from "../client.ts"
import { GATEWAY_ONLY, gatewayWorld } from "../world.ts"

export default story(
  {
    rule: "ISSUE-005",
    scenario: "parent-counts-follow-children",
    needs: GATEWAY_ONLY,
    world: gatewayWorld(),
  },
  async ({ people }) => {
    await asOwner(people, async (client) => {
      const parent = (
        await client.calls.issues.create({ projectId: "default", title: "Parent" })
      ).issue
      const children: Issue[] = []
      for (const name of ["one", "two", "three"])
        children.push(
          (
            await client.calls.issues.create({
              projectId: "default",
              title: `Child ${name}`,
              parent: parent.issueId,
            })
          ).issue,
        )
      const counts = async () => {
        const card = (await everyIssue(client)).find(
          (each) => each.issueId === parent.issueId,
        )
        assert.ok(card, "the parent is listed")
        return { children: card.childCount, done: card.doneChildren }
      }
      assert.deepEqual(await counts(), { children: 3, done: 0 })
      await client.calls.issues.setStatus({
        issue: children[0].issueId,
        version: children[0].version,
        action: "close",
      })
      assert.deepEqual(await counts(), { children: 3, done: 1 })
      await client.calls.issues.setStatus({
        issue: children[1].issueId,
        version: children[1].version,
        action: "cancel",
      })
      assert.deepEqual(await counts(), { children: 3, done: 1 })
      await client.calls.issues.update({
        issue: children[2].issueId,
        version: children[2].version,
        parent: null,
      })
      assert.deepEqual(await counts(), { children: 2, done: 1 })
      const named = (
        await client.calls.issues.get({ issue: parent.issueId })
      ).entries.filter((entry) =>
        JSON.stringify(entry.event ?? {}).includes(children[0].issueId),
      )
      assert.ok(named.length > 0, "the parent's timeline names its sub-issue")
    })
  },
)
