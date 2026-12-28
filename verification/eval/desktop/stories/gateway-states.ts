import assert from "node:assert/strict"
import type { Page, WebSocketRoute } from "playwright"
import startupRefusals from "../../../../src/host/startup-refusals.json" with { type: "json" }
import { gatewayHost } from "../../src/desktop-host.mjs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"

const FAKE_GATEWAY = "ws://127.0.0.1:7499"
const NO_GATEWAY = "ws://127.0.0.1:7498"
const SIGNED_OUT = "This window isn’t signed in to the local server."

const WORKSPACE_EMPTY = '.workspace-empty[role="status"]'
const WORKSPACE_EMPTY_TEXT =
  '.workspace-empty[role="status"] [data-slot="empty-state-title"]'
const WORKSPACE_EMPTY_RETRY = '.workspace-empty[role="status"] button'
const CHAT_AREA = ".workspace-chat"
const SESSION_ROW = "[data-session-row]"
const SAMPLE_ACCESSORY = "[data-sample-accessory]"
const STARTUP_SCREEN = "[data-nessa-startup-screen]"
const STARTUP_LINE = "[data-nessa-startup-line]"
const STARTUP_CODE = "[data-nessa-startup-code]"
const STARTUP_RESTART = '[data-nessa-startup-action="restart"]'
const STARTUP_QUIT = '[data-nessa-startup-action="quit"]'
const STARTUP_MARK = "[data-nessa-startup-mark]"

type Rect = {
  readonly left: number
  readonly top: number
  readonly right: number
  readonly bottom: number
}

type Scenario = {
  readonly name: string
  readonly endpoint: string | null
  readonly credential: string | null
  readonly says?: string
  readonly calm?: keyof typeof startupRefusals.code
  readonly credentialNeverAsked?: boolean
}

const SCENARIOS: readonly Scenario[] = [
  {
    name: "signed out: gateway refuses credential",
    endpoint: FAKE_GATEWAY,
    credential: "fixture-only",
    says: SIGNED_OUT,
  },
  {
    name: "host refuses credential",
    endpoint: FAKE_GATEWAY,
    credential: null,
    calm: "not-provisioned",
  },
  {
    name: "gateway is not ready yet",
    endpoint: null,
    credential: "fixture-only",
    calm: "not-ready",
    credentialNeverAsked: true,
  },
  {
    name: "no gateway listening",
    endpoint: NO_GATEWAY,
    credential: "fixture-only",
    calm: "not-listening",
  },
]

function inside(inner: Rect, outer: Rect): boolean {
  return (
    inner.left >= outer.left - 0.5 &&
    inner.top >= outer.top - 0.5 &&
    inner.right <= outer.right + 0.5 &&
    inner.bottom <= outer.bottom + 0.5
  )
}

function refuseCredential(socket: WebSocketRoute): void {
  socket.send(
    JSON.stringify({
      type: "event",
      event: "connection.challenged",
      seq: 1,
      stateVersion: 0,
      payload: {
        minVersion: 1,
        maxVersion: 1,
        nonce: "fixture",
        expiresAtSeconds: 2_000_000_000,
      },
    }),
  )
  socket.onMessage((raw) => {
    const frame = JSON.parse(String(raw)) as { id?: string; method?: string }
    if (frame.method !== "connection.authenticate") return
    socket.send(
      JSON.stringify({
        type: "res",
        id: frame.id,
        ok: false,
        error: { code: "not_signed_in", message: "not_signed_in" },
      }),
    )
    socket.close({
      code: 4001,
      reason: JSON.stringify({ code: "authentication_failed", retryable: false }),
    })
  })
}

