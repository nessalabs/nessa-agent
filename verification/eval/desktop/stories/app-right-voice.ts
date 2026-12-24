import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { writeFileSync } from "node:fs"
import { createServer } from "node:http"
import type { AddressInfo } from "node:net"
import { join } from "node:path"
import { story } from "../../src/index.ts"
import { AGENT, appWorld, installedApp } from "../apps.ts"
import { openVault } from "../compute.ts"
import { refusal } from "../conversations.ts"

const KEY = "sk-eval-voice-key"

export default story(
  {
    rule: "APPRIGHT-018",
    scenario: "plugin-starts-call",
    needs: ["world.local", "agent.mock"],
    world: appWorld(),
  },
  async ({ world, people }) => {
    const minted: (string | undefined)[] = []
    const provider = createServer((request, response) => {
      minted.push(request.headers.authorization)
      request.resume()
      response.setHeader("content-type", "application/json")
      response.end(JSON.stringify({ value: "ek_eval", expires_at: 4_000_000_000 }))
    })
    await new Promise<void>((done) => provider.listen(0, "127.0.0.1", done))
    try {
      const { port } = provider.address() as AddressInfo
      const file = join(world.server.directory, "voice-provider.json")
      writeFileSync(
        file,
        JSON.stringify({
          apiBase: `http://127.0.0.1:${port}`,
          transport: "scripted",
          callUrl: `ws://127.0.0.1:${port}/call`,
        }),
      )
      await world.server.restart({ env: { NESSA_VOICE_REALTIME: file } })
      const owner = await people.owner.app()
      await openVault(owner)
      await owner.voice.setKey({ key: KEY })
      const id = randomUUID()
      await owner.sessions.create({ conversationId: id, agent: AGENT })

      const { app: seer } = await installedApp(world, owner, "seer", [
        "voice.read.everywhere",
      ])
      const { app: chatless } = await installedApp(world, owner, "chatless", [
        "voice.change.everywhere",
      ])
      const { app: talker } = await installedApp(world, owner, "talker", [
        "voice.change.everywhere",
        "chats.change",
      ])
      const { app: caller } = await installedApp(world, owner, "caller", [
        "voice.change.everywhere",
        "chats.change.everywhere",
      ])
      try {
        assert.equal((await seer.voice.getStatus()).keySaved, true)
        assert.equal(
          await refusal(seer.voice.startCall({ conversationId: id })),
          "forbidden",
        )
        assert.equal(
          await refusal(chatless.voice.startCall({ conversationId: id })),
          "forbidden",
          "a call needs a right to change chats",
        )
        const mine = randomUUID()
        await talker.sessions.create({ conversationId: mine, agent: AGENT })
        assert.equal(
          await refusal(talker.voice.startCall({ conversationId: id })),
          "conversation_not_found",
          "a call needs the chat it is about",
        )
        assert.equal(
          await refusal(caller.voice.startCall({ place: "decisions" })),
          "forbidden",
        )
        assert.equal(await refusal(caller.voice.deleteKey()), "forbidden")
        assert.deepEqual(minted, [])

        const call = await caller.voice.startCall({ conversationId: id })
        assert.equal(call.clientSecret, "ek_eval")
        assert.ok(!JSON.stringify(call).includes(KEY))
        assert.equal(
          (await talker.voice.startCall({ conversationId: mine })).clientSecret,
          "ek_eval",
        )
        assert.deepEqual(minted, [`Bearer ${KEY}`, `Bearer ${KEY}`])
      } finally {
        seer.close()
        chatless.close()
        talker.close()
        caller.close()
      }
    } finally {
      provider.close()
    }
  },
)
