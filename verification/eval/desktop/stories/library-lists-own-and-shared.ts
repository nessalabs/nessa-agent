import assert from "node:assert/strict"
import { gateway, mock, person, story, waitFor } from "../../src/index.ts"
import { openChat, runTurn } from "../artifacts.ts"
import { libraryRows } from "../library.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

export default story(
  {
    rule: "LIBRARY-005",
    scenario: "lists-own-and-shared",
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
    const shared = await openChat(owner)
    const kept = await openChat(owner)

    await runTurn(
      owner,
      agent,
      shared,
      "publish the plan",
      [writeFile("outputs/plan.md", "# Plan\n"), publish("outputs/plan.md")],
      "published the plan",
      abort,
    )
    await runTurn(
      owner,
      agent,
      kept,
      "publish the private notes",
      [writeFile("outputs/notes.md", "# Notes\n"), publish("outputs/notes.md")],
      "published the notes",
      abort,
    )
    const own = await waitFor(
      () => libraryRows(owner),
      (read) => read.rows.length === 2 && read.whole,
      abort,
      "the owner's Library to list both artifacts, whole",
    )
    assert.deepEqual(
      own.rows.map((row) => [row.name, row.reach, row.kind]),
      [
        ["notes.md", "own", "document"],
        ["plan.md", "own", "document"],
      ],
      "newest first, both the owner's own",
    )
    assert.deepEqual(
      (await libraryRows(reader)).rows,
      [],
      "nothing of a chat nobody shared is listed",
    )

    const resource = { kind: "conversation" as const, id: shared }
    const subject = { kind: "person" as const, id: people.reader.principalId }
    const granted = await owner.calls.sharing.setShare(
      { resource, subject, access: "read" },
      { requestId: `${shared}-library` },
    )
    assert.equal(granted.applied, true)
    const { rows } = await libraryRows(reader)
    assert.deepEqual(
      rows.map((row) => [row.conversationId, row.name, row.reach, row.publisher]),
      [[shared, "plan.md", "share", "agent"]],
      "the shared chat's artifact is listed as shared, the other chat's is not",
    )
    assert.deepEqual(
      (await libraryRows(reader, { reach: "own" })).rows,
      [],
      "the reach filter keeps only chats reached that way",
    )
    assert.deepEqual(
      (await libraryRows(reader, { query: "PLA" })).rows.map((row) => row.name),
      ["plan.md"],
      "the name query is case folded",
    )

    await owner.calls.sharing.revokeShare(
      { resource, subject, expectedRevision: granted.revision },
      { requestId: `${shared}-library-stop` },
    )
    assert.deepEqual(
      (await libraryRows(reader)).rows,
      [],
      "a stopped share lists nothing on the next page",
    )
  },
)
