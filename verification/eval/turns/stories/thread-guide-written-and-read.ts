import assert from "node:assert/strict"
import {
  lstatSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import type { ChangeGuide } from "@nessa/client/internal"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { systemProcesses } from "../../src/process.ts"
import { chat, openChat } from "../pages/chat.ts"
import { STEP_MS, replyText, waitForTurn } from "../turns.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const CHANGE_GUIDE: ChangeGuide = {
  overview: {
    title: "Eval change",
    summary: "One edit and one new file.",
    points: ["a.txt grows", "new.txt is new", "nothing else moves"],
    flow: {
      before: {
        actors: [
          { id: "app", label: "App" },
          { id: "file", label: "a.txt" },
        ],
        steps: [{ from: "app", to: "file", label: "reads" }],
      },
      after: {
        actors: [
          { id: "app", label: "App" },
          { id: "file", label: "a.txt" },
        ],
        steps: [{ from: "app", to: "file", label: "reads more" }],
      },
    },
  },
  parts: [
    {
      title: "The edit",
      body: "a.txt gains a line.",
      files: [{ path: "a.txt", lines: { start: 1, end: 2 } }],
    },
  ],
  smaller: {
    summary: "A new file.",
    groups: [{ label: "New", files: [{ path: "new.txt" }] }],
  },
}

function treeBytes(folder: string): string {
  const out: string[] = []
  const walk = (at: string) => {
    for (const name of readdirSync(at).sort()) {
      const target = join(at, name)
      if (lstatSync(target).isDirectory()) walk(target)
      else out.push(`${target}\0${readFileSync(target).toString("base64")}`)
    }
  }
  walk(folder)
  return out.join("\n")
}

