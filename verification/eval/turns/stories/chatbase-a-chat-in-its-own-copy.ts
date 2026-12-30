import assert from "node:assert/strict"
import { existsSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story } from "../../src/index.ts"
import { newChat } from "../../src/client-steps.ts"
import {
  chatThatSaysItsFolder,
  projectOf,
  repository,
  type Base,
} from "../chats-with-a-base.ts"

const refused = (code: string) => (error: unknown) => {
  const told = error as { readonly code?: unknown; readonly applied?: unknown }
  assert.deepEqual([told.code, told.applied], [code, "no"])
  return true
}

export default story(
  {
    rule: "CHATBASE-006",
    scenario: "a-chat-works-in-its-own-copy",
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const { folder, remove } = repository(world.id)

    try {
      const projectId = await projectOf(client, folder)
      const whereItWorks = async (base: Base) =>
        (await chatThatSaysItsFolder(client, claude, { projectId, base }, abort)).folder

      await assert.rejects(
        newChat(client, { projectId, base: { branch: "nowhere", ownCopy: true } }),
        refused("branch_not_found"),
      )
      await assert.rejects(
        newChat(client, { projectId, base: { branch: "older", ownCopy: false } }),
        refused("folder_on_other_branch"),
      )
      assert.equal(await whereItWorks({ branch: "main", ownCopy: false }), folder)

      const own = await whereItWorks({ branch: "older", ownCopy: true })
      assert.notEqual(own, folder)
      assert.ok(existsSync(join(own, ".git")))
      assert.equal(readFileSync(join(own, "a.txt"), "utf8"), "first\n")
      assert.equal(readFileSync(join(folder, "a.txt"), "utf8"), "second\n")
    } finally {
      remove()
    }
  },
)
