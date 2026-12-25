import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asOwner } from "../client.ts"
import { withScriptedProvider } from "../scripted-provider.ts"
import { GATEWAY_ONLY, gatewayWorld } from "../world.ts"

export default story(
  {
    rule: "PROVIDER-024",
    scenario: "live-discussion",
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
          title: "Export fails on Safari",
          state: "todo",
          body: "Steps: open Safari, press Export.",
          comments: [
            { comment: "c1", author: "dana", body: "Also on 17.4", reactions: [] },
          ],
        },
      },
      ["s1"],
      async (provider) => {
        await asOwner(people, async (client) => {
          await provider.sync(client)
          const [card] = await provider.board(client)
          assert.ok(card !== undefined)
          const discussion = await provider.discussion(client, card.issueId)
          assert.equal(discussion.body, "Steps: open Safari, press Export.")
          assert.deepEqual(
            discussion.comments.map((comment) => [comment.author, comment.body]),
            [["dana", "Also on 17.4"]],
            "opening a mirror reads its discussion live from the provider",
          )

          provider.revoke(["s1"])
          await assert.rejects(
            provider.discussion(client, card.issueId),
            /not_allowed/,
            "a revoked scope's discussion is refused",
          )
        })
      },
    )
  },
)
