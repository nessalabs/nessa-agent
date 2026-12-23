import assert from "node:assert/strict"
import { createHash } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import { replyText, waitForTurn } from "../turns.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const TINY_PNG = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=",
  "base64",
)

const PNG_4096_BY_64 = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAEAAAAABAAQAAAACyXo8YAAAAN0lEQVR4nO3BMQEAAADCoPVPbQhfoAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAACA1wCAQAABxsP2LwAAAABJRU5ErkJggg==",
  "base64",
)

export default story(
  {
    rule: "CATALOG-010",
    scenario: "per-model-images",
    needs: ["world.local", "agent.mock"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex(), claude: mock.claude(), opencode: mock.opencode() },
    },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const listed = await client.calls.agents.list()
    const opencode = listed.agents.find((agent) => agent.agent === "opencode")
    assert.ok(opencode, "OpenCode is configured beside Claude")
    assert.ok(
      opencode.models.every((model) => !model.imageInput),
      "no OpenCode model takes images",
    )
    const begin = (conversationId: string, bytes = TINY_PNG) =>
      client.calls.sessions.beginAttachmentUpload(
        {
          conversationId,
          digest: "sha256:" + createHash("sha256").update(bytes).digest("hex"),
          mimeType: "image/png",
          size: bytes.length,
        },
        { requestId: `eval-per-model-${world.id}-${conversationId}` },
      )

    for (const [agent, model] of [
      ["claude", "claude-sonnet-5"],
      ["codex", "gpt-6-astra"],
    ] as const) {
      assert.equal(
        listed.agents
          .find((a) => a.agent === agent)
          ?.models.find((m) => m.modelId === model)?.imageInput,
        true,
        model,
      )
      const chat = await newChat(client, {
        agent,
        model,
        approvalMode: "ask",
      })
      assert.equal(
        (await client.calls.sessions.get({ conversationId: chat.conversationId }))
          .capabilities.imageInput,
        true,
      )
      const original = agent === "codex" ? PNG_4096_BY_64 : TINY_PNG
      const beginning = await begin(chat.conversationId, original)
      assert.equal(beginning.state, "upload_required")
      assert.ok(beginning.ticket)
      const uploaded = await client.files.upload({
        ticket: beginning.ticket,
        mimeType: "image/png",
        bytes: new Blob([original], { type: "image/png" }),
      })
      assert.equal(uploaded.mimeType, "image/png", model)
      await world.agent(agent).queueTurn({
        steps: [{ do: "text", chunks: ["Seen: ", "${prompt.images}"] }, { do: "end" }],
      })
      const prompt = "look at this"
      await sendText(client, chat.conversationId, prompt, {
        attachments: [
          { digest: uploaded.digest, mimeType: "image/png", size: uploaded.size },
        ],
      })
      const { turn } = await waitForTurn(
        client,
        chat.conversationId,
        new Set(),
        prompt,
        abort,
        model,
      )
      assert.equal(turn.status, "completed")
      assert.ok(replyText(turn).includes(`image/png ${uploaded.size} bytes`))
      if (agent === "codex") {
        const image = await client.calls.sessions.readAttachment({
          conversationId: chat.conversationId,
          attachmentId: uploaded.digest,
        })
        const png = Buffer.from(image.data, "base64")
        assert.equal(png.readUInt32BE(16), 2048)
        assert.equal(png.readUInt32BE(20), 32)
      } else {
        assert.equal(uploaded.size, TINY_PNG.length)
      }
    }
    const imageless = await newChat(client, {
      agent: "opencode",
      approvalMode: "ask",
    })
    assert.equal(
      (await client.calls.sessions.get({ conversationId: imageless.conversationId }))
        .capabilities.imageInput,
      false,
    )
    await assert.rejects(begin(imageless.conversationId), {
      name: "Refusal",
      code: "image_input_unsupported",
    })
  },
)
