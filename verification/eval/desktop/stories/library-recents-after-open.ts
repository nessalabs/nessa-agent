import assert from "node:assert/strict"
import { gateway, mock, person, story, waitFor } from "../../src/index.ts"
import { openChat, runTurn } from "../artifacts.ts"
import { libraryRows } from "../library.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

export default story(
  {
    rule: "LIBRARY-008",
    scenario: "recents-after-open",
    needs: ["world.local", "people.many", "agent.mock", "artifact.library"],
    world: {
      gateway: gateway.local(),
      people: { owner: person({ role: "owner" }), reader: person() },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.client()
    const reader = await people.reader.client()
    const agent = world.agent("codex")
    const chat = await openChat(owner)
    await runTurn(
      owner,
      agent,
      chat,
      "publish the plan",
      [writeFile("outputs/plan.md", "# Plan\n"), publish("outputs/plan.md")],
      "published the plan",
      abort,
    )
    await runTurn(
      owner,
      agent,
      chat,
      "publish the notes",
      [writeFile("outputs/notes.md", "# Notes\n"), publish("outputs/notes.md")],
      "published the notes",
      abort,
    )
    const listed = await waitFor(
      () => libraryRows(owner, { sort: "recent" }),
      (read) => read.rows.length === 2 && read.whole,
      abort,
      "both artifacts listed",
    )
    assert.deepEqual(
      listed.rows.map((row) => [row.name, row.openedAt]),
      [
        ["notes.md", undefined],
        ["plan.md", undefined],
      ],
      "before any open, Recents is by when each was published",
    )
    const plan = listed.rows[1]
    assert.ok(plan)

    const before = world.clock.wallNow()
    assert.deepEqual(
      await owner.calls.artifacts.markOpened({
        conversationId: chat,
        artifactId: plan.artifactId,
      }),
      { marked: true },
    )
    const opened = (await libraryRows(owner, { sort: "recent" })).rows
    assert.deepEqual(
      opened.map((row) => row.name),
      ["plan.md", "notes.md"],
      "the opened artifact comes first",
    )
    assert.ok((opened[0]?.openedAt ?? 0) >= before, "it says when the owner opened it")
    assert.deepEqual(
      await owner.calls.artifacts.markOpened({
        conversationId: chat,
        artifactId: plan.artifactId,
      }),
      { marked: false },
      "a second open at once writes nothing",
    )
    assert.deepEqual(
      (await libraryRows(owner)).rows.map((row) => row.name),
      ["notes.md", "plan.md"],
      "the newest order is not moved by an open",
    )

    await assert.rejects(
      reader.calls.artifacts.markOpened({
        conversationId: chat,
        artifactId: plan.artifactId,
      }),
      (error: unknown) => /not_found/.test(String(error)),
      "a person who may not read the chat marks nothing, told the chat is not found",
    )
    const resource = { kind: "conversation" as const, id: chat }
    const subject = { kind: "person" as const, id: people.reader.principalId }
    const granted = await owner.calls.sharing.setShare(
      { resource, subject, access: "read" },
      { requestId: `${chat}-recents` },
    )
    assert.deepEqual(
      (await libraryRows(reader, { sort: "recent" })).rows.map((row) => [
        row.name,
        row.openedAt,
      ]),
      [
        ["notes.md", undefined],
        ["plan.md", undefined],
      ],
      "the owner's open neither orders nor shows in the reader's Recents",
    )
    assert.deepEqual(
      await reader.calls.artifacts.markOpened({
        conversationId: chat,
        artifactId: plan.artifactId,
      }),
      { marked: true },
    )
    assert.deepEqual(
      (await libraryRows(reader, { sort: "recent" })).rows.map((row) => [
        row.name,
        row.openedAt !== undefined,
      ]),
      [
        ["plan.md", true],
        ["notes.md", false],
      ],
      "the reader's own open moves plan.md first in the reader's Recents",
    )
    await owner.calls.sharing.revokeShare(
      { resource, subject, expectedRevision: granted.revision },
      { requestId: `${chat}-recents-stop` },
    )
    assert.deepEqual(
      (await libraryRows(reader, { sort: "recent" })).rows,
      [],
      "after the revoke the reader sees neither the rows nor the mark",
    )
  },
)
