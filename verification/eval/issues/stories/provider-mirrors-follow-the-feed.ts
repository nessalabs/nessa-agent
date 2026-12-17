import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asOwner, everyIssue } from "../client.ts"
import { withScriptedProvider } from "../scripted-provider.ts"
import { GATEWAY_ONLY, gatewayWorld } from "../world.ts"

// PROVIDER-024: an MCP provider's issues are saved as mirrors. A moved issue
// keeps its mirror, a reused address gets a new one, a removal closes one,
// and an expired cursor's full scan closes what vanished without a removal.
export default story(
  {
    rule: "PROVIDER-024",
    scenario: "moved-and-reused",
    needs: GATEWAY_ONLY,
    world: gatewayWorld(),
  },
  async ({ world, people }) => {
    const item = (scope: string, address: string, version: string, title: string) => ({
      scope,
      item: address,
      version,
      title,
      state: "todo",
    })
    await withScriptedProvider(
      world,
      people,
      {
        h1: item("s1", "a#1", "v1", "Export fails on Safari"),
        h2: item("s1", "a#2", "v1", "Sidebar flickers"),
        h3: item("s2", "b#1", "v1", "Login loops"),
      },
      ["s1", "s2"],
      async (provider) => {
        await asOwner(people, async (client) => {
          await provider.sync(client)
          const first = await provider.board(client)
          assert.deepEqual(
            first.map((card) => card.title).sort(),
            ["Export fails on Safari", "Login loops", "Sidebar flickers"],
          )
          const exportId = first.find((card) => card.title.startsWith("Export"))!.issueId
          const listed = (await everyIssue(client)).map((card) => card.title)
          assert.ok(listed.includes("Sidebar flickers"), "a mirror is an ordinary issue")

          // Moved to the other scope: the same issue.
          provider.put("h1", item("s2", "b#2", "v2", "Export fails on Safari 18"))
          // Removed, and a new handle takes its address: a new issue.
          provider.remove("h2")
          provider.put("h4", item("s1", "a#2", "v1", "Sidebar flickers again"))
          await provider.sync(client)
          const second = await provider.board(client)
          const moved = second.find((card) => card.issueId === exportId)
          assert.equal(moved?.title, "Export fails on Safari 18")
          assert.ok(!second.some((card) => card.title === "Sidebar flickers"))
          const reused = second.find((card) => card.title === "Sidebar flickers again")
          assert.ok(reused !== undefined && reused.issueId !== exportId)

          // Gone with nothing in the feed; the expired cursor's scan closes it.
          provider.vanishAndExpire("h3")
          await provider.sync(client)
          const third = await provider.board(client)
          assert.ok(!third.some((card) => card.title === "Login loops"), "scan closed it")
          assert.equal(third.find((card) => card.issueId === exportId)?.title, moved?.title)
        })
      },
    )
  },
)
