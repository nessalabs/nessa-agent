import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { newChat, sendText } from "../../src/client-steps.ts"
import { replyText, waitForTurn } from "../turns.ts"

const fill = (start: string, line: string, bytes: number) =>
  `${start}${line.repeat(Math.ceil(bytes / line.length))}`.slice(0, bytes - 4) + " end"

export default story(
  {
    rule: "TURN-021",
    scenario: "longest-message-arrives-whole",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    let client = await people.owner.app()
    const codex = world.agent("codex")
    const { sessionId } = await newChat(client, { agent: "codex" })
    const most = 48 * 1024
    const running = fill("first ", "words the person pasted ", most)
    const waiting = fill("second ", '"key": "value",\n', 40 * 1024)

    await codex.queueTurn({
      steps: [
        { do: "text", chunks: ["Reading."] },
        { do: "pause", ms: 4_000 },
        { do: "end" },
      ],
    })
    await sendText(client, sessionId, running)
    await waitFor(
      async () => JSON.stringify(await client.sessions.get({ sessionId })),
      (view) => view.includes("Reading."),
      abort,
      "the first long message to be worked on",
    )
    await codex.queueTurn({
      steps: [{ do: "text", chunks: ["Read both."] }, { do: "end" }],
    })
    const queued = await sendText(client, sessionId, waiting)
    const held = await waitFor(
      async () =>
        (await client.sessions.get({ sessionId })).pending.find(
          ({ turnId }) => turnId === queued.turnId,
        ),
      (pending) => pending !== undefined,
      abort,
      "the second long message to wait",
    )
    assert.equal(held?.text, waiting)

    const { turn } = await waitForTurn(
      client,
      sessionId,
      new Set(),
      waiting,
      abort,
      "the second long message to be answered",
    )
    assert.equal(turn.status, "completed")
    assert.equal(replyText(turn), "Read both.")

    const frames = (await codex.frames()).map(({ frame }) => JSON.stringify(frame))
    for (const said of [running, waiting]) {
      const written = JSON.stringify(said).slice(1, -1)
      assert.ok(
        frames.some((frame) => frame.includes(written)),
        "the agent is given every word",
      )
    }

    await world.server.restart()
    client = await people.owner.app()
    const kept = await waitFor(
      async () => {
        const view = await client.sessions.get({ sessionId }).catch(() => null)
        return view?.messages.find(({ turnId }) => turnId === queued.turnId)
      },
      (message) => message !== undefined,
      abort,
      "the long message to be read again after the restart",
    )
    assert.equal(kept?.userText, waiting)

    await assert.rejects(sendText(client, sessionId, `${running}x`))
    await assert.rejects(sendText(client, sessionId, "a\n".repeat(most / 2)))
  },
)
