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

async function settledCentre(button: Locator, abort: AbortSignal): Promise<Place> {
  let last: Place | null = null
  return waitFor(
    async () => {
      const place = await centre(button)
      const still = last !== null && last.x === place.x && last.y === place.y
      last = place
      return { place, still }
    },
    ({ still }) => still,
    abort,
    "Open Beside to stand still",
  ).then(({ place }) => place)
}

async function placesAfterEnd(button: Locator, abort: AbortSignal): Promise<Place[]> {
  const places: Place[] = []
  await waitFor(
    async () => places.push(await centre(button)),
    (count) => count >= FRAMES_AFTER_END,
    abort,
    "Open Beside to be followed after the run ends",
  )
  return places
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

  const runUnderPointer = async () => {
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
    const place = await settledCentre(beside, abort)
    await page.mouse.move(place.x, place.y)
    const terminal = (await client.terminals.list()).find(
      (each) =>
        each.kind === "run" && each.conversationId === chatId && each.state === "running",
    )
    assert.ok(terminal, "the gateway lists the running run")
    await client.terminals.input(terminal.terminalId, new Uint8Array([3]))
    await waitFor(
      () => block.getAttribute("data-run-state"),
      (state) => state === "exited",
      abort,
      "the run to end",
    )
    const moved = (await placesAfterEnd(beside, abort)).map((after) =>
      Math.max(Math.abs(after.x - place.x), Math.abs(after.y - place.y)),
    )
    assert.ok(
      Math.max(...moved) <= PLACE_TOLERANCE,
      `Open Beside stays under the pointer as the run ends, moved ${Math.max(...moved)}px`,
    )
    return { terminalId: terminal.terminalId, place }
  }

  const first = await runUnderPointer()
  const whole = await output.boundingBox()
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
  const fitted = await settledCentre(beside, abort)
  assert.ok(
    fitted.y - first.place.y > PLACE_TOLERANCE,
    "the chat is at its end, where the box shrinking moves Open Beside",
  )

  const second = await runUnderPointer()
  assert.notEqual(second.terminalId, first.terminalId, "Run again started a new run")
  await page.mouse.down()
  await page.mouse.up()
  await waitFor(
    () => page.locator(".workspace-terminal-pane").count(),
    (count) => count === 1,
    abort,
    "a click where Open Beside was to open the terminal",
  )

  for (const { terminalId } of [first, second])
    await client.terminals.close(terminalId).catch(() => undefined)
  assert.deepEqual(opened.errors(), [])
}
