import assert from "node:assert/strict"
import {
  existsSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { gateway, mock, story } from "../../src/index.ts"
import { newChat, preparedMessage } from "../../src/client-steps.ts"
import { systemProcesses } from "../../src/process.ts"
import { replyText, waitForTurn } from "../turns.ts"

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
    const processes = systemProcesses()
    const folder = realpathSync(mkdtempSync(join(tmpdir(), "nessa-eval-base-")))
    const git = (...args: readonly string[]) => {
      const ran = processes.run(
        "git",
        ["-C", folder, "-c", "init.defaultBranch=main", ...args],
        {
          PATH: process.env.PATH ?? "",
          HOME: folder,
          GIT_AUTHOR_NAME: "eval",
          GIT_AUTHOR_EMAIL: "eval@example.com",
          GIT_COMMITTER_NAME: "eval",
          GIT_COMMITTER_EMAIL: "eval@example.com",
        },
        `eval-git-${world.id}`,
      )
      assert.equal(ran.status, 0, `git ${args.join(" ")}: ${ran.stderr}`)
    }

    try {
      git("init", "-q")
      writeFileSync(join(folder, "a.txt"), "first\n")
      git("add", ".")
      git("commit", "-qm", "first")
      git("branch", "older")
      writeFileSync(join(folder, "a.txt"), "second\n")
      git("commit", "-qam", "second")

      const { items: agents } = await client.agents.list()
      const model = agents.find((each) => each.agent === "claude")?.defaultModel
      assert.ok(model, "the gateway offers claude with a model")
      const { project } = await client.projects.create({
        name: "Base eval",
        folder,
        agent: "claude",
        model,
        coordinator: false,
      })
      const { projectId } = project
      const whereItWorks = async (base: { branch: string; ownCopy: boolean }) => {
        const { sessionId } = await newChat(client, { projectId, base })
        await claude.queueTurn({
          steps: [{ do: "text", chunks: ["cwd=${session.cwd}"] }, { do: "end" }],
        })
        const text = "where are you?"
        await client.chat.send(await preparedMessage(sessionId, text))
        const { turn } = await waitForTurn(
          client,
          sessionId,
          new Set(),
          text,
          abort,
          "the turn that says its folder",
        )
        assert.equal(turn.status, "completed")
        const said = /cwd=(\S+)/.exec(replyText(turn))?.[1]
        assert.ok(said, "the agent says its folder")
        return said
      }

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
      rmSync(folder, { recursive: true, force: true })
    }
  },
)
