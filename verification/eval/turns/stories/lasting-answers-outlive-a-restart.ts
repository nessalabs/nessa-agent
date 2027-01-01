import assert from "node:assert/strict"
import { newChat, sendText } from "../../src/client-steps.ts"
import { gateway, mock, nessaClient, story, waitFor } from "../../src/index.ts"
import { replyText } from "../turns.ts"

const asksToRun = (command: string) => ({
  do: "permission",
  title: command,
  kind: "execute",
  rawInput: { command },
  allow: [{ do: "text", chunks: [`Ran ${command}. `] }],
  deny: [{ do: "text", chunks: [`Skipped ${command}. `] }],
})

export default story(
  {
    rule: "LASTING-001",
    scenario: "always-and-never-outlive-a-restart-and-end-when-taken-back",
    needs: ["world.local", "agent.mock", "fault.kill"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    let client = await people.owner.app()
    const { permissionTargets } = await nessaClient()
    const codex = world.agent("codex")
    const { sessionId } = await newChat(client, {
      agent: codex.kind,
      approvalMode: "ask",
    })
    const read = () => client.sessions.get({ sessionId })
    const answers = async (
      prompt: string,
      commands: readonly string[],
      given: readonly (readonly [effect: "allow" | "deny", remembers: boolean])[],
    ) => {
      await codex.queueTurn({ steps: [...commands.map(asksToRun), { do: "end" }] })
      await sendText(client, sessionId, prompt)
      const seen = new Set<string>()
      for (const [effect, remembers] of given) {
        const open = await waitFor(
          async () => (await read()).permissions.find((each) => !seen.has(each.reviewId)),
          (found) => found !== undefined,
          abort,
          `a question to answer with ${effect}`,
        )
        const reviewId = open!.reviewId
        seen.add(reviewId)
        const review = await client.chat.readReview({ sessionId, reviewId })
        const { turnId, permissionId, options } = review
        const [target] = permissionTargets({
          sessionId,
          permissions: [{ reviewId, turnId, permissionId, options }],
        })
        const option = options.find(
          (each) => each.effect === effect && each.remembers === remembers,
        )
        assert.ok(target && option, `${review.title} offers ${effect}`)
        await client.chat.answerReview(target, option.id)
      }
      const turn = await waitFor(
        async () => (await read()).messages.find((each) => each.userText === prompt),
        (found) => found?.status === "completed",
        abort,
        `"${prompt}" to end`,
      )
      return replyText(turn!)
    }

    const commands = ["npm test", "npm run deploy"]
    const said = "Ran npm test. Skipped npm run deploy. "
    const lasting = [
      ["allow", true],
      ["deny", true],
    ] as const
    assert.equal(await answers("first", commands, lasting), said)
    await world.faults.kill("gateway", "SIGKILL")
    await world.faults.restart("gateway")
    client = await people.owner.app()
    assert.equal(await answers("second", commands, []), said, "nobody was asked")

    const { items } = await client.sessions.listPermissionRules({
      requestId: "lasting-rules",
    })
    assert.equal(items.length, 2)
    for (const { ruleId } of items)
      await client.sessions.revokePermissionRule({
        ruleId,
      })
    const once = [
      ["deny", false],
      ["allow", false],
    ] as const
    assert.equal(
      await answers("third", commands, once),
      "Skipped npm test. Ran npm run deploy. ",
      "both are asked about again",
    )
  },
)
