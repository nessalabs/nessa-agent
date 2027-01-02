import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { chatThatSaysItsFolder, projectOf, repository } from "../chats-with-a-base.ts"
import { filesOf, keptTurns, turnWith } from "../turns-that-write.ts"

export default story(
  {
    rule: "TURNKEEP-003",
    scenario: "the-agent-uses-git-itself",
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const { folder, gitIn, remove } = repository(world.id)
    try {
      const projectId = await projectOf(client, folder)
      const { sessionId, folder: own } = await chatThatSaysItsFolder(
        client,
        claude,
        { projectId, base: { branch: "main", ownCopy: true } },
        abort,
      )
      const git = (...args: readonly string[]) => gitIn(own, ...args)
      const script = [
        "set -e",
        "echo made > made.txt",
        "git add -A",
        "git -c user.name=e -c user.email=e@example.com commit -qm made",
        "git checkout -qb elsewhere",
        "git mv a.txt moved.txt",
        "git gc -q --prune=now",
        "echo staged > staged.txt",
        "git add staged.txt",
      ].join("\n")
      const turnId = await turnWith(
        client,
        claude,
        sessionId,
        [{ do: "run", title: "Use Git", script }],
        abort,
      )
      const before = git("status", "--porcelain=v2", "--branch")
      const kept = (await keptTurns(client, sessionId, abort)).at(-1)
      assert.deepEqual(
        [kept?.turnId, kept?.state, kept?.changed?.files],
        [turnId, "kept", 3],
      )
      assert.equal(git("status", "--porcelain=v2", "--branch"), before)
      assert.match(before, /branch.head elsewhere/)
      assert.match(before, /staged.txt/)
      assert.equal(git("stash", "list"), "")
      assert.doesNotMatch(git("branch", "--all"), /nessa\/turns/)
      const change = await filesOf(client, sessionId, turnId)
      assert.deepEqual(change.items?.map(({ path }) => path).sort(), [
        "made.txt",
        "moved.txt",
        "staged.txt",
      ])
    } finally {
      remove()
    }
  },
)
