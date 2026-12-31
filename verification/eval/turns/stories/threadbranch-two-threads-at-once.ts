import assert from "node:assert/strict"
import { readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { systemProcesses } from "../../src/process.ts"
import { newChat, preparedMessage } from "../../src/client-steps.ts"
import { folderSaidBy, projectOf, repository } from "../chats-with-a-base.ts"
import { isEnded, replyText, waitForTurn } from "../turns.ts"

export default story(
  {
    rule: "THREADBRANCH-001",
    scenario: "two-threads-at-once",
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const { folder, remove } = repository(world.id)
    const branchOf = (place: string) =>
      systemProcesses()
        .run(
          "git",
          ["-C", place, "branch", "--show-current"],
          { PATH: process.env.PATH ?? "" },
          `eval-git-${world.id}`,
        )
        .stdout.trim()

    try {
      const projectId = await projectOf(client, folder, "Two threads")
      const { sessionId: lead } = await newChat(client, {
        projectId,
        base: { branch: "main", ownCopy: false },
      })
      const starts = async (works: readonly string[]) => {
        await claude.queueTurn({
          steps: [
            ...works.map((message, at) => ({
              do: "tool" as const,
              title: "create_thread",
              call: {
                server: "nessa-agents",
                tool: "create_thread",
                arguments: { message },
              },
              save: `thread${at}`,
            })),
            {
              do: "text",
              chunks: ["made ", ...works.map((_, at) => `\${thread${at}.threadId} `)],
            },
            { do: "end" },
          ],
        })
        const text = `start ${works.join(" and ")}`
        await client.chat.send(await preparedMessage(lead, text))
        const { turn } = await waitForTurn(
          client,
          lead,
          new Set(),
          text,
          abort,
          "the turn that starts the threads",
        )
        const ids = replyText(turn).match(/[0-9a-f]{8}-[0-9a-f-]{27}/g) ?? []
        assert.equal(ids.length, works.length, replyText(turn))
        const started: { sessionId: string; place: string }[] = []
        for (const sessionId of ids) {
          await waitFor(
            () => client.sessions.get({ sessionId }),
            ({ messages }) => isEnded(messages[0]?.status),
            abort,
            "the thread to end its first turn",
          )
          let asked = 0
          const place = await waitFor(
            () =>
              folderSaidBy(client, claude, sessionId, abort, `where are you? ${++asked}`),
            (said) => said !== undefined,
            abort,
            "the thread to play the turn, and not the lead that its report woke",
          )
          assert.ok(place)
          started.push({ sessionId, place })
        }
        return started
      }

      const [login, help] = await starts(["Fix the login", "Write the help page"])
      assert.ok(login && help)
      assert.equal(new Set([folder, login.place, help.place]).size, 3)
      const short = (id: string) => id.replaceAll("-", "").slice(0, 8)
      assert.equal(branchOf(login.place), `nessa/fix-the-login-${short(login.sessionId)}`)
      assert.equal(
        branchOf(help.place),
        `nessa/write-the-help-page-${short(help.sessionId)}`,
      )
      writeFileSync(join(login.place, "a.txt"), "login\n")
      writeFileSync(join(help.place, "a.txt"), "help\n")
      const reads = (place: string) => readFileSync(join(place, "a.txt"), "utf8")
      assert.deepEqual([folder, login.place, help.place].map(reads), [
        "second\n",
        "login\n",
        "help\n",
      ])
      await waitFor(
        () => client.sessions.get({ sessionId: lead }),
        ({ messages }) => messages.every(({ status }) => isEnded(status)),
        abort,
        "the lead to end the turns its threads' reports woke",
      )
      const added = await client.sessions.addWork({
        sessionId: login.sessionId,
      })
      assert.equal(added.outcome, "done")
      assert.deepEqual([folder, help.place].map(reads), ["login\n", "help\n"])

      await client.projects.setOwnBranches({ projectId, on: false })
      const { items } = await client.projects.list()
      const kept = items.find((each) => each.projectId === projectId)
      assert.equal(kept?.ownBranches, false)
      const [shares] = await starts(["Tidy up"])
      assert.equal(shares?.place, folder)
    } finally {
      remove()
    }
  },
)
