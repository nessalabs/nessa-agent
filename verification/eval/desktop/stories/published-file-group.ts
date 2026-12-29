import assert from "node:assert/strict"
import { mkdtempSync, rmSync } from "node:fs"
import { readFile } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const TRANSCRIPT = ".workspace-transcript"
const GROUP = "[data-published-file-group]"
const FILES = [
  { path: "outputs/rows.py", name: "rows.py", body: "rows = [1, 2, 3]\n" },
  { path: "outputs/build.sh", name: "build.sh", body: "#!/bin/sh\necho build\n" },
  { path: "outputs/data.json", name: "data.json", body: '{"rows": 3}\n' },
] as const

export default story(
  {
    rule: "PUBFILES-002",
    scenario: "several-published-files-fold-into-a-group-that-opens-to-each-save",
    needs: ["world.local", "world.window.chromium", "world.window.webkit", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    for (const engine of ["chromium", "webkit"] as const) {
      const windowHandle = await people.owner.window(engine)
      const { page } = windowHandle
      await page.setViewportSize({ width: 1280, height: 800 })
      const chatId = await createChatInWindow(
        page,
        client,
        agent,
        `open chat for a file group in ${engine}`,
        "file group chat ready",
        abort,
      )
      const before = await client.sessions.get({ sessionId: chatId })
      const seen = new Set(before.messages.map((message) => message.turnId))
      await agent.queueTurn({
        steps: [
          ...FILES.flatMap((file) => [
            { do: "write" as const, path: file.path, text: file.body },
            {
              do: "tool" as const,
              title: "publish_file",
              call: {
                server: "nessa-agents",
                tool: "publish_file",
                arguments: { path: file.path },
              },
            },
          ]),
          { do: "text", chunks: ["Published three files."] },
          { do: "end" },
        ],
      })
      await page.getByRole("textbox", { name: "Message" }).first().fill("publish files")
      await page.getByRole("button", { name: "Send", exact: true }).first().click()
      await waitFor(
        () => client.sessions.get({ sessionId: chatId }),
        (view) =>
          view.messages.some(
            (message) => !seen.has(message.turnId) && message.status === "completed",
          ),
        abort,
        `${engine}: file group turn to complete`,
      )

      const group = page.locator(GROUP).last()
      await waitFor(
        () => group.count(),
        (count) => count > 0,
        abort,
        `${engine}: file group to render`,
      )
      const toggle = group.locator("button[aria-expanded]")
      await waitFor(
        () => toggle.textContent(),
        (words) => /3 files/.test(words ?? ""),
        abort,
        `${engine}: the third file to join the group`,
      )
      assert.equal(await toggle.getAttribute("aria-expanded"), "false")

      const measure = () =>
        page.evaluate(
          ([transcriptSel, groupSel]) => {
            const column = document.querySelector(transcriptSel)
            const groups = document.querySelectorAll(groupSel)
            const box = groups[groups.length - 1]
            if (!column || !box) return null
            const bounds = column.getBoundingClientRect()
            const card = box.getBoundingClientRect()
            const toggleEl = box.querySelector("button[aria-expanded]")
            const rows = toggleEl
              ? document.getElementById(toggleEl.getAttribute("aria-controls") ?? "")
              : null
            const rowBoxes = Array.from(
              box.querySelectorAll("[data-published-file]"),
            ).map((row) => {
              const r = row.getBoundingClientRect()
              return { top: r.top, bottom: r.bottom, left: r.left, right: r.right }
            })
            return {
              width: card.width,
              left: card.left - bounds.left,
              right: bounds.right - card.right,
              cardTop: card.top,
              cardBottom: card.bottom,
              cardLeft: card.left,
              cardRight: card.right,
              rowsHeight: rows?.getBoundingClientRect().height ?? -1,
              inert: rows?.hasAttribute("inert") ?? false,
              rowBoxes,
            }
          },
          [TRANSCRIPT, GROUP],
        )

      const closed = await waitFor(
        measure,
        (shape) => shape !== null && shape.rowsHeight === 0,
        abort,
        `${engine}: closed group hides its rows`,
      )
      assert.ok(closed && closed.inert, `${engine}: closed rows are inert`)
      assert.ok(
        closed.left >= -0.5 && closed.right >= -0.5,
        `${engine}: group stays inside the transcript column: ${JSON.stringify(closed)}`,
      )

      await toggle.click()
      const open = await waitFor(
        measure,
        (shape) =>
          shape !== null &&
          !shape.inert &&
          shape.rowBoxes.length === FILES.length &&
          shape.rowBoxes.every((row) => row.bottom <= shape.cardBottom + 0.5),
        abort,
        `${engine}: open group shows every row inside the card`,
      )
      assert.ok(open)
      assert.equal(await toggle.getAttribute("aria-expanded"), "true")
      assert.ok(
        Math.abs(open.width - closed.width) < 0.5,
        `${engine}: width holds while opening: ${closed.width} -> ${open.width}`,
      )
      for (const row of open.rowBoxes)
        assert.ok(
          row.left >= open.cardLeft - 0.5 && row.right <= open.cardRight + 0.5,
          `${engine}: row stays inside the card: ${JSON.stringify(row)}`,
        )

      const saved = mkdtempSync(join(tmpdir(), "nessa-eval-group-"))
      try {
        for (const file of FILES) {
          const save = group.locator(`button[aria-label="Save ${file.name}"]`)
          await waitFor(
            () => save.isVisible(),
            (visible) => visible,
            abort,
            `${engine}: Save ${file.name} visible`,
          )
          const [download] = await Promise.all([
            page.waitForEvent("download"),
            save.click(),
          ])
          assert.equal(download.suggestedFilename(), file.name)
          const target = join(saved, `${engine}-${file.name}`)
          await download.saveAs(target)
          assert.equal((await readFile(target)).toString("utf8"), file.body)
        }
      } finally {
        rmSync(saved, { recursive: true, force: true })
      }

      await toggle.click()
      const shut = await waitFor(
        measure,
        (shape) => shape !== null && shape.inert && shape.rowsHeight === 0,
        abort,
        `${engine}: group closes again`,
      )
      assert.ok(
        shut && Math.abs(shut.width - closed.width) < 0.5,
        `${engine}: width holds while closing`,
      )
      assert.deepEqual(windowHandle.errors(), [])
    }
  },
)
