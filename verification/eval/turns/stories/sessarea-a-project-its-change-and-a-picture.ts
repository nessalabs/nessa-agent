import assert from "node:assert/strict"
import { createHash } from "node:crypto"
import { mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import type { ChangeGuide } from "@nessa/client/internal"
import { gateway, mock, story } from "../../src/index.ts"
import { newChat, preparedMessage } from "../../src/client-steps.ts"
import { systemProcesses } from "../../src/process.ts"
import { replyText, waitForTurn } from "../turns.ts"

const PICTURE = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=",
  "base64",
)
const PIECE = 30

const READS = {
  actors: [
    { id: "app", label: "App" },
    { id: "file", label: "a.txt" },
  ],
  steps: [{ from: "app", to: "file", label: "reads" }],
}

const GUIDE: ChangeGuide = {
  overview: {
    title: "One more line",
    summary: "a.txt grows.",
    points: ["a.txt grows", "one line is new", "nothing else moves"],
    flow: { before: READS, after: READS },
  },
  parts: [
    {
      title: "The line",
      body: "a.txt gains a line.",
      files: [{ path: "a.txt", lines: { start: 1, end: 2 } }],
    },
  ],
}

const sha256 = (bytes: Uint8Array) =>
  `sha256:${createHash("sha256").update(bytes).digest("hex")}`

const refused = (code: string, applied: string) => (error: unknown) => {
  const told = error as { readonly code?: unknown; readonly applied?: unknown }
  assert.deepEqual([told.code, told.applied], [code, applied])
  return true
}

