import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asOwner, everyIssue, inAnotherWindow } from "../client.ts"
import { follow, open } from "../feed.ts"
import { CLOSED } from "../invariants/cards.ts"
import { GATEWAY_ONLY, gatewayWorld } from "../world.ts"

export default story(
  {
    rule: "IFEED-001",
    scenario: "a-start-and-its-changes-hold-every-issue",
    needs: GATEWAY_ONLY,
    world: gatewayWorld(),
  },
  async ({ people, seed, abort }) => {
    await inAnotherWindow(people, (reader) =>
      asOwner(people, async (writer) => {
        const project = { projectId: "default" }
        for (let index = 0; index < 270 + (seed % 9); index += 1)
          await writer.issues.create({ ...project, title: `Before ${index}` })
        const made = await everyIssue(writer, "default")
        const feed = follow(reader, project, abort)
        for (let step = 0; step < 6; step += 1) {
          const [edited, closed] = [made[(seed + step * 31) % made.length], made[step]]
          assert.ok(edited !== undefined && closed !== undefined)
          const now = (await writer.issues.get({ issueId: edited.issueId })).issue
          await writer.issues.update({
            issueId: now.issueId,
            ifRevision: now.revision,
            title: `Edited at step ${step}`,
          })
          const shut = (await writer.issues.get({ issueId: closed.issueId })).issue
          await writer.issues.setStatus({
            issueId: shut.issueId,
            ifRevision: shut.revision,
            action: "close",
          })
        }
        const last = (await writer.issues.create({ ...project, title: "After" })).issue
        await feed.until(
          () => feed.held.has(last.issueId) && feed.states.at(-1) === "live",
          "the last write",
        )
        assert.equal(feed.starts, 1)
        const truth = await everyIssue(writer, "default")
        assert.equal(truth.filter((card) => CLOSED.has(card.status)).length, 6)
        assert.deepEqual(open(feed.held.values()), open(truth))
        await feed.stop()
      }),
    )
  },
)
