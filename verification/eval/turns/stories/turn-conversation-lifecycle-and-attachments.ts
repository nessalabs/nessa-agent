import assert from "node:assert/strict"
import { createHash } from "node:crypto"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { replyText, waitForTurn } from "../turns.ts"
import { newChat, preparedMessage } from "../../src/client-steps.ts"

const TINY_PNG = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=",
  "base64",
)

type Line = {
  readonly run: string
  readonly event: string
  readonly by?: string
  readonly details?: { readonly conversation?: string; readonly answer?: string }
}

function events(namespace: string): Line[] {
  return readFileSync(join(namespace, "logs", "runs.log"), "utf8")
    .trimEnd()
    .split("\n")
    .map((line) => JSON.parse(line) as Line)
}

function attachmentEvents(namespace: string): Line[] {
  return events(namespace).filter(({ event }) => event.startsWith("attachment."))
}

export default story(
  {
    rule: "TURN-001",
    scenario: "conversation-lifecycle-and-attachments",
    needs: ["world.local", "agent.mock", "agent.mock.kiro"],
    world: { gateway: gateway.local(), agents: { kiro: mock.kiro() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const { asImageAttachment, permissionTargets } =
      await import("@nessa/client/internal")
    const kiro = world.agent("kiro")
    const { sessionId: conversationId } = await newChat(client, {
      agent: "kiro",
      approvalMode: "ask",
    })

    const digest = `sha256:${createHash("sha256").update(TINY_PNG).digest("hex")}`
    const beginning = await client.sessions.beginAttachmentUpload(
      {
        sessionId: conversationId,
        digest,
        mediaType: "image/png",
        size: TINY_PNG.length,
      },
      { requestId: `eval-attachment-${world.id}` },
    )
    assert.equal(beginning.state, "upload_required")
    assert.ok(beginning.ticket)
    const uploaded = await client.files.upload({
      ticket: beginning.ticket,
      mediaType: "image/png",
      bytes: new Blob([TINY_PNG], { type: "image/png" }),
    })
    const imageReference = asImageAttachment(uploaded)
    assert.ok(imageReference, "uploaded PNG must produce an image attachment reference")

    const reviewTitle = "inspect_attached_image"
    await kiro.queueTurn({
      steps: [
        {
          do: "permission",
          title: reviewTitle,
          kind: "execute",
          rawInput: { command: "echo image-check" },
          allow: [
            { do: "text", chunks: ["Attachment accepted: ", "${prompt.images}"] },
            { do: "end" },
          ],
          deny: [{ do: "text", chunks: ["Attachment denied."] }, { do: "end" }],
        },
      ],
    })

    const prompt = "describe the uploaded image after review"
    const prepared = await preparedMessage(conversationId, prompt, {
      attachments: [imageReference],
    })
    await client.chat.send(prepared)

    const reviewEntry = await waitFor(
      async () =>
        (await client.sessions.get({ sessionId: conversationId })).permissions[0],
      (entry) => entry !== undefined,
      abort,
      "permission review to open on attachment turn",
    )
    assert.ok(reviewEntry)
    const detail = await client.chat.readReview({
      sessionId: conversationId,
      reviewId: reviewEntry.reviewId,
    })
    const allow = detail.options.find((each) => each.effect === "allow")
    assert.ok(allow, "review must offer an allow option")
    const [target] = permissionTargets({
      sessionId: conversationId,
      permissions: [
        {
          reviewId: reviewEntry.reviewId,
          turnId: detail.turnId,
          permissionId: detail.permissionId,
          options: detail.options,
        },
      ],
    })
    assert.ok(target)
    await client.chat.answerReview(target, allow.id)

    const { view, turn } = await waitForTurn(
      client,
      conversationId,
      new Set(),
      prompt,
      abort,
      "attachment turn to complete after allow",
    )
    assert.equal(turn.status, "completed")
    assert.equal(view.permissions.length, 0)
    assert.ok(replyText(turn).includes("Attachment accepted:"))
    assert.ok(replyText(turn).includes(`image/png ${TINY_PNG.length} bytes`))
    assert.equal(turn.attachments.length, 1)

    const toldOfAttachments = await waitFor(
      () => attachmentEvents(world.server.namespace),
      (lines) => lines.some(({ event }) => event === "attachment.stored"),
      abort,
      "the stored attachment to be in the records",
    )
    assert.deepEqual(
      toldOfAttachments.map(({ event, by, details }) => [
        event,
        by,
        details?.conversation,
      ]),
      [
        ["attachment.upload_allowed", "attachments.beginUpload", conversationId],
        ["attachment.stored", "attachment.upload", conversationId],
      ],
    )

    const toldOfTurn = await waitFor(
      () => {
        const all = events(world.server.namespace)
        const run = all.find(({ event }) => event === "ask.answered")?.run
        return all.filter((line) => line.run === run)
      },
      (lines) => lines.some(({ event }) => event === "turn.finished"),
      abort,
      "the answered ask to be in the records of its turn",
    )
    assert.deepEqual(
      toldOfTurn.map(({ event, details }) => [event, details?.answer]),
      [
        ["turn.admitted", undefined],
        ["ask.answered", "allow"],
        ["ask.answer_given", "allow"],
        ["turn.finished", undefined],
      ],
    )

    await world.server.restart()
    const restarted = await people.owner.app()
    const reread = await waitFor(
      async () => {
        const snapshot = await restarted.sessions
          .get({ sessionId: conversationId })
          .catch(() => null)
        return snapshot?.messages.find((each) => each.turnId === turn.turnId)
      },
      (found) => found !== undefined,
      abort,
      "attachment turn to persist across gateway restart",
    )
    assert.equal(reread?.status, "completed")
    assert.equal(reread?.attachments.length, 1)
  },
)
