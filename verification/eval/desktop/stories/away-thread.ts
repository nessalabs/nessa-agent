import assert from "node:assert/strict"
import { existsSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { AWAY_WORK, TOLD, agentTool, withOtherMachines } from "../away-threads.ts"

const REPORT = "The work is done on another machine."

export default story(
  {
    rule: "AWAY-015",
    scenario: "a-thread-on-a-new-machine",
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex(), claude: mock.claude() },
    },
  },
  (context) =>
    withOtherMachines(context, async ({ ask, claude, client, cloud, git, project }) => {
      const { abort } = context
      writeFileSync(join(project, ".git/info/exclude"), ".env\n")
      writeFileSync(join(project, ".env"), "FROM=the project\n")
      const [unknown] = await ask("start a thread on a machine nobody knows", [
        agentTool("create_thread", "lost", { ...AWAY_WORK, where: "nowhere" }),
        { do: "text", chunks: [TOLD, "${lost.error}"] },
      ])
      assert.match(unknown, /^place_refused/)
      assert.deepEqual(cloud.machines(), [])

      await client.agents.setAwayKey({
        agent: "claude",
        key: "sk-ant-made-up-0123456789-abcdef-0",
      })

      await claude.queueTurn({
        steps: [
          { do: "write", path: "made.txt", text: "made there" },
          {
            do: "run",
            title: "Read the settings",
            script: "cat .env; echo FROM=the other machine > .env",
            save: "settings",
          },
          { do: "text", chunks: [REPORT, " It read ${settings.stdout}"] },
          { do: "end" },
        ],
      })
      const [threadId, machine, branch, folder, report] = await ask(
        "start a thread on a new machine",
        [
          agentTool("create_thread", "thread", { ...AWAY_WORK, where: "new" }),
          agentTool("subscribe", "waited", {
            threadId: "${thread.threadId}",
            executionId: "${thread.executionId}",
          }),
          {
            do: "text",
            chunks: [
              TOLD,
              "${thread.threadId} | ${thread.where.machine} | ${thread.where.branch} | ",
              "${thread.where.folder} | ${waited.turn.reply}",
            ],
          },
        ],
      )
      assert.ok(report.includes(REPORT), report)
      assert.ok(report.includes("It read FROM=the project"), report)
      assert.equal(readFileSync(join(folder, ".env"), "utf8"), "FROM=the other machine\n")
      assert.equal(readFileSync(join(project, ".env"), "utf8"), "FROM=the project\n")
      assert.equal(machine, "new")
      assert.equal(cloud.machines().length, 1)
      const { items: boxes } = await client.machines.listBoxes()
      assert.equal(boxes.length, 1)
      assert.equal(readFileSync(join(folder, "made.txt"), "utf8"), "made there")
      assert.equal(readFileSync(join(folder, "kept.txt"), "utf8"), "not committed\n")
      assert.equal(existsSync(join(project, "made.txt")), false)
      assert.equal(git("branch", "--list", "--format=%(refname:short)", branch), branch)
      assert.equal(git("branch", "--show-current"), "main")
      assert.equal(git("status", "--porcelain"), "M kept.txt")

      await waitFor(
        () => cloud.events("stop"),
        (stops) => stops.length > 0,
        AbortSignal.any([abort, AbortSignal.timeout(60_000)]),
        "the idle machine to be stopped",
      )
      const [closed] = await ask("close the thread", [
        agentTool("close_thread", "closed", { threadId }),
        { do: "text", chunks: [TOLD, "${closed.threadId}"] },
      ])
      assert.equal(closed, threadId)
      await waitFor(
        cloud.machines,
        (left) => left.length === 0,
        AbortSignal.any([abort, AbortSignal.timeout(90_000)]),
        "the closed thread's machine to be deleted",
      )
      assert.equal(readFileSync(join(folder, "made.txt"), "utf8"), "made there")

      await claude.queueTurn({
        steps: [
          { do: "write", path: "later.txt", text: "made on the next one" },
          { do: "text", chunks: [REPORT] },
          { do: "end" },
        ],
      })
      const [again] = await ask("send the thread more work", [
        agentTool("send_message", "sent", { threadId, message: "do more work" }),
        agentTool("subscribe", "waited", {
          threadId,
          executionId: "${sent.executionId}",
        }),
        { do: "text", chunks: [TOLD, "${waited.turn.reply}"] },
      ])
      assert.ok(again.includes(REPORT), again)
      assert.equal(cloud.machines().length, 1)
      assert.equal(
        readFileSync(join(folder, "later.txt"), "utf8"),
        "made on the next one",
      )
    }),
)
