import assert from "node:assert/strict"
import type { Locator, Page } from "playwright"
import type { PersonClient, WindowEngine } from "../../src/api.ts"
import { waitFor, type CheckContext } from "../../src/index.ts"
import { isAtEnd } from "./transcript.ts"
import { createChatInWindow } from "./workspace.ts"

const LONGER_THAN_THE_WINDOW = Array.from(
  { length: 40 },
  (_, line) => `Line ${line + 1} above the command.`,
).join("\n\n")
const PRINTS_THEN_WAITS = [
  LONGER_THAN_THE_WINDOW,
  "",
  "```bash",
  "echo printed; sleep 30",
  "```",
  "",
  "And another command:",
  "",
  "```bash",
  "echo other",
  "```",
].join("\n")
const FRAMES_AFTER_END = 20
const PLACE_TOLERANCE = 0.5

export async function replyWithRunBlocks(
  { world, abort }: Pick<CheckContext, "world" | "abort">,
  page: Page,
  client: PersonClient,
  fences: string,
  expected: number,
): Promise<{ readonly chatId: string; readonly blocks: Locator }> {
  const agent = world.agent("codex")
  const chatId = await createChatInWindow(
    page,
    client,
    agent,
    "open chat for run blocks check",
    "run blocks check ready",
    abort,
  )
  const before = await client.sessions.get({ sessionId: chatId })
  const seen = new Set(before.messages.map((message) => message.turnId))
  const marker = "runnable shell and console blocks"
  await agent.queueTurn({
    steps: [
      { do: "text", chunks: [`Runnable: ${marker}\n\n${fences}\n`] },
      { do: "end" },
    ],
  })
  await page.getByRole("textbox", { name: "Message" }).first().fill(marker)
  await page.getByRole("button", { name: "Send" }).first().click()
  await waitFor(
    () => client.sessions.get({ sessionId: chatId }),
    (view) =>
      view.messages.some(
        (message) => !seen.has(message.turnId) && message.status === "completed",
      ),
    abort,
    "run-block reply to settle",
  )
  const blocks = page
    .locator('.workspace-message[data-role="agent"]')
    .filter({ hasText: `Runnable: ${marker}` })
    .locator("[data-run-block]")
  await waitFor(
    () => blocks.count(),
    (count) => count === expected,
    abort,
    `reply to draw ${expected} Run blocks`,
  )
  return { chatId, blocks }
}

type Place = { readonly x: number; readonly y: number }

async function centre(button: Locator, name = "Open beside"): Promise<Place> {
  const box = await button.boundingBox()
  assert.ok(box, `${name} is drawn`)
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 }
}

async function settledCentre(
  button: Locator,
  abort: AbortSignal,
  name?: string,
): Promise<Place> {
  const transcript = button.page().locator(".workspace-transcript")
  let last: Place | null = null
  return waitFor(
    async () => {
      const atEnd = await isAtEnd(transcript)
      const place = await centre(button, name)
      const still = last !== null && last.x === place.x && last.y === place.y
      last = place
      return { place, atEnd, still }
    },
    ({ atEnd, still }) => atEnd && still,
    abort,
    `${name ?? "Open beside"} to stand still with the chat at its end`,
  ).then(({ place }) => place)
}

async function followEveryFrame(button: Locator): Promise<() => Promise<Place[]>> {
  const followed = await button.evaluateHandle((element) => {
    const record = { places: [] as { x: number; y: number }[], on: true }
    const look = () => {
      const box = element.getBoundingClientRect()
      record.places.push({ x: box.x + box.width / 2, y: box.y + box.height / 2 })
      if (record.on) requestAnimationFrame(look)
    }
    look()
    return record
  })
  return () =>
    followed.evaluate(
      (record, frames) =>
        new Promise<{ x: number; y: number }[]>((resolve) => {
          const until = record.places.length + frames
          const look = () => {
            if (record.places.length < until) return void requestAnimationFrame(look)
            record.on = false
            resolve(record.places)
          }
          look()
        }),
      FRAMES_AFTER_END,
    )
}

async function missPointerLeaves(page: Page): Promise<() => Promise<void>> {
  const missed = await page.evaluateHandle(() => {
    const swallow = (event: Event) => event.stopImmediatePropagation()
    window.addEventListener("pointerout", swallow, { capture: true })
    return () => window.removeEventListener("pointerout", swallow, { capture: true })
  })
  return () => missed.evaluate((restore) => restore())
}

