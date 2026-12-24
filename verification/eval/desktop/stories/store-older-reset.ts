import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { existsSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story } from "../../src/index.ts"
import { metadataFile } from "../namespace.ts"
import {
  CURRENT_METADATA,
  channelRows,
  channelsFile,
  conversationRows,
  issueRows,
  issuesFile,
  leftInFolder,
  makeChannel,
  schemaVersion,
  markRecords,
  markedRecords,
  sessionRecords,
  writeAtVersion,
} from "../stores.ts"
import { newChat } from "../../src/client-steps.ts"

export default story(
  {
    rule: "GWSTART-002",
    scenario: "older-store-reset",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people }) => {
    const directory = world.server.directory
    const before = randomUUID()
    await makeChannel(await people.owner.client(), before)
    await world.faults.kill("gateway", "SIGTERM")
    const path = writeAtVersion(directory, "older", CURRENT_METADATA - 1)
    assert.ok(existsSync(sessionRecords(directory)), "the gateway kept session records")
    markRecords(sessionRecords(directory))
    const stray = leftInFolder(directory, "older-store.sqlite3")
    await world.server.restart()
    assert.equal(
      schemaVersion(path),
      CURRENT_METADATA,
      "the folder starts again at this build's version",
    )
    assert.equal(
      conversationRows(path),
      0,
      "an older build's chats are not carried forward",
    )
    assert.equal(
      markedRecords(sessionRecords(directory)),
      false,
      "an older build's session records go with its metadata",
    )
    assert.equal(existsSync(stray), false, "every file in the older folder goes")
    assert.equal(
      existsSync(join(path, "..", "..", "conversations.reset")),
      false,
      "nothing is left moved aside",
    )
    assert.equal(
      channelRows(channelsFile(directory), before),
      0,
      "an older build's channels are not carried forward",
    )
    const owner = await people.owner.client()
    assert.deepEqual((await owner.calls.sessions.list()).conversations, [])
    const conversationId = randomUUID()
    await newChat(owner, { conversationId, agent: "codex" })
    assert.equal(
      conversationRows(metadataFile(directory)),
      1,
      "a chat made after the reset is written in the new folder",
    )
    assert.equal(
      (await owner.calls.sessions.get({ conversationId })).conversationId,
      conversationId,
      "a chat made after the reset reads back",
    )
    const title = `after the reset ${randomUUID()}`
    await owner.calls.issues.create({ projectId: "default", title })
    assert.equal(
      issueRows(issuesFile(directory), title),
      1,
      "an issue made after the reset is written in the new folder",
    )
    const after = randomUUID()
    await makeChannel(owner, after)
    assert.equal(
      channelRows(channelsFile(directory), after),
      1,
      "a channel made after the reset is written in the new folder",
    )
  },
)
