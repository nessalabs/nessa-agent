import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  CODE_LINES,
  MATH_LINES,
  TABLE_LINES,
  assertCodeBlocksShowCode,
} from "../pages/rich-reply.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"

export default story(
  {
    rule: "TABLE-001",
    scenario: "streaming-tables-code-math-and-scroll",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const window = await people.owner.window("chromium")
    const page = window.page

    const chatId = await createChatInWindow(
      page,
      client,
      agent,
      "open chat for rich tables check",
      "tables check ready",
      abort,
    )

    const beforeView = await client.sessions.get({ sessionId: chatId })
    const seen = new Set(beforeView.messages.map((message) => message.turnId))
    const promptText = `render tables for ${chatId}`
    const prefix = `Tables: ${promptText}\n\n`
    const tablePart = TABLE_LINES.map((line) => `${line}\n`).join("")
    const restPart = `\n${[...CODE_LINES, "", ...MATH_LINES]
      .map((line) => `${line}\n`)
      .join("")}`

    await agent.queueTurn({
      steps: [
        { do: "text", chunks: [prefix, tablePart] },
        { do: "pause", ms: 2_500 },
        { do: "text", chunks: [restPart], continues: true },
        { do: "end" },
      ],
    })

    const field = page.getByRole("textbox", { name: "Message" }).first()
    await field.fill(promptText)
    await page.getByRole("button", { name: "Send" }).first().click()

    const message = page
      .locator('.workspace-message[data-role="agent"]')
      .filter({ has: page.locator(`[data-chat-pill="${chatId}"]`) })
    const tables = message.locator('[data-slot="markdown-table"]')

    await waitFor(
      async () =>
        (await tables.count()) === 2 &&
        (await message.locator('[data-slot="mermaid-diagram"]').count()) === 0,
      (ready) => ready,
      abort,
      "both markdown tables to render before code and diagram stream",
    )
    await tables.first().evaluate((table) => {
      for (const cell of Array.from(table.querySelectorAll("th, td"))) {
        ;(cell as HTMLElement).dataset.stressSeen = "1"
      }
    })

    const settledView = await waitFor(
      () => client.sessions.get({ sessionId: chatId }),
      (view) =>
        view.messages.some(
          (each) => !seen.has(each.turnId) && each.status === "completed",
        ),
      abort,
      "streaming tables turn to complete",
    )
    const turn = settledView.messages.find(
      (each) => !seen.has(each.turnId) && each.status === "completed",
    )
    assert.ok(turn, "tables turn completed")
    const said = (turn.parts ?? []).map((part) => part.text ?? "").join("")
    const expected = `${prefix}${tablePart}${restPart}`
    assert.equal(said.trimEnd(), expected.trimEnd())

    const expectedPreview = [
      `Tables: ${promptText}`.trim(),
      ...MATH_LINES.filter(Boolean),
    ].join(" ")
    await waitFor(
      async () => {
        const { items: conversations } = await client.sessions.list()
        return conversations.find((each) => each.sessionId === chatId)?.preview
      },
      (preview) => preview === expectedPreview,
      abort,
      "conversation list preview to omit tables and code while keeping prose and math",
    )

    const lastCell = (TABLE_LINES.at(-1) ?? "").split("|").at(-2)?.trim() ?? ""
    await waitFor(
      async () =>
        (await tables.count()) === 2 &&
        (await tables.nth(1).getByText(lastCell, { exact: true }).count()) === 1 &&
        (await message.locator('span[class*="starting:"]').count()) === 0,
      (drawn) => drawn,
      abort,
      "both markdown tables to finish rendering",
    )

    const readWords = async () => {
      if ((await message.count()) === 0) return null
      return message.evaluate(
        (element, id) => ({
          reply: element.querySelectorAll('[data-slot="reply-markdown"]').length,
          reactMarkdown: element.querySelectorAll('[data-slot="message-markdown"]')
            .length,
          redrawn:
            element
              .querySelector('[data-slot="markdown-table"]')
              ?.querySelectorAll(":is(th, td):not([data-stress-seen])").length ?? -1,
          inline: element.querySelectorAll(".katex:not(.katex-display .katex)").length,
          display: element.querySelectorAll(".katex-display").length,
          dollars: Array.from(
            element.querySelectorAll('[data-slot="reply-markdown"] > p'),
          )
            .map((paragraph) => paragraph.textContent ?? "")
            .filter((line) => line.includes("$")),
          pill: element.querySelectorAll(`[data-chat-pill="${id}"]`).length,
        }),
        chatId,
      )
    }
    const words = await waitFor(
      readWords,
      (current) => current !== null && current.inline === 2 && current.display === 1,
      abort,
      "KaTeX inline and display math to render",
    )
    assert.ok(words !== null)
    assert.equal(words.reply, 1)
    assert.equal(words.reactMarkdown, 0)
    assert.equal(words.redrawn, 0, "first table cells were not redrawn during streaming")
    assert.equal(words.pill, 1, "chat id renders as one pill")
    assert.deepEqual(words.dollars, [], "no raw dollar signs remain in prose")

    const cut = [
      ["Price", "$16.99", "CAD", "$150"],
      ["Runtime", "Format", "Projectionist"],
    ]
    const measured = await message.evaluate((element, targetWords) => {
      const lines = (root: Element, word: string) => {
        const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
        for (let node = walker.nextNode(); node; node = walker.nextNode()) {
          const text = node.textContent ?? ""
          const at = text.indexOf(word)
          if (at < 0) continue
          const range = document.createRange()
          range.setStart(node, at)
          range.setEnd(node, at + word.length)
          return new Set(
            Array.from(range.getClientRects()).map((rect) => Math.round(rect.top)),
          ).size
        }
        return 0
      }
      const reply = element.getBoundingClientRect()
      return Array.from(element.querySelectorAll('[data-slot="markdown-table"]')).map(
        (table, index) => {
          const port = table.querySelector('[data-slot="table-container"]') as HTMLElement
          return {
            rows: table.querySelectorAll("tbody tr").length,
            missing: targetWords[index].filter((word) => lines(table, word) === 0),
            split: targetWords[index].filter((word) => lines(table, word) > 1),
            hidden: port.scrollWidth - port.clientWidth,
            within: table.getBoundingClientRect().right <= reply.right + 1,
            fadedRight: port.hasAttribute("data-hidden-right"),
          }
        },
      )
    }, cut)

    const expectedRowCounts = TABLE_LINES.join("\n")
      .split("\n\n")
      .map((table) => table.split("\n").length - 2)
    for (const [index, table] of measured.entries()) {
      assert.equal(table.rows, expectedRowCounts[index])
      assert.deepEqual(table.missing, [])
      assert.deepEqual(table.split, [])
      assert.equal(table.within, true)
    }

    const look = await message.evaluate((element) => {
      const alpha = (color: string) => {
        const slash = color.match(/\/\s*([\d.]+)(%?)\s*\)/)
        if (slash) return Number(slash[1]) / (slash[2] ? 100 : 1)
        const rgba = color.match(/rgba\([^)]*,\s*([\d.]+)\s*\)/)
        return rgba ? Number(rgba[1]) : 1
      }
      const prose = element.querySelector('[data-slot="reply-markdown"] > p')
      const table = element.querySelector('[data-slot="markdown-table"]')
      const before = table?.previousElementSibling
      const cells = table ? Array.from(table.querySelectorAll("tbody td")) : []
      const first = cells[0] ? getComputedStyle(cells[0]) : null
      const second = cells[1] ? getComputedStyle(cells[1]) : null
      const headEl = table?.querySelector("th")
      const head = headEl ? getComputedStyle(headEl) : null
      const shell = table?.querySelector('[data-slot="table-shell"]')
      return {
        prose: prose ? Number.parseFloat(getComputedStyle(prose).fontSize) : null,
        cell: second ? Number.parseFloat(second.fontSize) : 0,
        head: head ? Number.parseFloat(head.fontSize) : 0,
        caps: head?.textTransform ?? "",
        firstWeight: first ? Number(first.fontWeight) : 0,
        cellWeight: second ? Number(second.fontWeight) : 0,
        columnRule: second ? alpha(second.borderInlineStartColor) : 1,
        rowRule: cells[0]?.parentElement
          ? alpha(getComputedStyle(cells[0].parentElement).borderBottomColor)
          : 0,
        gap:
          before && shell
            ? Math.round(
                shell.getBoundingClientRect().top - before.getBoundingClientRect().bottom,
              )
            : null,
      }
    })
    assert.ok(look.prose !== null && look.cell >= look.prose * 0.85)
    assert.ok(look.head < look.cell && look.caps === "uppercase")
    assert.ok(look.firstWeight > look.cellWeight)
    assert.ok(look.columnRule < look.rowRule)
    assert.ok(look.gap !== null && look.gap <= 40)

    const [narrow, wide] = measured
    assert.ok(narrow.hidden <= 1 && !narrow.fadedRight)
    assert.ok(wide.hidden > 1)

    const port = tables.nth(1).locator('[data-slot="table-container"]')
    const waitFade = (left: boolean, right: boolean, what: string) =>
      waitFor(
        async () => {
          if ((await port.count()) === 0) return null
          return {
            left: (await port.getAttribute("data-hidden-left")) !== null,
            right: (await port.getAttribute("data-hidden-right")) !== null,
          }
        },
        (state) => state !== null && state.left === left && state.right === right,
        abort,
        what,
      )
    await waitFade(false, true, "wide table to fade right edge initially")

    await tables.nth(1).hover()
    const copies = await message.evaluate((element) =>
      Array.from(element.querySelectorAll('[data-slot="markdown-table"]')).map(
        (table) => {
          const copy = table
            .querySelector('[data-slot="copy-button"]')
            ?.getBoundingClientRect()
          const panel = table
            .querySelector('[data-slot="table-container"]')
            ?.getBoundingClientRect()
          const header = table.querySelector("thead")?.getBoundingClientRect()
          return copy && panel && header
            ? {
                inHeader:
                  copy.top >= header.top - 0.5 && copy.bottom <= header.bottom + 0.5,
                inset: panel.right - copy.right,
              }
            : null
        },
      ),
    )
    for (const copy of copies) {
      assert.ok(copy !== null && copy.inHeader && copy.inset >= 0 && copy.inset <= 12)
    }

    const transcript = page.locator(`${FOCUSED_PANE} .workspace-transcript`)
    const canScrollFar = await transcript.evaluate(
      (each) => each.scrollHeight - each.clientHeight > each.clientHeight * 0.5 + 40,
    )
    if (canScrollFar) {
      const box = await transcript.boundingBox()
      assert.ok(box, "transcript has bounding box")
      await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
      await page.mouse.wheel(0, -600)
      const jump = page.locator(`${FOCUSED_PANE} .workspace-jump:not([data-hidden])`)
      await waitFor(
        () => jump.count(),
        (count) => count === 1,
        abort,
        "jump-to-latest button to show when scrolled up",
      )
      const placed = await jump.evaluate((button) => {
        const at = button.getBoundingClientRect()
        const composer = button
          .closest(".workspace-pane")
          ?.querySelector(".workspace-dock .desktop-composer")
          ?.getBoundingClientRect()
        const hit = document.elementFromPoint(
          at.left + at.width / 2,
          at.top + at.height / 2,
        )
        return {
          gap: composer ? Math.round(composer.top - at.bottom) : null,
          onTop: Boolean(hit?.closest(".workspace-jump")),
        }
      })
      assert.ok(
        placed.gap !== null && placed.gap >= 8 && placed.gap <= 20 && placed.onTop,
        `the button stands clear of the composer: ${placed.gap}px`,
      )
      await jump.click()
      await waitFor(
        () => jump.count(),
        (count) => count === 0,
        abort,
        "jump-to-latest button to hide after clicking",
      )
    }

    await port.evaluate((each) => each.scrollTo({ left: each.scrollWidth }))
    await waitFade(true, false, "wide table to fade left edge after scrolling to end")

    await assertCodeBlocksShowCode(message, abort)

    const blocks = message.locator('[data-slot="code-block"]')
    const diagram = message.locator('[data-slot="mermaid-diagram"] svg')
    await waitFor(
      async () => (await blocks.count()) === 2 && (await diagram.count()) >= 1,
      (ready) => ready,
      abort,
      "code blocks and mermaid diagram to render",
    )

    await page.emulateMedia({ colorScheme: "light" })
    try {
      const firstBlock = blocks.first()
      await firstBlock.scrollIntoViewIfNeeded()
      const diagramLight = async () => {
        if ((await message.count()) === 0) return 0
        return message.evaluate((element) => {
          const swatch = document.createElement("canvas").getContext("2d")
          if (!swatch) return 0
          let lightest = 0
          for (const shape of Array.from(
            element.querySelectorAll(
              '[data-slot="mermaid-diagram"] svg .node :is(rect, polygon, circle, path)',
            ),
          )) {
            const fill = getComputedStyle(shape).fill
            if (!fill || fill === "none") continue
            swatch.clearRect(0, 0, 1, 1)
            swatch.fillStyle = fill
            swatch.fillRect(0, 0, 1, 1)
            const [r, g, b, a] = swatch.getImageData(0, 0, 1, 1).data
            if (a > 128) lightest = Math.max(lightest, Math.round((r + g + b) / 3))
          }
          return lightest
        })
      }
      const boxes = await waitFor(
        diagramLight,
        (value) => value > 0,
        abort,
        "mermaid diagram boxes to paint",
      )
      assert.ok(boxes <= 120, `diagram stays dark in light OS scheme (${boxes}/255)`)

      const box = await firstBlock.boundingBox()
      assert.ok(box, "code block has bounding box")
      const shot = (await page.screenshot()).toString("base64")
      const scale = await page.evaluate(() => globalThis.devicePixelRatio)
      const codeBrightness = await page.evaluate(
        async ([png, rect, dpr]) => {
          const image = new Image()
          image.src = `data:image/png;base64,${png}`
          await image.decode()
          const canvas = document.createElement("canvas")
          canvas.width = image.width
          canvas.height = image.height
          const ctx = canvas.getContext("2d")
          if (!ctx) return 255
          ctx.drawImage(image, 0, 0)
          const [r, g, b] = ctx.getImageData(
            Math.round((rect.x + rect.width - 24) * dpr),
            Math.round((rect.y + rect.height / 2) * dpr),
            1,
            1,
          ).data
          return Math.round((r + g + b) / 3)
        },
        [shot, box, scale] as const,
      )
      assert.ok(
        codeBrightness <= 80,
        `code block stays dark in light OS scheme (${codeBrightness}/255)`,
      )
    } finally {
      await page.emulateMedia({ colorScheme: null })
    }

    assert.deepEqual(window.errors(), [])
  },
)
