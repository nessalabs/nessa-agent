import assert from "node:assert/strict"
import type { Locator, Page, Route, WebSocketRoute } from "playwright"
import type { CheckContext, Window, WindowEngine } from "../../src/api.ts"
import { waitFor } from "../../src/index.ts"
import { chat, openChat } from "../../turns/pages/chat.ts"
import { seedConversation } from "../../turns/turns.ts"

export const STEP_MS = 15_000

async function refuseSendOnce(page: Page, prompt: string): Promise<() => number> {
  let refused = 0
  await page.context().routeWebSocket(/.*/, (socket: WebSocketRoute) => {
    const server = socket.connectToServer()
    socket.onMessage((message) => {
      const frame = typeof message === "string" ? parse(message) : undefined
      if (refused === 0 && isRequest(frame) && sends(frame, prompt)) {
        refused += 1
        socket.send(
          JSON.stringify({
            type: "res",
            id: frame.id,
            ok: false,
            error: {
              code: "agent_not_configured",
              message: "claude is not set up",
              applied: "no",
            },
          }),
        )
        return
      }
      server.send(message)
    })
    server.onMessage((message) => socket.send(message))
  })
  return () => refused
}

function parse(text: string): unknown {
  try {
    return JSON.parse(text)
  } catch {
    return undefined
  }
}

function isRequest(frame: unknown): frame is { id: string; method: string } {
  return (
    typeof frame === "object" &&
    frame !== null &&
    typeof (frame as { id?: unknown }).id === "string" &&
    typeof (frame as { method?: unknown }).method === "string"
  )
}

function sends(frame: { method: string }, text: string): boolean {
  return frame.method === "sessions.send" && JSON.stringify(frame).includes(text)
}

async function claudeReads(page: Page, readiness: string): Promise<() => number> {
  let reads = 0
  await page.route("**/onboarding/agents", (route: Route) => {
    reads += 1
    return route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({ agents: [{ id: "claude", readiness }] }),
    })
  })
  return () => reads
}

export type RefusedSetup = {
  readonly window: Window
  readonly pane: Locator
  readonly card: Locator
  readonly title: Locator
  readonly reads: () => number
}

async function hostOpensSignIn(page: Page, opens: boolean): Promise<void> {
  await page.addInitScript((answer: boolean) => {
    type Internals = { invoke(command: string, ...rest: unknown[]): Promise<unknown> }
    const wrap = (internals: Internals): Internals => {
      const invoke = internals.invoke.bind(internals)
      internals.invoke = (command, ...rest) =>
        command === "provider_login_available"
          ? Promise.resolve(answer)
          : invoke(command, ...rest)
      return internals
    }
    const held = window as unknown as { __TAURI_INTERNALS__?: Internals }
    if (held.__TAURI_INTERNALS__) {
      wrap(held.__TAURI_INTERNALS__)
      return
    }
    let kept: Internals | undefined
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      configurable: true,
      get: () => kept,
      set: (value: Internals) => {
        kept = wrap(value)
      },
    })
  }, opens)
}

export async function refusedClaudeSetup(
  { world, people, abort }: CheckContext,
  readiness: string,
  expectedTitle: string,
  opensSignIn?: boolean,
  engine: WindowEngine = "chromium",
): Promise<RefusedSetup> {
  const prompt = `message refused while claude is ${readiness}`
  const client = await people.owner.app()
  const { conversationId } = await seedConversation(
    client,
    (turn) => world.agent("claude").queueTurn(turn),
    "claude",
    `seed ${readiness} chat`,
    abort,
  )
  const window = await people.owner.window(engine, { host: "desktop" })
  const { page } = window
  const reads = await claudeReads(page, readiness)
  const refusals = await refuseSendOnce(page, prompt)
  if (opensSignIn !== undefined) await hostOpensSignIn(page, opensSignIn)
  await page.reload()
  await page.setViewportSize({ width: 1000, height: 760 })
  const dock = await openChat(page, conversationId)
  await dock.getByRole("textbox", { name: "Message" }).fill(prompt)
  await dock.getByRole("button", { name: "Send" }).click({ timeout: STEP_MS })
  const pane = page.locator(chat.focusedPane)
  const card = pane.locator('section[aria-label="Claude setup"] .agent-mark-card')
  const title = card.locator("h3")
  await waitFor(
    async () =>
      (await card.count()) > 0
        ? ((await title.textContent({ timeout: 1_000 }).catch(() => "")) ?? "")
        : "",
    (text) => text === expectedTitle,
    abort,
    `the setup card to say ${expectedTitle}`,
  )
  assert.equal(refusals(), 1, "the window's send was refused once")
  assert.equal(await card.locator(".agent-mark-card-mark svg").count(), 1)
  return { window, pane, card, title, reads }
}

export async function closeTakesItAway(
  setup: RefusedSetup,
  abort: AbortSignal,
): Promise<void> {
  await setup.card.getByRole("button", { name: "Close" }).click({ timeout: STEP_MS })
  await waitFor(
    () => setup.card.count(),
    (count) => count === 0,
    abort,
    "Close to take the card away",
  )
  assert.deepEqual(
    setup.window.errors().filter((error) => !error.includes("agent_not_configured")),
    [],
  )
}
