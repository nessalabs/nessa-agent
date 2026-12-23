import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type { PersonClient } from "../../src/api.ts"
import { story } from "../../src/index.ts"
import { AGENT, appWorld, installedApp } from "../apps.ts"
import { refusal, settled } from "../conversations.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

export default story(
  {
    rule: "APPCRED-002",
    scenario: "apps-isolated",
    needs: ["world.local", "agent.mock", "records.read"],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.client()
    const first = await installedApp(world, owner, "first")
    try {
      const lister = await installedApp(world, owner, "lister", ["chats.read"])
      try {
        await isolated(first.app, lister.app, abort)
      } finally {
        lister.app.close()
      }
    } finally {
      first.app.close()
    }
  },
)

async function isolated(first: PersonClient, lister: PersonClient, abort: AbortSignal) {
  const own = randomUUID()
  await newChat(first, { conversationId: own, agent: AGENT })
  await sendText(first, own, "the first app's turn")
  assert.equal(await settled(first, own, "the first app's turn", abort), "completed")
  assert.ok(
    (await first.calls.sessions.list()).conversations.some(
      (row) => row.conversationId === own,
    ),
    "the first app lists its own chat",
  )
  assert.equal(
    await refusal(newChat(lister, { conversationId: randomUUID() })),
    "forbidden",
    "a list-only app cannot create",
  )
  assert.ok(
    !(await lister.calls.sessions.list()).conversations.some(
      (row) => row.conversationId === own,
    ),
    "one app does not list another app's chat",
  )
}