async function measureState(page: Page) {
  return page.evaluate(
    ([
      empty,
      text,
      retry,
      chat,
      rows,
      sample,
      screen,
      line,
      code,
      restart,
      quit,
      mark,
    ]) => {
      const rect = (element: Element) => {
        const r = element.getBoundingClientRect()
        return { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
      }
      const onTop = (element: Element | null) => {
        if (!element) return false
        const r = element.getBoundingClientRect()
        return (
          document
            .elementFromPoint((r.left + r.right) / 2, (r.top + r.bottom) / 2)
            ?.closest("button") === element
        )
      }
      const status = document.querySelector(empty)
      const button = document.querySelector(retry)
      const area = document.querySelector(chat)
      const startup = document.querySelector(screen)
      const restartButton = document.querySelector(restart)
      const quitButton = document.querySelector(quit)
      const asked = (
        window as unknown as {
          __fakeHostAsked?: {
            load_gateway_endpoint: number
            load_surface_credential: number
          }
        }
      ).__fakeHostAsked ?? { load_gateway_endpoint: 0, load_surface_credential: 0 }
      return {
        text: document.querySelector(text)?.textContent ?? null,
        line: document.querySelector(line)?.textContent?.trim() ?? null,
        code: document.querySelector(code)?.textContent?.trim() ?? null,
        startup: startup ? rect(startup) : null,
        restart: restartButton ? rect(restartButton) : null,
        quit: quitButton ? rect(quitButton) : null,
        restartOnTop: onTop(restartButton),
        quitOnTop: onTop(quitButton),
        markPresent: Boolean(document.querySelector(mark)),
        status: status ? rect(status) : null,
        button: button ? rect(button) : null,
        buttonOnTop: onTop(button),
        chat: area ? rect(area) : null,
        viewport: { width: innerWidth, height: innerHeight },
        rows: document.querySelectorAll(rows).length,
        sample: document.querySelectorAll(sample).length,
        asked: { ...asked },
      }
    },
    [
      WORKSPACE_EMPTY,
      WORKSPACE_EMPTY_TEXT,
      WORKSPACE_EMPTY_RETRY,
      CHAT_AREA,
      SESSION_ROW,
      SAMPLE_ACCESSORY,
      STARTUP_SCREEN,
      STARTUP_LINE,
      STARTUP_CODE,
      STARTUP_RESTART,
      STARTUP_QUIT,
      STARTUP_MARK,
    ],
  )
}

export default story(
  {
    rule: "GWSTATE-001",
    scenario: "desktop-window-unreadable-gateway-states-and-try-again",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const origin = new URL(baseWindow.page.url()).origin
    const browser = baseWindow.page.context().browser()
    assert.ok(browser, "browser available for gateway state checks")

    for (const scenario of SCENARIOS) {
      const context = await browser.newContext({
        viewport: { width: 1440, height: 900 },
      })
      const pageErrors: string[] = []
      try {
        await context.routeWebSocket(`${FAKE_GATEWAY}/**`, refuseCredential)
        await context.addInitScript(gatewayHost, {
          endpoint: scenario.endpoint,
          credential: scenario.credential,
        })
        const page = await context.newPage()
        page.on("pageerror", (error) => pageErrors.push(`pageerror: ${error.message}`))
        const startupSentences: Readonly<Record<string, unknown>> = startupRefusals
        const startupSentence =
          scenario.calm && Object.hasOwn(startupSentences, scenario.calm)
            ? startupSentences[scenario.calm]
            : undefined
        const startupLog =
          typeof startupSentence === "string" ? startupSentence : undefined
        page.on("console", (message) => {
          if (message.type() !== "error") return
          if (
            scenario.endpoint === NO_GATEWAY &&
            /WebSocket connection to '.+\/connection' failed|Connecting to '.+\/connection' violates the following Content Security Policy/.test(
              message.text(),
            )
          )
            return
          if (startupLog !== undefined && message.text() === `[nessa] ${startupLog}`)
            return
          pageErrors.push(`console.error: ${message.text()}`)
        })

        await page.goto(`${origin}/desktop.html`)
        await waitFor(
          () =>
            page.locator(`${WORKSPACE_EMPTY}, ${SESSION_ROW}, ${STARTUP_SCREEN}`).count(),
          (count) => count > 0,
          abort,
          `${scenario.name}: state screen to appear`,
        )

        const measured = await measureState(page)
        assert.equal(measured.rows, 0, `${scenario.name}: no session rows listed`)
        assert.equal(measured.sample, 0, `${scenario.name}: no sample plugin drawn`)
        assert.ok(
          measured.asked.load_gateway_endpoint >= 1,
          `${scenario.name}: host endpoint must be asked`,
        )
        if (scenario.credentialNeverAsked) {
          assert.equal(
            measured.asked.load_surface_credential,
            0,
            `${scenario.name}: credential must not be asked while gateway is not ready`,
          )
        }

        if (scenario.calm) {
          assert.equal(
            measured.line,
            startupRefusals.line,
            `${scenario.name}: startup screen line`,
          )
          assert.equal(
            measured.code,
            startupRefusals.code[scenario.calm],
            `${scenario.name}: startup screen code`,
          )
          assert.equal(
            measured.markPresent,
            false,
            `${scenario.name}: avatar mark absent on startup screen`,
          )
          assert.ok(measured.startup, `${scenario.name}: startup screen present`)
          assert.ok(
            measured.startup.left <= 1 &&
              measured.startup.top <= 1 &&
              measured.startup.right >= measured.viewport.width - 1 &&
              measured.startup.bottom >= measured.viewport.height - 1,
            `${scenario.name}: startup screen covers viewport`,
          )
          assert.ok(
            measured.restart &&
              measured.restart.bottom - measured.restart.top >= 24 &&
              measured.restartOnTop,
            `${scenario.name}: Restart button visible and on top`,
          )
          assert.ok(
            measured.quit &&
              measured.quit.bottom - measured.quit.top >= 24 &&
              measured.quitOnTop,
            `${scenario.name}: Quit button visible and on top`,
          )
        } else {
          assert.equal(
            measured.startup,
            null,
            `${scenario.name}: signed-out window must not show startup screen`,
          )
          assert.equal(
            measured.text,
            scenario.says,
            `${scenario.name}: signed-out message`,
          )
          assert.ok(measured.status && measured.chat, `${scenario.name}: status in chat`)
          assert.ok(
            inside(measured.status, measured.chat),
            `${scenario.name}: status inside chat area`,
          )
          assert.ok(
            measured.button &&
              measured.button.bottom - measured.button.top >= 24 &&
              measured.buttonOnTop,
            `${scenario.name}: Try Again button visible and on top`,
          )

          const beforeAsks = measured.asked.load_gateway_endpoint
          await page.evaluate((emptySel) => {
            const win = window as unknown as { __statusLeft?: boolean }
            win.__statusLeft = false
            new MutationObserver(() => {
              if (!document.querySelector(emptySel)) win.__statusLeft = true
            }).observe(document.body, { childList: true, subtree: true })
          }, WORKSPACE_EMPTY)

          await page.locator(WORKSPACE_EMPTY_RETRY).first().click()
          await waitFor(
            () =>
              page.evaluate(
                () =>
                  (
                    window as unknown as {
                      __fakeHostAsked?: { load_gateway_endpoint?: number }
                    }
                  ).__fakeHostAsked?.load_gateway_endpoint ?? 0,
              ),
            (asked) => asked > beforeAsks,
            abort,
            `${scenario.name}: Try Again to ask host endpoint`,
          )
          await waitFor(
            () =>
              page.evaluate(
                () =>
                  (window as unknown as { __statusLeft?: boolean }).__statusLeft === true,
              ),
            (left) => left,
            abort,
            `${scenario.name}: Try Again to re-read index`,
          )
          await waitFor(
            () => page.locator(WORKSPACE_EMPTY).count(),
            (count) => count > 0,
            abort,
            `${scenario.name}: signed-out status to settle again after Try Again`,
          )
        }

        assert.deepEqual(
          pageErrors,
          [],
          `${scenario.name}: unexpected page errors: ${pageErrors.join("; ")}`,
        )
      } finally {
        await context.close()
      }
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
