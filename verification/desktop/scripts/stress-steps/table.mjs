import {
  CODE_LINES,
  SAYS,
  STRESS,
} from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import {
  MATH_LINES,
  TABLE_HOLD_MS,
  TABLE_LINES,
} from "../../../../scripts/mcp-test-server/scenarios/stress/desktop.mjs"
import { css } from "../lib/selectors.mjs"
import { join } from "node:path"
import { setTimeout as sleep } from "node:timers/promises"
import { waitFor } from "../lib/gateway-stack.mjs"
import { prompt, send, settled } from "../lib/stress-shared.mjs"
import { codeBlocksShowTheirCode } from "../lib/stress-shared/desktop.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "tables",
  default: 1,
  what: "turns whose answer streams Markdown tables, one narrow and one wider than the reply, then code that stays dark with the OS in light mode, then maths; Words draws it, keeping each finished block as the rest streams",
  shuffled: 350,
}

export default async function tableStep(run, step, failures) {
  // The answer repeats the question, so it names this chat by its id: the
  // window draws that id as the chat's pill.
  const asked = prompt(run, STRESS.table, step)
  const text = `${asked} for ${run.main.id}`
  const message = run.page
    .locator('.workspace-message[data-role="agent"]')
    .filter({ hasText: `${SAYS.table}${asked}` })
  const tables = message.locator('[data-slot="markdown-table"]')
  const seen = await send(run, run.main.id, text, failures)
  // Words (the kit's ReplyMarkdown) parses each finished block once, so a
  // block that has finished is never drawn again while the rest streams.
  // The turn holds after its tables; while it holds, every cell of the
  // first table is marked, and each must be the same element once the
  // code, the diagram and the maths have arrived. (Only the fade-in spans
  // inside a cell go when the reply stops streaming.)
  const midStream = await waitFor(
    async () =>
      (await tables.count()) === 2 &&
      (await message.locator('[data-slot="mermaid-diagram"]').count()) === 0,
    TABLE_HOLD_MS + 15_000,
  )
  if (!midStream)
    failures.push("the window never drew the two tables before the rest of the answer")
  else
    await tables.first().evaluate((table) => {
      for (const cell of table.querySelectorAll("th, td")) cell.dataset.stressSeen = "1"
    })
  const { turn } = await settled(run, run.main.id, seen, text, "completed", failures)
  if (!turn) return
  // The gateway keeps the answer as it streamed: every line, in order, once.
  const said = (turn.parts ?? []).map((part) => part.text ?? "").join("")
  const expected = `${SAYS.table}${text}\n\n${[
    ...TABLE_LINES,
    "",
    ...CODE_LINES,
    "",
    ...MATH_LINES,
  ]
    .map((line) => `${line}\n`)
    .join("")}`
  if (said.trimEnd() !== expected.trimEnd())
    failures.push(`the table answer came back as ${JSON.stringify(said.slice(0, 120))}`)
  // The list previews the answer as prose: a table's pipes and dashes and
  // the code are left out (UI audit #3); the maths line is prose and stays.
  let listed
  const previewed = await waitFor(async () => {
    const { conversations } = await run.client.conversation.list({})
    listed = conversations.find((each) => each.conversationId === run.main.id)
    return (
      listed?.preview ===
      [`${SAYS.table}${text}`.trim(), ...MATH_LINES.filter(Boolean)].join(" ")
    )
  }, 10_000)
  if (!previewed)
    failures.push(
      `the list previews the table answer as ${JSON.stringify(listed?.preview)}`,
    )
  // The window draws both tables in the agent's message, and draws them
  // whole: no word split across lines, the narrow table inside the reply,
  // the wide one scrolling in its own panel with its hidden side faded.
  // Both tables whole: the last cell streamed is drawn, and the window has
  // finished revealing the answer (no word still in its fade-in span), so
  // every column has its final width.
  const lastCell = TABLE_LINES.at(-1).split("|").at(-2).trim()
  const drawn = await waitFor(
    async () =>
      (await tables.count()) === 2 &&
      (await tables.nth(1).getByText(lastCell, { exact: true }).count()) === 1 &&
      (await message.locator('span[class*="starting:"]').count()) === 0,
    15_000,
  )
  if (!drawn) {
    failures.push(
      `the window drew ${await tables.count()} of 2 tables, or not all of them`,
    )
    return
  }
  // The reply is drawn by Words, not react-markdown; the first table was
  // kept as it streamed; and the maths streamed last is drawn with KaTeX
  // from the TeX Words read, inline and as one display block, with no
  // dollar sign left in the reply's prose.
  const read = () =>
    message.evaluate(
      (element, id) => ({
        reply: element.querySelectorAll('[data-slot="reply-markdown"]').length,
        reactMarkdown: element.querySelectorAll('[data-slot="message-markdown"]').length,
        redrawn:
          element
            .querySelector('[data-slot="markdown-table"]')
            ?.querySelectorAll(":is(th, td):not([data-stress-seen])").length ?? -1,
        inline: element.querySelectorAll(".katex:not(.katex-display .katex)").length,
        display: element.querySelectorAll(".katex-display").length,
        dollars: [...element.querySelectorAll('[data-slot="reply-markdown"] > p')]
          .map((paragraph) => paragraph.textContent)
          .filter((line) => line.includes("$")),
        pill: element.querySelectorAll(`[data-chat-pill="${id}"]`).length,
      }),
      run.main.id,
    )
  // KaTeX loads lazily, so the formulas may show as TeX for a moment.
  let words = await read()
  await waitFor(async () => {
    words = await read()
    return words.inline === 2 && words.display === 1
  }, 10_000)
  if (words.reply !== 1 || words.reactMarkdown !== 0)
    failures.push(
      `the answer is drawn by ${words.reply} ReplyMarkdown and ${words.reactMarkdown} MessageMarkdown, not Words alone`,
    )
  if (midStream && words.redrawn)
    failures.push(
      `${words.redrawn} cells of the first table were drawn again while the rest of the answer streamed`,
    )
  if (words.pill !== 1)
    failures.push(`the answer drew ${words.pill} pills for this chat's id, not 1`)
  if (words.inline !== 2 || words.display !== 1 || words.dollars.length)
    failures.push(
      `the answer's maths drew ${words.inline} inline and ${words.display} display formulas, with ${JSON.stringify(words.dollars)} left as text`,
    )
  if (run.evidence)
    await message.screenshot({
      path: join(run.evidence, `table-reply-${run.engine}-${step.index}.png`),
    })
  // Short runs each table holds, which a squeezed column used to split.
  const cut = [
    ["Price", "$16.99", "CAD", "$150"],
    ["Runtime", "Format", "Projectionist"],
  ]
  const measured = await message.evaluate((element, words) => {
    const lines = (root, word) => {
      const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
      for (let node = walker.nextNode(); node; node = walker.nextNode()) {
        const at = node.textContent.indexOf(word)
        if (at < 0) continue
        const range = document.createRange()
        range.setStart(node, at)
        range.setEnd(node, at + word.length)
        return new Set([...range.getClientRects()].map((rect) => Math.round(rect.top)))
          .size
      }
      return 0
    }
    const reply = element.getBoundingClientRect()
    return [...element.querySelectorAll('[data-slot="markdown-table"]')].map(
      (table, index) => {
        const port = table.querySelector('[data-slot="table-container"]')
        return {
          rows: table.querySelectorAll("tbody tr").length,
          missing: words[index].filter((word) => lines(table, word) === 0),
          split: words[index].filter((word) => lines(table, word) > 1),
          hidden: port.scrollWidth - port.clientWidth,
          within: table.getBoundingClientRect().right <= reply.right + 1,
          fadedRight: port.hasAttribute("data-hidden-right"),
        }
      },
    )
  }, cut)
  // Each table shows its data rows once, as streamed: a table's lines less
  // its heading and delimiter.
  const rows = TABLE_LINES.join("\n")
    .split("\n\n")
    .map((table) => table.split("\n").length - 2)
  for (const [index, table] of measured.entries()) {
    if (table.rows !== rows[index])
      failures.push(`table ${index + 1} shows ${table.rows} rows, not ${rows[index]}`)
    if (table.missing.length)
      failures.push(`table ${index + 1} does not show ${JSON.stringify(table.missing)}`)
    if (table.split.length)
      failures.push(
        `table ${index + 1} split ${JSON.stringify(table.split)} across lines`,
      )
    if (!table.within) failures.push(`table ${index + 1} is wider than the reply`)
  }
  // The table reads as part of the reply, not as small print in a grid:
  // its cells a step below the reply's own text (never under 85% of it),
  // column names smaller still and set in capitals, the first column a step
  // stronger, hairlines between columns fainter than the rules between
  // rows, and the panel close under the block before it (the copy strip
  // takes the place of that block's margin, not a second gap on top).
  const look = await message.evaluate((element) => {
    const alpha = (color) => {
      const slash = color.match(/\/\s*([\d.]+)(%?)\s*\)/)
      if (slash) return Number(slash[1]) / (slash[2] ? 100 : 1)
      const rgba = color.match(/rgba\([^)]*,\s*([\d.]+)\s*\)/)
      return rgba ? Number(rgba[1]) : 1
    }
    const prose = element.querySelector('[data-slot="reply-markdown"] > p')
    const table = element.querySelector('[data-slot="markdown-table"]')
    const before = table.previousElementSibling
    const cells = table.querySelectorAll("tbody td")
    const first = getComputedStyle(cells[0])
    const second = getComputedStyle(cells[1])
    const head = getComputedStyle(table.querySelector("th"))
    return {
      prose: prose ? parseFloat(getComputedStyle(prose).fontSize) : null,
      cell: parseFloat(second.fontSize),
      head: parseFloat(head.fontSize),
      caps: head.textTransform,
      firstWeight: Number(first.fontWeight),
      cellWeight: Number(second.fontWeight),
      columnRule: alpha(second.borderInlineStartColor),
      rowRule: alpha(getComputedStyle(cells[0].parentElement).borderBottomColor),
      gap: before
        ? Math.round(
            table.querySelector('[data-slot="table-shell"]').getBoundingClientRect().top -
              before.getBoundingClientRect().bottom,
          )
        : null,
    }
  })
  if (look.prose === null)
    failures.push("the table answer has no paragraph to size cells against")
  else if (look.cell < look.prose * 0.85)
    failures.push(
      `table cells are ${look.cell}px beside ${look.prose}px prose: small print, not a step below`,
    )
  if (!(look.head < look.cell) || look.caps !== "uppercase")
    failures.push(
      `column names are ${look.head}px ${look.caps}, not smaller capitals above ${look.cell}px cells`,
    )
  if (!(look.firstWeight > look.cellWeight))
    failures.push(
      `the first column (${look.firstWeight}) is not a step stronger than the rest (${look.cellWeight})`,
    )
  if (!(look.columnRule < look.rowRule))
    failures.push(
      `column hairlines (${look.columnRule}) are not fainter than row rules (${look.rowRule})`,
    )
  // It used to sit 44px under a paragraph; now the strip and what is left
  // of the paragraph's margin make 36px.
  if (look.gap === null || look.gap > 40)
    failures.push(`the table sits ${look.gap}px under the block before it, past 40px`)
  const [narrow, wide] = measured
  if (narrow.hidden > 1 || narrow.fadedRight)
    failures.push(`the narrow table scrolls (${narrow.hidden} px hidden)`)
  if (wide.hidden <= 1)
    failures.push(
      `the wide table does not scroll in its panel (${wide.hidden} px hidden)`,
    )
  const port = tables.nth(1).locator('[data-slot="table-container"]')
  const faded = (left, right) =>
    waitFor(
      async () =>
        ((await port.getAttribute("data-hidden-left")) !== null) === left &&
        ((await port.getAttribute("data-hidden-right")) !== null) === right,
      5_000,
    )
  if (!(await faded(false, true)))
    failures.push("the wide table does not fade its right side, where columns are hidden")
  // Each table's copy control sits above its panel's top-right corner, never
  // on a column name: the wide table cuts its last column at the panel
  // edge, so a control inside the panel covered that name (UI audit #25).
  await tables.nth(1).hover()
  const copies = await message.evaluate((element) =>
    [...element.querySelectorAll('[data-slot="markdown-table"]')].map((table) => {
      const copy = table
        .querySelector('[data-slot="copy-button"]')
        ?.getBoundingClientRect()
      const panel = table
        .querySelector('[data-slot="table-container"]')
        .getBoundingClientRect()
      return copy
        ? { above: copy.bottom <= panel.top + 0.5, right: copy.right - panel.right }
        : null
    }),
  )
  for (const [index, copy] of copies.entries()) {
    if (!copy) failures.push(`table ${index + 1} has no copy control`)
    else if (!copy.above || Math.abs(copy.right) > 1)
      failures.push(
        `table ${index + 1}'s copy control is not above its top-right corner (${JSON.stringify(copy)})`,
      )
  }
  // Scrolled up, the way back to the latest sits on the composer's top
  // edge, half over it, rather than on a line of the reply (UI audit #28).
  const transcript = run.page.locator(css.focusedPane).locator(".workspace-transcript")
  // The way back shows once the reader is more than half a screen from the
  // end (`awayScreens` in transcript.tsx), so only a transcript that can
  // scroll that far owes it.
  if (
    await transcript.evaluate(
      (each) => each.scrollHeight - each.clientHeight > each.clientHeight * 0.5 + 40,
    )
  ) {
    const box = await transcript.boundingBox()
    await run.page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
    await run.page.mouse.wheel(0, -600)
    const jump = run.page
      .locator(css.focusedPane)
      .locator(".workspace-jump:not([data-hidden])")
    if (!(await waitFor(async () => (await jump.count()) === 1, 5_000)))
      failures.push("scrolled up, the way back to the latest did not show")
    else {
      const placed = await jump.evaluate((button) => {
        const at = button.getBoundingClientRect()
        const composer = button
          .closest(".workspace-pane")
          ?.querySelector(".workspace-dock .desktop-composer")
          ?.getBoundingClientRect()
        const middle = at.top + at.height / 2
        const hit = document.elementFromPoint(at.left + at.width / 2, middle)
        return {
          off: composer ? Math.round(middle - composer.top) : null,
          onTop: Boolean(hit?.closest(".workspace-jump")),
        }
      })
      if (placed.off === null || Math.abs(placed.off) > 6 || !placed.onTop)
        failures.push(
          `the way back to the latest is not on the composer's top edge: ${JSON.stringify(placed)}`,
        )
      await jump.click()
      await waitFor(async () => (await jump.count()) === 0, 5_000)
    }
  }
  if (run.evidence)
    await run.page.screenshot({
      path: join(run.evidence, `table-${run.engine ?? "window"}.png`),
    })
  // Scrolled to its end, the fade moves to the side now hidden.
  await port.evaluate((each) => each.scrollTo({ left: each.scrollWidth }))
  if (!(await faded(true, false)))
    failures.push("scrolled to its end, the wide table did not fade its left side")
  await codeBlocksShowTheirCode(message, failures)
  await codeStaysDark(run.page, message, failures)
}

