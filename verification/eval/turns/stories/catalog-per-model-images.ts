import assert from "node:assert/strict"
import { createHash } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import { replyText, waitForTurn } from "../turns.ts"

const TINY_PNG = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=",
  "base64",
)

export default story(
  {
    rule: "CATALOG-010",
    scenario: "per-model-images",
    needs: ["world.local", "agent.mock"],
    world: {
      gateway: gateway.local(),
      agents: { claude: mock.claude(), opencode: mock.opencode() },
    },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const listed = await client.agents.list()
    const opencode = listed.agents.find((agent) => agent.agent === "opencode")
    assert.ok(opencode, "OpenCode is configured beside Claude")
    assert.ok(
      opencode.models.every((model) => !model.imageInput),
      "no OpenCode model takes images",
    )
    const digest = `sha256:${createHash("sha256").update(TINY_PNG).digest("hex")}`
    const begin = (conversationId: string) =>
      client.attachments.begin(
        conversationId,
        { digest, mimeType: "image/png", size: TINY_PNG.length },
        { requestId: `eval-per-model-${world.id}-${conversationId}` },
      )

    const claude = await client.conversation.create({
      agent: "claude",
      approvalMode: "ask",
    })
    assert.equal(
      (await client.conversation.read(claude.conversationId)).capabilities.imageInput,
      true,
    )
    const beginning = await begin(claude.conversationId)
    assert.equal(beginning.state, "upload_required")
    const uploaded = await client.attachments.upload(beginning.ticket, {
      mimeType: "image/png",
      bytes: new Blob([TINY_PNG], { type: "image/png" }),
    })
    assert.equal(uploaded.mimeType, "image/png", "the Claude chat keeps the image")
    await world.agent("claude").queueTurn({
      steps: [{ do: "text", chunks: ["Seen: ", "${prompt.images}"] }, { do: "end" }],
    })
    const prompt = "look at this"
    await client.conversation.submit(
      client.conversation.prepare(claude.conversationId, prompt, [
        { digest: uploaded.digest, mimeType: "image/png", size: uploaded.size },
      ]),
    )
    const { turn } = await waitForTurn(
      client,
      claude.conversationId,
      new Set(),
      prompt,
      abort,
      "the Claude chat's image turn",
    )
    assert.equal(turn.status, "completed")
    assert.ok(replyText(turn).includes(`image/png ${TINY_PNG.length} bytes`))

    const imageless = await client.conversation.create({
      agent: "opencode",
      approvalMode: "ask",
    })
    assert.equal(
      (await client.conversation.read(imageless.conversationId)).capabilities.imageInput,
      false,
    )
    await assert.rejects(begin(imageless.conversationId), {
      code: "begin_refused",
      refusal: "image_input_unsupported",
    })
  },
)
