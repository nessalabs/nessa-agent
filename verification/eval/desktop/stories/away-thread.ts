import assert from "node:assert/strict"
import { existsSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { sendText } from "../../src/client-steps.ts"
import { systemProcesses } from "../../src/process.ts"
import { replyText, seedConversation, waitForTurn } from "../../turns/turns.ts"
import { pretendBoxCloud } from "../pretend-box-cloud.ts"

const TOLD = "Told: "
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
  async ({ world, people, abort }) => {
    assert.ok(world.gateway)
    const project = join(world.gateway.directory, "workspace")
    const git = (...args: string[]) => {
      const ran = systemProcesses().run(
        "git",
        ["-C", project, "-c", "user.name=T", "-c", "user.email=t@example.com", ...args],
        { PATH: process.env.PATH ?? "" },
        `eval-away-thread-${process.pid}`,
      )
      assert.equal(ran.status, 0, ran.stderr)
      return ran.stdout.trim()
    }
    git("init", "-q", "-b", "main")
    writeFileSync(join(project, "kept.txt"), "as committed\n")
    git("add", "-A")
    git("commit", "-qm", "First")
    writeFileSync(join(project, "kept.txt"), "not committed\n")

    const configPath = join(world.gateway.namespace, "config.json")
    writeFileSync(
      configPath,
      JSON.stringify({
        ...JSON.parse(readFileSync(configPath, "utf8")),
        subagents: { machineIdleSeconds: 2 },
      }),
    )
    const cloud = pretendBoxCloud(world.gateway.namespace)
    try {
      await world.server.restart({ env: cloud.environment })
      const client = await people.owner.app()
      const codex = world.agent("codex")
      const claude = world.agent("claude")
      const { conversationId: parentId } = await seedConversation(
        client,
        (turn) => codex.queueTurn(turn),
        "codex",
        "seed a chat that hands work to another machine",
        abort,
        "auto",
      )
      const agentTool = (tool: string, save: string, args: object) => ({
        do: "tool",
        title: tool,
        call: { server: "nessa-agents", tool, arguments: args },
        save,
        keepErrors: true,
      })
      const ask = async (prompt: string, steps: readonly object[]) => {
        await codex.queueTurn({ steps: [...steps, { do: "end" }] })
        await sendText(client, parentId, prompt)
        const { turn } = await waitForTurn(
          client,
          parentId,
          new Set(),
          prompt,
          abort,
          `${prompt} to complete`,
        )
        assert.equal(turn.status, "completed", JSON.stringify(turn))
        const said = replyText(turn)
        assert.ok(said.includes(TOLD), said)
        return said.slice(said.indexOf(TOLD) + TOLD.length).split(" | ")
      }

      const work = { access: "auto", agent: "claude", message: "do the work" }
      const [unknown] = await ask("start a thread on a machine nobody knows", [
        agentTool("create_thread", "lost", { ...work, where: "nowhere" }),
        { do: "text", chunks: [TOLD, "${lost.error}"] },
      ])
      assert.match(unknown, /^place_refused/)
      assert.deepEqual(cloud.machines(), [])

      await claude.queueTurn({
        steps: [
          { do: "write", path: "made.txt", text: "made there" },
          { do: "text", chunks: [REPORT] },
          { do: "end" },
        ],
      })
      const [threadId, machine, branch, folder, report] = await ask(
        "start a thread on a new machine",
        [
          agentTool("create_thread", "thread", { ...work, where: "new" }),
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
      assert.equal(machine, "new")
      assert.equal(cloud.machines().length, 1)
      const { boxes } = await client.machines.listBoxes()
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
    } finally {
      await cloud.close()
    }
  },
)