async function codeStaysDark(page, message, failures) {
  // The first block, with its one short line; the second is the wide one.
  const blocks = message.locator('[data-slot="code-block"]')
  const block = blocks.first()
  const diagram = message.locator('[data-slot="mermaid-diagram"] svg')
  const drawn = await waitFor(
    async () => (await blocks.count()) === 2 && (await diagram.count()) >= 1,
    20_000,
  )
  if (!drawn) {
    failures.push("the answer's code block or diagram was not drawn")
    return
  }
  await page.emulateMedia({ colorScheme: "light" })
  try {
    await block.scrollIntoViewIfNeeded()
    const codeLight = async () => {
      const box = await block.boundingBox()
      const shot = (await page.screenshot()).toString("base64")
      return page.evaluate(
        async ([png, box, scale]) => {
          const image = new Image()
          image.src = `data:image/png;base64,${png}`
          await image.decode()
          const canvas = document.createElement("canvas")
          canvas.width = image.width
          canvas.height = image.height
          const ctx = canvas.getContext("2d")
          ctx.drawImage(image, 0, 0)
          // The block's right end, past its one short line of code.
          const [r, g, b] = ctx.getImageData(
            Math.round((box.x + box.width - 24) * scale),
            Math.round((box.y + box.height / 2) * scale),
            1,
            1,
          ).data
          return Math.round((r + g + b) / 3)
        },
        [shot, box, await page.evaluate(() => window.devicePixelRatio)],
      )
    }
    // The lightest box in the diagram, 0 to 255.
    const diagramLight = () =>
      message.evaluate((element) => {
        const swatch = document.createElement("canvas").getContext("2d")
        let lightest = 0
        for (const shape of element.querySelectorAll(
          '[data-slot="mermaid-diagram"] svg .node :is(rect, polygon, circle, path)',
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
    // Anything following the OS redraws light within a moment: wait it out.
    let code = 0
    let boxes = 0
    for (let tries = 0; tries < 8; tries += 1) {
      code = Math.max(code, await codeLight())
      boxes = Math.max(boxes, await diagramLight())
      if (code > 80 || boxes > 120) break
      await sleep(250)
    }
    if (code > 80)
      failures.push(`with the OS in light mode the code block turns light (${code}/255)`)
    if (boxes > 120)
      failures.push(`with the OS in light mode the diagram turns light (${boxes}/255)`)
    if (boxes === 0) failures.push("the diagram has no filled boxes to read")
  } finally {
    await page.emulateMedia({ colorScheme: null })
  }
}
