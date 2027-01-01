import assert from "node:assert/strict"
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { basename, join } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  fillNewProject,
  openNewProject,
  pickProjectFolder,
} from "../../desktop/pages/new-project.ts"
import { chooseTypedFolder } from "../../desktop/pages/folder-window.ts"
import { chat, chooseRowAction } from "../pages/chat.ts"
import { STEP_MS, replyText, waitForTurn } from "../turns.ts"
import { everyProject } from "../../src/client-steps.ts"

export default story(
  {
    rule: "THREAD-008",
    scenario: "channel-made-from-sidebar",
    needs: [
      "world.local",
      "agent.mock",
      "agent.mock.claude",
      "world.window.chromium",
      "world.window.host",
    ],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex(), claude: mock.claude() },
    },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const claude = world.agent("claude")
    const scratch = mkdtempSync(join(tmpdir(), "nessa-eval-channel-"))
    const chosen = join(scratch, "chosen")
    const attached = join(scratch, "attached")
    mkdirSync(chosen, { recursive: true })
    mkdirSync(attached, { recursive: true })
    const resource = join(attached, "brief.md")
    writeFileSync(resource, "# Brief\n")

    const window = await people.owner.window("chromium", {
      host: "desktop",
      userAgent:
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36",
    })
    try {
      const host = window.host
      assert.ok(host, "desktop window must expose fake host bridge")
      const makeChannel = async (options: {
        readonly name: string
        readonly folder?: string
        readonly refusedFolder?: string
        readonly notes?: string
        readonly resource?: string
      }) => {
        const flow = await openNewProject(window.page, STEP_MS)
        assert.equal(await flow.getByRole("radio").count(), 0, "one owner asks nothing")
        await fillNewProject(
          flow,
          {
            name: options.name,
            ...(options.notes === undefined ? {} : { notes: options.notes }),
          },
          STEP_MS,
        )
        const folderChoice = options.refusedFolder ?? options.folder
        if (folderChoice !== undefined) {
          await pickProjectFolder(window.page, flow, "Choose a folder…", STEP_MS)
          await chooseTypedFolder(window.page, folderChoice, STEP_MS)
          await flow
            .locator(".new-project-where", { hasText: basename(folderChoice) })
            .waitFor({ state: "visible", timeout: STEP_MS })
        }
        if (options.resource !== undefined) {
          await host.queuePicks({ resources: [[options.resource]] })
          await flow
            .getByRole("button", { name: "Add", exact: true })
            .click({ timeout: STEP_MS })
          await window.page
            .getByRole("menuitem", { name: "Files…" })
            .click({ timeout: STEP_MS })
          await flow
            .locator(".new-project-resource", { hasText: basename(options.resource) })
            .waitFor({ state: "visible", timeout: STEP_MS })
        }

        const createButton = flow.getByRole("button", { name: /^Create project/ })
        await createButton.click({ timeout: STEP_MS })

        if (options.refusedFolder !== undefined) {
          await flow
            .locator(".new-project-failure")
            .getByText("Agents can’t work there", { exact: false })
            .waitFor({ state: "visible", timeout: STEP_MS })
          await pickProjectFolder(window.page, flow, "Works in a new folder", STEP_MS)
          await createButton.click({ timeout: STEP_MS })
        }

        await flow.waitFor({ state: "detached", timeout: STEP_MS })
        const { channels } = await everyProject(client)
        const listed = channels.find((each) => each.name === options.name)
        assert.ok(listed, `gateway must list channel ${options.name}`)
        assert.equal(listed.coordinatorOn, true)
        const coordinatorConversationId = listed.coordinatorSessionId
        assert.ok(coordinatorConversationId)
        assert.equal("coordinatorPlacement" in listed, false)
        assert.equal("threadPlacement" in listed, false)
        return { ...listed, coordinatorSessionId: coordinatorConversationId }
      }

      const made = await makeChannel({
        name: `eval-made-${world.id}`,
        refusedFolder: "/",
        notes: "Answer concisely for eval channel.",
        resource,
      })
      assert.equal(made.folderMade, true)
      assert.ok(made.folder.includes(`/channels/${made.projectId}`))
      assert.equal(existsSync(made.folder), true)

      await codex.queueTurn({
        steps: [
          {
            do: "tool",
            title: "Create child thread in channel",
            call: {
              server: "nessa-agents",
              tool: "create_thread",
              arguments: { agent: "claude", message: "hello from channel" },
            },
            save: "child",
          },
          {
            do: "tool",
            title: "Wait for child",
            call: {
              server: "nessa-agents",
              tool: "subscribe",
              arguments: {
                threadId: "${child.threadId}",
                executionId: "${child.executionId}",
              },
            },
            save: "waited",
          },
          {
            do: "text",
            chunks: [
              "cwd=${session.cwd} child=${child.threadId} reply=${waited.turn.reply}",
            ],
          },
          { do: "end" },
        ],
      })
      await claude.queueTurn({
        steps: [{ do: "text", chunks: ["child-ok"] }, { do: "end" }],
      })

      const home = window.page.locator(`${chat.focusedPane} ${chat.paneHome}`)
      const homeField = home.getByRole("textbox", { name: "Message" })
      await homeField.waitFor({ state: "visible", timeout: STEP_MS })
      const madePrompt = "first chat in made channel"
      await homeField.fill(madePrompt)
      await home
        .getByRole("button", { name: "Send", exact: true })
        .click({ timeout: STEP_MS })

      const { turn: madeTurn } = await waitForTurn(
        client,
        made.coordinatorSessionId,
        new Set(),
        madePrompt,
        abort,
        "first chat in made channel to complete",
      )
      assert.equal(madeTurn.status, "completed")
      const madeReply = replyText(madeTurn)
      assert.ok(madeReply.includes(`cwd=${realpathSync(made.folder)}`))
      const childMatch = /child=([0-9a-f-]{36})/.exec(madeReply)
      assert.ok(childMatch, `expected child thread id in ${madeReply}`)
      const childId = childMatch[1]
      const listedChild = (await client.sessions.list()).items.find(
        (each) => each.sessionId === childId,
      )
      assert.equal(listedChild?.projectId, made.projectId)

      const beforeFork = new Set(
        (await client.sessions.list()).items.map((each) => each.sessionId),
      )
      await chooseRowAction(window.page, made.coordinatorSessionId, "Fork", abort)
      const fork = await waitFor(
        async () => {
          const { items: conversations } = await client.sessions.list()
          return conversations.find((each) => !beforeFork.has(each.sessionId))
        },
        (found) => found !== undefined,
        abort,
        "fork of channel chat to appear in conversation list",
      )
      assert.equal(fork?.projectId, made.projectId)

      const there = await makeChannel({
        name: `eval-chosen-${world.id}`,
        folder: chosen,
      })
      assert.equal(there.folderMade, false)
      assert.equal(there.folder, realpathSync(chosen))

      await codex.queueTurn({
        steps: [{ do: "text", chunks: ["chosen-cwd=${session.cwd}"] }, { do: "end" }],
      })
      await homeField.waitFor({ state: "visible", timeout: STEP_MS })
      const chosenPrompt = "first chat in chosen folder channel"
      await homeField.fill(chosenPrompt)
      await home
        .getByRole("button", { name: "Send", exact: true })
        .click({ timeout: STEP_MS })
      const { turn: chosenTurn } = await waitForTurn(
        client,
        there.coordinatorSessionId,
        new Set(),
        chosenPrompt,
        abort,
        "first chat in chosen folder channel to complete",
      )
      assert.equal(chosenTurn.status, "completed")
      assert.ok(replyText(chosenTurn).includes(`chosen-cwd=${realpathSync(chosen)}`))
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
      rmSync(scratch, { recursive: true, force: true })
    }
  },
)
