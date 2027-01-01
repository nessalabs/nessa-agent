import assert from "node:assert/strict"
import { seededRandom, story, waitFor } from "../../src/index.ts"
import { everyIssue, ownerConnection } from "../client.ts"
import { follow, open } from "../feed.ts"
import { GATEWAY_ONLY, gatewayWorld } from "../world.ts"

const STEPS = 12
const RECONNECT = { maxAttempts: 60 }

export default story(
  {
    rule: "IFEED-002",
    scenario: "dropped-connection-resumes-where-it-was",
    needs: [...GATEWAY_ONLY, "fault.kill", "fault.proxy"],
    world: gatewayWorld(),
  },
  ({ world, seed, abort }) => {
    const { clientUrl, ...direct } = world.gateway!
    return ownerConnection(
      { ...direct, url: clientUrl },
      "follow-tasks",
      async (client) => {
        const random = seededRandom(seed)
        const project = { projectId: "default" }
        const newest = new Map<
          string,
          { readonly issueId: string; readonly changeSeq: number }
        >()
        const answered = <T>(call: () => Promise<T>, what: string) =>
          waitFor(() => call().catch(() => undefined), Boolean, abort, what) as Promise<T>
        const create = async () => {
          const card = (
            await client.issues.create({ ...project, title: `Task ${newest.size}` })
          ).issue
          newest.set(card.issueId, card)
        }
        const change = async () => {
          const { issueId } = random.pick([...newest.values()])
          const title = `Changed ${random.int(1_000_000)}`
          const card = await answered(async () => {
            const { issue } = await client.issues.get({ issueId: issueId })
            if (issue.title === title) return issue
            return client.issues
              .update({ issueId: issueId, ifRevision: issue.revision, title })
              .then(({ issue }) => issue)
          }, "a change")
          newest.set(issueId, card)
        }
        const caughtUp = () =>
          feed.until(
            () =>
              feed.states.at(-1) === "live" &&
              [...newest.values()].every(
                (card) => (feed.held.get(card.issueId)?.changeSeq ?? 0) >= card.changeSeq,
              ),
            "every change",
          )
        const cut = async () => {
          await world.faults.proxy.drop()
          await world.faults.proxy.heal()
        }
        const stall = async () => {
          await world.faults.proxy.stall()
          const changing = change()
          await world.faults.proxy.heal()
          await changing
        }
        const restart = async () => {
          await world.faults.kill("gateway", "SIGKILL")
          await world.faults.restart("gateway")
        }
        for (let index = 0; index < 8; index += 1) await create()
        const feed = follow(client, project, abort)
        await caughtUp()
        assert.equal(feed.told.length, newest.size)
        for (let step = 0; step < 3; step += 1) {
          const before = feed.states.length
          await cut()
          await change()
          await feed.until(() => feed.states.slice(before).includes("waiting"), "the cut")
          await caughtUp()
        }
        assert.equal(feed.starts, 1, "a cut connection goes on where it was")
        assert.equal(feed.told.length, newest.size + 3, "a cut repeats no task")
        for (let step = 0; step < STEPS; step += 1) {
          const before = random.int(2) === 0
          if (before) await change()
          await random.pick([cut, stall, restart, async () => {}])()
          if (!before) await change()
          if (random.int(2) === 0) await caughtUp()
        }
        await caughtUp()
        const newestTold = new Map<string, number>()
        for (const card of feed.told) {
          assert.ok(card.changeSeq >= (newestTold.get(card.issueId) ?? 0))
          newestTold.set(card.issueId, card.changeSeq)
        }
        const truth = await answered(() => everyIssue(client, "default"), "the tasks")
        assert.deepEqual(open(feed.held.values()), open(truth))
        await feed.stop()
      },
      RECONNECT,
    )
  },
)
