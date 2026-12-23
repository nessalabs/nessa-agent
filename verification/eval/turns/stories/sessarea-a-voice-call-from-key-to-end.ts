import assert from "node:assert/strict"
import { writeFileSync } from "node:fs"
import { createServer } from "node:http"
import type { AddressInfo } from "node:net"
import { join } from "node:path"
import type { VoiceCall } from "@nessa/client/internal"
import { openVault } from "../../desktop/compute.ts"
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
    typeof error === "object" &&
    error !== null &&
    Object.hasOwn(error, "refusal") &&
    (error as { readonly refusal: unknown }).refusal === refusal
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
    rule: "SESSAREA-022",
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
      const { voice, conversation: chats } = client
      const codex = world.agent("codex")
      const { conversationId } = await seedConversation(
        client,
        (turn) => codex.queueTurn(turn),
        "codex",
        "a chat somebody talks to",
        abort,
      )

      await assert.rejects(voice.status(), refusedAs("vault_locked"))
      await openVault(client)
      assert.equal((await voice.status()).keySaved, false)
      await assert.rejects(
        voice.startCall(conversationId),
        refusedAs("voice_key_missing"),
      )
      await voice.saveKey("a-key-nobody-knows")
      await assert.rejects(
        voice.startCall(conversationId),
        refusedAs("voice_key_rejected"),
      )
      assert.equal((await voice.saveKey(KEY)).keySaved, true)
      const about: VoiceCall = await voice.startCall(conversationId)
      assert.equal(about.clientSecret, "ek_eval")
      assert.equal(about.grantId, undefined)

      const { rev } = await chats.decisionHelperSettings()
      await chats.setDecisionHelper({
        change: { kind: "set", key: "screen", value: false },
        baseRev: rev,
      })
      const seen = new Set(
        (await chats.read(conversationId)).messages.map((each) => each.executionId),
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
      await chats.submit(chats.prepare(conversationId, "ask about the tokens"))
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
          (await chats.list({})).conversations.find(
            (each) => each.conversationId === conversationId,
          )?.ask,
        (found) => found !== undefined,
        abort,
        "the decision to wait",
      )
      assert.ok(ask)

      const paused = async () =>
        (await chats.decisions(conversationId)).decisions[0]?.autoPickPaused === true
      assert.equal(await paused(), false)
      const call = await voice.startDecisionsCall()
      assert.equal(await paused(), true)
      const grantId = call.grantId
      assert.ok(grantId)
      const brief = realtime.briefs.at(-1)
      assert.ok(brief?.includes(ask.askId))
      assert.ok(brief?.includes(ASK.question))
      const read = await voice.read(grantId, ask.askId, "read_chat", {})
      assert.ok(read.text.length > 0)
      await assert.rejects(
        voice.read(NO_GRANT, ask.askId, "read_chat", {}),
        refusedAs("voice_grant_unknown"),
      )
      await assert.rejects(
        voice.read(grantId, "f".repeat(32), "read_chat", {}),
        refusedAs("decision_not_waiting"),
      )
      assert.ok((await voice.renewCall(grantId)).expiresAt > 0)
      await voice.endCall(grantId)
      assert.equal(await paused(), false)
      await assert.rejects(voice.renewCall(grantId), refusedAs("voice_grant_unknown"))
      assert.equal((await voice.forgetKey()).keySaved, false)
    } finally {
      realtime.close()
    }
  },
)
