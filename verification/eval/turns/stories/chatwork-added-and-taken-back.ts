import assert from "node:assert/strict"
import { existsSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story } from "../../src/index.ts"
import { chatThatSaysItsFolder, projectOf, repository } from "../chats-with-a-base.ts"

export default story(
  {
    rule: "CHATWORK-001",
    scenario: "added-through-the-gateway",
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const { folder, remove } = repository(world.id)
    const inProject = (name: string) => join(folder, name)
    let request = 0
    const asked = (sessionId: string) => ({
      sessionId,
      requestId: `work-${(request += 1)}`,
    })

    try {
      const projectId = await projectOf(client, folder)
      const start = (ownCopy: boolean) =>
        chatThatSaysItsFolder(
          client,
          claude,
          { projectId, base: { branch: "main", ownCopy } },
          abort,
        )
      const { sessionId, folder: worktree } = await start(true)
      const stands = async (from: typeof client = client) =>
        (await from.sessions.getWork({ sessionId })).work
      const add = async (from: typeof client = client) => {
        const { outcome, files } = await from.sessions.addWork(asked(sessionId))
        return { outcome, files }
      }
      const undo = async (from: typeof client = client) =>
        (await from.sessions.undoWork(asked(sessionId))).outcome
      const still = { into: "main", combining: false, unsolved: [] }

      assert.deepEqual(await stands(), { ...still, canAdd: false, canUndo: false })
      writeFileSync(join(worktree, "a.txt"), "the chat's\n")
      writeFileSync(join(worktree, "made.txt"), "the chat's\n")
      writeFileSync(inProject("a.txt"), "mine\n")
      assert.deepEqual(await add(), { outcome: "open_edits", files: ["a.txt"] })
      assert.equal(readFileSync(inProject("a.txt"), "utf8"), "mine\n")
      assert.equal(existsSync(inProject("made.txt")), false)

      writeFileSync(inProject("a.txt"), "second\n")
      assert.deepEqual(await stands(), { ...still, canAdd: true, canUndo: false })
      assert.deepEqual(await add(), { outcome: "done", files: [] })
      assert.equal(readFileSync(inProject("made.txt"), "utf8"), "the chat's\n")
      assert.deepEqual(await stands(), { ...still, canAdd: false, canUndo: true })

      await world.server.restart()
      const again = await people.owner.app()
      assert.deepEqual(await stands(again), { ...still, canAdd: false, canUndo: true })
      assert.equal(await undo(again), "done")
      assert.equal(existsSync(inProject("made.txt")), false)
      assert.equal(readFileSync(inProject("a.txt"), "utf8"), "second\n")
      assert.equal(await undo(again), "nothing_to_undo")
      assert.deepEqual(await add(again), { outcome: "done", files: [] })
      assert.equal(readFileSync(inProject("a.txt"), "utf8"), "the chat's\n")
      assert.deepEqual(await add(again), { outcome: "nothing_new", files: [] })
    } finally {
      remove()
    }
  },
)
