import assert from "node:assert/strict"
import type { Locator, Page } from "playwright"
import type { PersonClient, WindowEngine } from "../../src/api.ts"
import { waitFor, type CheckContext } from "../../src/index.ts"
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
].join("\n")
const FRAMES_AFTER_END = 20
const PLACE_TOLERANCE = 0.5
const END_TOLERANCE = 2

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
  const before = await client.conversation.read(chatId)
  const seen = new Set(before.messages.map((message) => message.executionId))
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
    () => client.conversation.read(chatId),
    (view) =>
      view.messages.some(
        (message) => !seen.has(message.executionId) && message.status === "completed",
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

async function centre(button: Locator): Promise<Place> {
  const box = await button.boundingBox()
  assert.ok(box, "Open Beside is drawn")
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 }
}

async function centreAtEnd(button: Locator): Promise<{ place: Place; fromEnd: number }> {
  return button.evaluate((element) => {
    const chat = element.closest(".workspace-transcript")
    if (!chat) throw new Error("Open Beside is not in a chat")
    const box = element.getBoundingClientRect()
    return {
      place: { x: box.x + box.width / 2, y: box.y + box.height / 2 },
      fromEnd: chat.scrollHeight - chat.scrollTop - chat.clientHeight,
    }
  })
}

async function settledCentre(button: Locator, abort: AbortSignal): Promise<Place> {
  let last: Place | null = null
  return waitFor(
    async () => {
      const { place, fromEnd } = await centreAtEnd(button)
      const still = last !== null && last.x === place.x && last.y === place.y
      last = place
      return { place, fromEnd, still }
    },
    ({ fromEnd, still }) => still && fromEnd < END_TOLERANCE,
    abort,
    "Open Beside to stand still with the chat at its end",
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
    1,
  )
  const block = blocks.first()
  const beside = block.getByRole("button", { name: "Open Beside" })
  const output = block.locator("[data-run-output]")
  const grid = output.locator('[data-slot="terminal-grid"]')

  const startRun = async (): Promise<string> => {
    await block.locator("[data-run-button]").click()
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
    const terminal = (await client.terminals.list()).find(
      (each) =>
        each.kind === "run" && each.conversationId === chatId && each.state === "running",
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
    client.terminals.input(terminalId, new Uint8Array([3]))

  const runUnderPointer = async (
    on: Locator,
    end: (terminalId: string) => Promise<unknown>,
  ) => {
    const terminalId = await startRun()
    const place = await settledCentre(beside, abort)
    const pointer = await centre(on)
    await page.mouse.move(pointer.x, pointer.y)
    const places = await followEveryFrame(beside)
    await end(terminalId)
    await runEnds()
    const moved = (await places()).map((after) =>
      Math.max(Math.abs(after.x - place.x), Math.abs(after.y - place.y)),
    )
    assert.ok(
      Math.max(...moved) <= PLACE_TOLERANCE,
      `Open Beside stays under the pointer as the run ends, moved ${Math.max(...moved)}px`,
    )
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
  const fitted = await settledCentre(beside, abort)
  assert.ok(
    fitted.y - first.place.y > PLACE_TOLERANCE,
    `the box shrinking moves Open Beside down, moved ${fitted.y - first.place.y}px`,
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

  const second = await runUnderPointer(beside, interrupt)
  assert.notEqual(second.terminalId, first.terminalId, "Run again started a new run")
  await clickPointer()
  await waitFor(
    () => page.locator(".workspace-terminal-pane").count(),
    (count) => count === 1,
    abort,
    "a click where Open Beside was to open the terminal",
  )

  for (const terminalId of [first.terminalId, leftRunning, second.terminalId])
    await client.terminals.close(terminalId).catch(() => undefined)
  assert.deepEqual(opened.errors(), [])
}