export default story(
  {
    rule: "SESSAREA-070",
    scenario: "a-project-its-change-and-a-picture",
    needs: ["world.local", "agent.mock", "agent.mock.claude", "agent.mock.kiro"],
    world: {
      gateway: gateway.local(),
      agents: { claude: mock.claude(), kiro: mock.kiro() },
    },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const { projects, sessions } = client.calls
    const kiro = world.agent("kiro")
    const processes = systemProcesses()
    const folder = mkdtempSync(join(tmpdir(), "nessa-eval-project-"))
    const git = (...args: readonly string[]) => {
      const ran = processes.run(
        "git",
        ["-C", folder, "-c", "init.defaultBranch=main", ...args],
        {
          PATH: process.env.PATH ?? "",
          HOME: folder,
          GIT_AUTHOR_NAME: "eval",
          GIT_AUTHOR_EMAIL: "eval@example.com",
          GIT_COMMITTER_NAME: "eval",
          GIT_COMMITTER_EMAIL: "eval@example.com",
        },
        `eval-git-${world.id}`,
      )
      assert.equal(ran.status, 0, `git ${args.join(" ")}: ${ran.stderr}`)
    }

    try {
      git("init", "-q")
      writeFileSync(join(folder, "a.txt"), "one\n")
      writeFileSync(join(folder, "icon.png"), PICTURE)
      git("add", ".")
      git("commit", "-qm", "base")
      writeFileSync(join(folder, "a.txt"), "one\ntwo\n")

      const { agents } = await client.calls.agents.list()
      const modelOf = (agent: string) => {
        const model = agents.find((each) => each.agent === agent)?.defaultModel
        assert.ok(model, `the gateway offers ${agent} with a model`)
        return model
      }
      const asked = {
        name: "Project eval",
        folder,
        agent: "claude",
        model: modelOf("claude"),
        coordinator: false,
      }
      const once = { requestId: `eval-project-${world.id}` }
      const { channel } = await projects.create(asked, once)
      const { channelId } = channel
      assert.equal((await projects.create(asked, once)).channel.channelId, channelId)
      await assert.rejects(
        projects.create({ ...asked, name: "Another" }, once),
        refused("channel_request_conflict", "no"),
      )

      const model = modelOf("kiro")
      const set = await projects.setDefaults({ channelId, agent: "kiro", model })
      assert.deepEqual([set.channel.agent, set.channel.model], ["kiro", model])
      const on = await projects.setCoordinator({ channelId, on: true })
      assert.equal(on.channel.coordinatorOn, true)
      const home = { channelId, expectedVersion: channel.place.version, home: null }
      assert.equal((await projects.setHome(home)).channel.place.homeBox, null)
      const listed = (await projects.list({})).channels
      assert.equal(listed[0]?.channelId, "default")
      assert.equal(listed.find((each) => each.channelId === channelId)?.agent, "kiro")

      const { icon } = await projects.getIcon({ channelId })
      assert.equal(icon?.mediaType, "image/png")
      assert.deepEqual(Buffer.from(icon.data, "base64"), PICTURE)

      const { pack } = await projects.packFolder({ channelId })
      let packed = Buffer.alloc(0)
      while (packed.length < pack.size) {
        const at = { channelId, digest: pack.digest, offset: packed.length }
        const { data } = await projects.readFolderPack(at)
        assert.ok(data, "a pack has bytes until its size")
        packed = Buffer.concat([packed, Buffer.from(data, "base64")])
      }
      assert.equal(sha256(packed), pack.digest)
      const { channel: twin } = await projects.create({
        ...asked,
        name: "Twin eval",
        folder: undefined,
        twinOf: { gateway: "gw_eval", channel: channelId },
      })
      const seeded = await projects.writeFolderPack({
        channelId: twin.channelId,
        digest: pack.digest,
        size: pack.size,
        offset: 0,
        data: packed.toString("base64"),
      })
      assert.deepEqual(seeded, { received: pack.size, seeded: true })

      const { conversationId } = await newChat(client, { agent: "kiro", channelId })
      const change = await sessions.listChanges({ conversationId })
      assert.equal(change.state, "ready")
      const { version } = change
      assert.ok(version)
      assert.deepEqual(
        change.files?.map((file) => [file.path, file.status]),
        [["a.txt", "modified"]],
      )
      const side = await sessions.readChangeFile({
        conversationId,
        version,
        path: "a.txt",
        side: "new",
        oldBlob: change.files?.[0]?.oldBlob ?? null,
        newBlob: change.files?.[0]?.newBlob ?? null,
        offset: 0,
        maxBytes: 100,
      })
      assert.equal(Buffer.from(side.data ?? "", "base64").toString(), "one\ntwo\n")
      await sessions.setChangeGuide({ conversationId, version, guide: GUIDE })
      const kept = await sessions.getChangeGuide({ conversationId })
      assert.deepEqual([kept.version, kept.guide], [version, GUIDE])
      writeFileSync(join(folder, "a.txt"), "one\ntwo\nthree\n")
      await assert.rejects(
        sessions.setChangeGuide({ conversationId, version, guide: GUIDE }),
        refused("guide_stale", "no"),
      )

      const file = {
        conversationId,
        digest: sha256(PICTURE),
        mimeType: "image/png",
        size: PICTURE.length,
      }
      const begin = async () => {
        const begun = await sessions.beginAttachmentUpload(file)
        assert.equal(begun.state, "upload_required")
        assert.ok(begun.ticket)
        return begun.ticket
      }
      const pieceAt = (ticket: string, offset: number) => ({
        ticket,
        offset,
        data: PICTURE.subarray(offset, offset + PIECE).toString("base64"),
        last: offset + PIECE >= PICTURE.length,
      })
      const broken = await begin()
      await sessions.writeAttachmentUpload(pieceAt(broken, 0))
      await assert.rejects(
        sessions.writeAttachmentUpload(pieceAt(broken, 2 * PIECE)),
        refused("upload_failed", "unknown"),
      )
      await assert.rejects(
        sessions.writeAttachmentUpload(pieceAt(broken, PIECE)),
        refused("upload_failed", "unknown"),
      )

      const ticket = await begin()
      const other = await people.owner.app()
      let stored
      for (let offset = 0; offset < PICTURE.length; offset += PIECE) {
        const by = (offset / PIECE) % 2 === 0 ? client : other
        stored = await by.calls.sessions.writeAttachmentUpload(pieceAt(ticket, offset))
        assert.equal(stored.received, Math.min(offset + PIECE, PICTURE.length))
      }
      assert.equal(stored?.digest, file.digest)
      assert.equal((await sessions.beginAttachmentUpload(file)).state, "stored")

      const { asImageAttachment } = await import("@nessa/client/internal")
      const { digest, mimeType, size } = file
      const picture = asImageAttachment({ digest, mimeType, size })
      assert.ok(picture)
      await kiro.queueTurn({
        steps: [{ do: "text", chunks: ["Seen: ", "${prompt.images}"] }, { do: "end" }],
      })
      const text = "look at the picture"
      await client.chat.send(
        await preparedMessage(conversationId, text, { attachments: [picture] }),
      )
      const { turn } = await waitForTurn(
        client,
        conversationId,
        new Set(),
        text,
        abort,
        "the turn with the picture",
      )
      assert.equal(turn.status, "completed")
      assert.ok(replyText(turn).includes(`image/png ${PICTURE.length} bytes`))
    } finally {
      rmSync(folder, { recursive: true, force: true })
    }
  },
)
