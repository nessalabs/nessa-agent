import assert from "node:assert/strict"
import { writeFileSync } from "node:fs"
import { createServer } from "node:http"
import type { AddressInfo } from "node:net"
import { join } from "node:path"
import type { VoiceCall } from "@nessa/client/internal"
import { openVault } from "../../desktop/compute.ts"
import { sendText } from "../../src/client-steps.ts"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { seedConversation, waitForTurn } from "../turns.ts"

const KEY = "eval-voice-key"
const NO_GRANT = "00000000-0000-4000-8000-00000000abcd"
const ASK = {
  question: "Keep the old token format?",
  choices: [
    { label: "Keep it", consequence: "Existing scripts keep working." },
    { label: "Switch", consequence: "Older scripts must be updated." },
  ],
  recommended: 0,
  reason: "Active scripts still use it.",
}

function refusedAs(refusal: string) {
  return (error: unknown) =>
    error instanceof Error && "code" in error && error.code === refusal
}

async function listenAsVoice() {
  const briefs: string[] = []
  const server = createServer((request, response) => {
    const chunks: Buffer[] = []
    request.on("data", (chunk: Buffer) => chunks.push(chunk))
    request.on("end", () => {
      const known = request.headers.authorization === `Bearer ${KEY}`
      if (known) {
        const { session } = JSON.parse(Buffer.concat(chunks).toString("utf8")) as {
          readonly session: { readonly instructions: string }
        }
        briefs.push(session.instructions)
      }
      response
        .writeHead(known ? 200 : 401, { "content-type": "application/json" })
        .end(JSON.stringify(known ? { value: "ek_eval", expires_at: 4_000_000_000 } : {}))
    })
  })
  await new Promise<void>((done) => server.listen(0, "127.0.0.1", done))
  const { port } = server.address() as AddressInfo
  return {
    briefs,
    provider: {
      apiBase: `http://127.0.0.1:${port}`,
      callUrl: `ws://127.0.0.1:${port}`,
      transport: "scripted",
    },
    close: () => server.close(),
  }
}

export default story(
  {
    rule: "SESSAREA-023",
    scenario: "a-voice-call-from-key-to-end",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const realtime = await listenAsVoice()
    try {
      const file = join(world.server.directory, "voice-provider.json")
      writeFileSync(file, JSON.stringify(realtime.provider))
      await world.server.restart({ env: { NESSA_VOICE_REALTIME: file } })
      const client = await people.owner.app()
      const { voice, sessions: chats } = client
      const codex = world.agent("codex")
      const { conversationId } = await seedConversation(
        client,
        (turn) => codex.queueTurn(turn),
        "codex",
        "a chat somebody talks to",
        abort,
      )

      await assert.rejects(voice.getStatus(), refusedAs("vault_locked"))
      await openVault(client)
      assert.equal((await voice.getStatus()).keySaved, false)
      await assert.rejects(
        voice.startCall({ sessionId: conversationId }),
        refusedAs("voice_key_missing"),
      )
      await voice.setKey({ key: "a-key-nobody-knows" })
      await assert.rejects(
        voice.startCall({ sessionId: conversationId }),
        refusedAs("voice_key_rejected"),
      )
      assert.equal((await voice.setKey({ key: KEY })).keySaved, true)
      const about: VoiceCall = await voice.startCall({ sessionId: conversationId })
      assert.equal(about.clientSecret, "ek_eval")
      assert.equal(about.grantId, undefined)

      const { revision: rev } = await chats.getDecisionHelper()
      await chats.setDecisionHelper({
        change: { kind: "set", key: "screen", value: false },
        ifRevision: rev,
      })
      const seen = new Set(
        (await chats.get({ sessionId: conversationId })).messages.map(
          (each) => each.turnId,
        ),
      )
      await codex.queueTurn({
        steps: [
          {
            do: "tool",
            title: "Ask the owner",
            call: { server: "nessa-agents", tool: "ask_owner", arguments: ASK },
            save: "asked",
          },
          { do: "text", chunks: ["Waiting for you."] },
          { do: "end" },
        ],
      })
      await sendText(client, conversationId, "ask about the tokens")
      await waitForTurn(
        client,
        conversationId,
        seen,
        "ask about the tokens",
        abort,
        "ask",
      )
      const ask = await waitFor(
        async () =>
          (await chats.list({})).items.find((each) => each.sessionId === conversationId)
            ?.ask,
        (found) => found !== undefined,
        abort,
        "the decision to wait",
      )
      assert.ok(ask)

      const paused = async () =>
        (await chats.listDecisions({ sessionId: conversationId })).items[0]
          ?.autoPickPaused === true
      assert.equal(await paused(), false)
      const call = await voice.startCall({ place: "decisions" })
      assert.equal(await paused(), true)
      const grantId = call.grantId
      assert.ok(grantId)
      const brief = realtime.briefs.at(-1)
      assert.ok(brief?.includes(ask.askId))
      assert.ok(brief?.includes(ASK.question))
      const read = await voice.callTool({
        grantId,
        askId: ask.askId,
        tool: "read_session",
        arguments: {},
      })
      assert.ok(read.text.length > 0)
      await assert.rejects(
        voice.callTool({
          grantId: NO_GRANT,
          askId: ask.askId,
          tool: "read_session",
          arguments: {},
        }),
        refusedAs("voice_grant_unknown"),
      )
      await assert.rejects(
        voice.callTool({
          grantId,
          askId: "f".repeat(32),
          tool: "read_session",
          arguments: {},
        }),
        refusedAs("decision_not_waiting"),
      )
      assert.ok((await voice.renewCall({ grantId })).expiresAtMs > 0)
      await voice.endCall({ grantId })
      assert.equal(await paused(), false)
      await assert.rejects(voice.renewCall({ grantId }), refusedAs("voice_grant_unknown"))
      assert.equal((await voice.deleteKey()).keySaved, false)
    } finally {
      realtime.close()
    }
  },
)