export default story(
  {
    rule: "THREAD-009",
    scenario: "guide-written-and-read",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const processes = systemProcesses()
    const repository = mkdtempSync(join(tmpdir(), "nessa-eval-changes-"))

    try {
      const gitEnv: Record<string, string> = {
        PATH: process.env.PATH ?? "",
        HOME: process.env.HOME ?? repository,
        GIT_AUTHOR_NAME: "eval",
        GIT_AUTHOR_EMAIL: "eval@example.com",
        GIT_COMMITTER_NAME: "eval",
        GIT_COMMITTER_EMAIL: "eval@example.com",
      }
      const git = (...args: readonly string[]) => {
        const ran = processes.run(
          "git",
          [
            "-C",
            repository,
            "-c",
            "init.defaultBranch=main",
            "-c",
            "maintenance.auto=false",
            ...args,
          ],
          gitEnv,
          `eval-git-${world.id}`,
        )
        assert.equal(ran.status, 0, `git ${args.join(" ")}: ${ran.stderr}`)
      }
      git("init", "-q")
      writeFileSync(join(repository, "a.txt"), "one\n")
      git("add", ".")
      git("-c", "commit.gpgsign=false", "commit", "-qm", "base")
      writeFileSync(join(repository, "a.txt"), "one\ntwo\n")
      writeFileSync(join(repository, "new.txt"), "new\n")
      const gitBefore = treeBytes(join(repository, ".git"))

      const listedAgent = (await client.agents.list()).items.find(
        (each) => each.agent === "codex",
      )
      assert.ok(
        listedAgent?.defaultModel,
        "gateway must offer codex with a default model",
      )
      const channel = (
        await client.projects.create(
          {
            name: "Changes eval",
            folder: repository,
            agent: "codex",
            model: listedAgent.defaultModel,
            coordinator: false,
          },
          { requestId: `eval-changes-${world.id}` },
        )
      ).project

      const { sessionId: conversationId } = await newChat(client, {
        agent: "codex",
        projectId: channel.projectId,
      })

      const listed = await client.sessions.listChanges({ sessionId: conversationId })
      assert.equal(listed.state, "ready")
      const version = listed.version
      assert.ok(version, "ready changes.list must return a version")
      const rows = listed.items ?? []
      assert.equal(rows.length, 2)
      const findRow = (path: string) => rows.find((each) => each.path === path)
      assert.equal(findRow("a.txt")?.status, "modified")
      assert.equal(findRow("new.txt")?.status, "added")

      const readSide = async (path: string, which: "old" | "new") => {
        const found = findRow(path)
        let bytes = Buffer.alloc(0)
        for (;;) {
          const range = await client.sessions.readChangeFile({
            sessionId: conversationId,
            version,
            path,
            side: which,
            oldBlob: found?.oldBlob ?? null,
            newBlob: found?.newBlob ?? null,
            offset: bytes.length,
            maxBytes: 3,
          })
          assert.equal(range.state, "ready")
          bytes = Buffer.concat([bytes, Buffer.from(range.data ?? "", "base64")])
          if (bytes.length >= (range.size ?? 0)) return bytes.toString("utf8")
        }
      }
      const [oldSide, newSide] = await Promise.all([
        readSide("a.txt", "old"),
        readSide("a.txt", "new"),
      ])
      assert.equal(oldSide, "one\n")
      assert.equal(newSide, "one\ntwo\n")

      await codex.queueTurn({
        steps: [
          {
            do: "tool",
            title: "Read repository changes",
            call: { server: "nessa-agents", tool: "read_changes", arguments: {} },
            save: "listed",
          },
          {
            do: "tool",
            title: "Write change guide",
            call: {
              server: "nessa-agents",
              tool: "set_change_guide",
              arguments: { version: "${listed.version}", guide: CHANGE_GUIDE },
            },
            save: "guided",
            keepErrors: true,
          },
          {
            do: "text",
            chunks: ["Change tools:\nlisted=${listed}\nguided=${guided}"],
          },
          { do: "end" },
        ],
      })

      const prompt = "read changes and write change guide"
      await sendText(client, conversationId, prompt)
      const { turn } = await waitForTurn(
        client,
        conversationId,
        new Set(),
        prompt,
        abort,
        "change guide turn to complete",
      )
      assert.equal(turn.status, "completed")
      assert.ok(replyText(turn).includes('"stored":true'))

      const kept = await client.sessions.getChangeGuide({ sessionId: conversationId })
      assert.equal(kept.root, listed.root)
      assert.equal(kept.version, version)
      assert.equal(kept.guide?.overview?.title, CHANGE_GUIDE.overview.title)

      writeFileSync(join(repository, "a.txt"), "one\ntwo\nthree\n")
      const stale = await client.sessions
        .setChangeGuide({
          sessionId: conversationId,
          ifVersion: version,
          guide: CHANGE_GUIDE,
        })
        .then(
          () => "stored",
          (error: { readonly code?: string }) => error.code ?? "error",
        )
      assert.equal(stale, "revision_moved")

      const window = await people.owner.window("chromium")
      try {
        await window.page
          .locator(".workspace-sidebar nav")
          .getByText(channel.name, { exact: true })
          .first()
          .click({ timeout: STEP_MS })
        await openChat(window.page, conversationId)

        const pane = window.page.locator(chat.focusedPane)
        const card = window.page.locator('[data-chat-details-card][data-state="open"]')
        const view = window.page.locator("[data-changes-view]")
        const progress = view.locator('[data-slot="changes-view-progress"]')

        const openChanges = async () => {
          await pane.locator("[data-chat-context-button]").click({ timeout: STEP_MS })
          await card.waitFor({ state: "visible", timeout: STEP_MS })
          const row = card.locator('[data-chat-context-open="changes"]')
          await row.waitFor({ state: "visible", timeout: STEP_MS })
          const words = await row.textContent()
          assert.ok(words?.includes("main") && words.includes("+3"))
          await row.click({ timeout: STEP_MS })
          await view.waitFor({ state: "visible", timeout: STEP_MS })
          await card.waitFor({ state: "detached", timeout: STEP_MS })
        }

        const openDiff = async () => {
          await view
            .locator('[aria-label="Review mode"]')
            .getByText("Diff", { exact: true })
            .click({ timeout: STEP_MS })
          await window.page
            .locator('[data-changes-view][data-changes-mode="diff"]')
            .waitFor({ state: "visible", timeout: STEP_MS })
        }

        const expectProgress = async (want: string) => {
          await waitFor(
            async () =>
              (await progress.count()) > 0 ? await progress.textContent() : null,
            (text) => text === want,
            abort,
            `diff reviewed progress to read ${want}`,
          )
        }

        await openChanges()
        assert.equal(await view.getAttribute("data-changes-mode"), "overview")
        await view
          .getByText("Written for an earlier version of this change")
          .first()
          .waitFor({ timeout: STEP_MS })

        await openDiff()
        const surface = window.page.locator(
          '[data-changes-view] [data-slot="focus-view-surface"]',
        )
        assert.equal(await surface.count(), 1)
        assert.equal(await surface.getAttribute("data-sidebar"), "hidden")

        const file = view.locator('[data-slot="diff-file"][data-path="a.txt"]')
        await file
          .getByText("three", { exact: true })
          .first()
          .waitFor({ timeout: STEP_MS })
        await expectProgress("0/2")
        await file
          .locator('input[type="checkbox"], [role="checkbox"]')
          .first()
          .click({ timeout: STEP_MS })
        await expectProgress("1/2")

        await window.page.keyboard.press("Escape")
        await view.waitFor({ state: "detached", timeout: STEP_MS })

        await openChanges()
        await openDiff()
        await expectProgress("1/2")
        await window.page.keyboard.press("Escape")
        await view.waitFor({ state: "detached", timeout: STEP_MS })

        writeFileSync(join(repository, "a.txt"), "one\ntwo\nfour\n")
        await openChanges()
        await openDiff()
        await expectProgress("0/2")
        await window.page.keyboard.press("Escape")
        await view.waitFor({ state: "detached", timeout: STEP_MS })
        assert.deepEqual(window.errors(), [])
      } finally {
        await window.close()
      }

      assert.equal(treeBytes(join(repository, ".git")), gitBefore)
    } finally {
      rmSync(repository, { recursive: true, force: true })
    }
  },
)
