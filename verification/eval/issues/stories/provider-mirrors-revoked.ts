import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asOwner, everyIssue } from "../client.ts"
import { withScriptedProvider } from "../scripted-provider.ts"
import { GATEWAY_ONLY, gatewayWorld } from "../world.ts"

export default story(
  {
    rule: "PROVIDER-024",
    scenario: "revoked-list",
    needs: GATEWAY_ONLY,
    world: gatewayWorld(),
  },
  async ({ world, people }) => {
    await withScriptedProvider(
      world,
      people,
      {
        h1: {
          scope: "s1",
          item: "a#1",
          version: "v1",
          title: "Payroll export leaks",
          state: "todo",
        },
      },
      ["s1"],
      async (provider) => {
        await asOwner(people, async (client) => {
          await provider.sync(client)
          assert.equal(await provider.lastOutcome(client), "complete")
          const [saved] = await provider.board(client)
          assert.equal(saved?.title, "Payroll export leaks")

          provider.revoke(["s1"])
          assert.deepEqual(
            await provider.board(client),
            [],
            "a revoked scope serves nothing",
          )
          assert.equal(await provider.lastOutcome(client), "not_signed_in")
          const listed = await everyIssue(client)
          assert.ok(
            !listed.some((card) => card.title === "Payroll export leaks"),
            "the ordinary list keeps none of a revoked scope's content",
          )

          provider.revoke([])
          await provider.sync(client)
          assert.equal(await provider.lastOutcome(client), "complete")
          const [back] = await provider.board(client)
          assert.deepEqual(
            [back?.issueId, back?.title],
            [saved?.issueId, "Payroll export leaks"],
            "access back shares the same issue again",
          )
        })
      },
    )
  },
)
