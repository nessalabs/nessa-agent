import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import { metadataFile } from "../namespace.ts"
import { channelRows, channelsFile, makeChannel, ownerRows } from "../stores.ts"

const OWNER_KINDS = new Set(["person", "group"])

export default story(
  {
    rule: "GWSTART-003",
    scenario: "chats-keyed-by-owner",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people }) => {
    const owner = await people.owner.client()
    for (let index = 0; index < 3; index += 1)
      await owner.conversation.create({ conversationId: randomUUID(), agent: "codex" })
    const path = metadataFile(world.server.directory)
    const owners = ownerRows(path, "conversations")
    assert.ok(owners.length > 0, "the gateway holds the chats it made")
    for (const row of owners)
      assert.ok(
        OWNER_KINDS.has(row.owner_kind) && row.organization_id && row.owner_id,
        `a chat is owned by ${JSON.stringify(row)}`,
      )
    const requestId = randomUUID()
    await makeChannel(owner, requestId)
    const channels = channelsFile(world.server.directory)
    assert.equal(
      channelRows(channels, requestId),
      1,
      "the gateway holds the channel it made",
    )
    for (const row of ownerRows(channels, "channels"))
      assert.ok(
        OWNER_KINDS.has(row.owner_kind) && row.organization_id && row.owner_id,
        `a channel is owned by ${JSON.stringify(row)}`,
      )
  },
)
