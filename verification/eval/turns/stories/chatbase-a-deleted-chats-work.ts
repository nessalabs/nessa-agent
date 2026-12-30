import assert from "node:assert/strict"
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatThatSaysItsFolder, projectOf, repository } from "../chats-with-a-base.ts"

export default story(
  {
    rule: "CHATBASE-008",
    scenario: "a-deleted-chats-work-is-still-there",
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const { folder, remove } = repository(world.id)
    const records = join(world.server.namespace, "own-copies", "records")
    const named = (place: string) =>
      existsSync(place) ? readdirSync(place).filter((name) => name.endsWith(".json")) : []
    const known = () => ({
      ofChats: named(records),
      kept: named(join(records, "kept")),
    })

    try {
      const projectId = await projectOf(client, folder)
      const base = { branch: "main", ownCopy: true }
      const start = () =>
        chatThatSaysItsFolder(client, claude, { projectId, base }, abort)
      const nothingNew = await start()
      const withWork = await start()
      writeFileSync(join(withWork.folder, "a.txt"), "not committed\n")
      const kept = { ofChats: [], kept: [`${withWork.sessionId}.json`] }

      await client.sessions.delete({ sessionId: withWork.sessionId })
      await waitFor(known, ({ kept }) => kept.length > 0, abort, "the work to be kept")
      const ofTheOther = [`${nothingNew.sessionId}.json`]
      await waitFor(
        known,
        ({ ofChats }) => ofChats.length === 1,
        abort,
        "the deleted chat to have no copy",
      )
      assert.deepEqual(known(), { ...kept, ofChats: ofTheOther })

      await world.server.restart()
      const again = await people.owner.app()
      await again.sessions.delete({ sessionId: nothingNew.sessionId })
      await waitFor(
        known,
        ({ ofChats }) => ofChats.length === 0,
        abort,
        "both copies to be looked at after the restart",
      )
      assert.equal(existsSync(nothingNew.folder), false)
      assert.deepEqual(known(), kept)
      assert.equal(
        readFileSync(join(withWork.folder, "a.txt"), "utf8"),
        "not committed\n",
      )
    } finally {
      remove()
    }
  },
)
