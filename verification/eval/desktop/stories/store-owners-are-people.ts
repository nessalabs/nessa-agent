import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import { metadataFile } from "../namespace.ts"
import { channelRows, channelsFile, makeChannel, ownerRows } from "../stores.ts"
import { newChat } from "../../src/client-steps.ts"

export default story(
  {
    rule: "GWSTART-003",
    scenario: "chats-keyed-by-owner",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people }) => {
    const owner = await people.owner.client()
    const { organizationId } = await owner.calls.connection.get()
    const expected = {
      organization_id: organizationId,
      owner_kind: "person",
      owner_id: owner.productSession.principalId,
    }
    for (let index = 0; index < 3; index += 1)
      await newChat(owner, { conversationId: randomUUID(), agent: "codex" })
    assert.deepEqual(
      ownerRows(metadataFile(world.server.directory), "conversations"),
      [expected],
      "every chat a person makes is owned by that person in their organization",
    )
    const requestId = randomUUID()
    await makeChannel(owner, requestId)
    const channels = channelsFile(world.server.directory)
    assert.equal(
      channelRows(channels, requestId),
      1,
      "the gateway holds the channel it made",
    )
    assert.deepEqual(
      ownerRows(channels, "channels"),
      [expected],
      "every channel a person makes is owned by that person in their organization",
    )
  },
)