export async function runBlockButtonsStay(
  engine: WindowEngine,
  context: CheckContext,
): Promise<void> {
  const { people, abort } = context
  const client = await people.owner.app()
  const opened = await people.owner.window(engine)
  const page = opened.page
  const { chatId, blocks } = await replyWithRunBlocks(
    context,
    page,
    client,
    PRINTS_THEN_WAITS,
    2,
  )
  const block = blocks.first()
  const otherRun = blocks.nth(1).locator("[data-run-button]")
  const beside = block.getByRole("button", { name: "Open beside" })
  const output = block.locator("[data-run-output]")
  const grid = output.locator('[data-slot="terminal-grid"]')

  const startRun = async (): Promise<string> => {
    const run = await settledCentre(block.locator("[data-run-button]"), abort, "Run")
    await page.mouse.click(run.x, run.y)
    await waitFor(
      () => block.getAttribute("data-run-state"),
      (state) => state === "running",
      abort,
      "the run to start",
    )
    await waitFor(
      async () => ((await grid.count()) > 0 ? grid.innerText() : ""),
      (text) => /^printed\s*$/m.test(text),
      abort,
      "the run to print",
    )
    const terminal = (await client.window.listTerminals()).items.find(
      (each) =>
        each.kind === "run" && each.sessionId === chatId && each.state === "running",
    )
    assert.ok(terminal, "the gateway lists the running run")
    return terminal.terminalId
  }
  const runEnds = () =>
    waitFor(
      () => block.getAttribute("data-run-state"),
      (state) => state === "exited",
      abort,
      "the run to end",
    )
  const interrupt = (terminalId: string) =>
    client.window.writeTerminal({
      terminalId,
      data: Buffer.from([3]).toString("base64"),
    })

  const endsWithPointerOn = async (
    terminalId: string,
    button: Locator,
    name: string,
    end: (terminalId: string) => Promise<unknown>,
    pointerOn = button,
  ): Promise<Place> => {
    const place = await settledCentre(button, abort, name)
    const pointer = await centre(pointerOn, "the button to press")
    await page.mouse.move(pointer.x, pointer.y)
    const places = await followEveryFrame(button)
    await end(terminalId)
    await runEnds()
    const moved = (await places()).map((after) =>
      Math.max(Math.abs(after.x - place.x), Math.abs(after.y - place.y)),
    )
    assert.ok(
      Math.max(...moved) <= PLACE_TOLERANCE,
      `${name} stays under the pointer as the run ends, moved ${Math.max(...moved)}px`,
    )
    return place
  }

  const runUnderPointer = async (
    on: Locator,
    end: (terminalId: string) => Promise<unknown>,
  ) => {
    const terminalId = await startRun()
    const place = await endsWithPointerOn(terminalId, beside, "Open beside", end, on)
    return { terminalId, place }
  }

  const clickPointer = async () => {
    await page.mouse.down()
    await page.mouse.up()
  }
  const first = await runUnderPointer(
    block.getByRole("button", { name: "Stop" }),
    clickPointer,
  )
  const whole = await output.boundingBox()
  const noticeLeaves = await missPointerLeaves(page)
  await page.getByRole("textbox", { name: "Message" }).first().hover()
  await waitFor(
    async () => ({ box: await output.boundingBox(), grid: await grid.boundingBox() }),
    ({ box, grid: drawn }) =>
      Boolean(
        whole && box && drawn && box.height < whole.height && box.height < drawn.height,
      ),
    abort,
    "the box to fit its printed rows once the pointer leaves",
  )
  await noticeLeaves()
  await waitFor(
    () => centre(beside),
    (place) => place.y - first.place.y > PLACE_TOLERANCE,
    abort,
    "the box shrinking to move Open beside down",
  )

  const leftRunning = await startRun()
  await page.getByRole("textbox", { name: "Message" }).first().hover()
  await interrupt(leftRunning)
  await runEnds()
  await waitFor(
    async () => ({ box: await output.boundingBox(), grid: await grid.boundingBox() }),
    ({ box, grid: drawn }) => Boolean(box && drawn && box.height < drawn.height),
    abort,
    "the box to fit when the run ends after the pointer left, with no further move",
  )

  const overOther = await startRun()
  await endsWithPointerOn(overOther, otherRun, "Run on the other block", interrupt)
  await page.getByRole("textbox", { name: "Message" }).first().hover()

  const second = await runUnderPointer(beside, interrupt)
  assert.notEqual(second.terminalId, first.terminalId, "Run again started a new run")
  await clickPointer()
  await waitFor(
    () => page.locator(".workspace-terminal-pane").count(),
    (count) => count === 1,
    abort,
    "a click where Open beside was to open the terminal",
  )

  for (const terminalId of [first.terminalId, leftRunning, overOther, second.terminalId])
    await client.window.closeTerminal({ terminalId }).catch(() => undefined)
  assert.deepEqual(opened.errors(), [])
}
