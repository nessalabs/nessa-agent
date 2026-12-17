import assert from "node:assert/strict"
import { createHash } from "node:crypto"
import { createServer } from "node:http"
import type { AddressInfo } from "node:net"
import { gateway, mock, story } from "../../src/index.ts"
import { routeSourceModules } from "../pages/source-modules.ts"

const CONTROLS = [
  "complete",
  "corrupt",
  "truncated",
  "remove-during-fetch",
  "remove-during-digest",
  "remove-after-live",
  "two-mounts",
  "later-complete",
  "later-concurrent",
  "later-corrupt",
  "later-truncated",
  "later-replaced",
] as const

type Control = (typeof CONTROLS)[number]

const MCP_SOURCES = [
  "src/desktop/widgets/app/application/bridge.ts",
  "packages/nessa-client/src/transport/mcp-resource-fetch.ts",
  "packages/nessa-client/src/presentation/mcp-apps-api.ts",
  "src/desktop/widgets/app/fixture/fixture-plugin.ts",
  "src/desktop/widgets/app/model/sandbox-methods.ts",
] as const

async function readFixtureInBrowser(input: {
  readonly control: Control
  readonly ticket: string
  readonly expected: { readonly size: number; readonly sha256: string }
  readonly url: string
}) {
  const loadBrowserModule = (specifier: string) => import(specifier)
  const modules = await loadBrowserModule("/__eval-source-modules.js")
  const { createAppBridge } = modules.m0
  const { fetchMcpResource } = modules.m1
  const { createMcpAppsApi } = modules.m2
  const { fixtureCall } = modules.m3
  const { sandboxMethods } = modules.m4
  let bridge: {
    remove(): void
    view(): { lifecycle: { kind: string } }
    receive(event: unknown): void
  }
  const reading: Promise<unknown>[] = []
  let apiAccepted = false
  let acceptances = 0
  let viewCallbacks = 0
  let callbacksBeforeLater: number | null = null
  let callbacksAfterLater: number | null = null
  let canceled = false
  let errorKind: string | null = null
  const api = createMcpAppsApi(
    {
      request() {
        throw new Error("fixture does not use RPC")
      },
    } as never,
    fetchMcpResource(input.url, (url: string, init?: RequestInit) => {
      const promise = fetch(url, init)
      if (input.control === "remove-during-fetch") setTimeout(() => bridge.remove(), 0)
      return promise
    }),
    () => crypto.randomUUID(),
    (ms: number, elapsed: () => void) => {
      const handle = setTimeout(elapsed, ms)
      return () => clearTimeout(handle)
    },
  )
  const digest = crypto.subtle.digest
  if (input.control === "remove-during-digest") {
    crypto.subtle.digest = function (
      this: SubtleCrypto,
      ...args: Parameters<typeof digest>
    ) {
      bridge.remove()
      return Reflect.apply(digest, this, args)
    } as typeof digest
  }
  try {
    const call = fixtureCall("synthetic-resource-session")
    const bridgeOptions = {
      place: "inline" as const,
      server: "synthetic",
      call,
      context: {
        theme: "light" as const,
        locale: "en-US",
        size: { width: 400, height: 300 },
        safeArea: { top: 0, right: 0, bottom: 0, left: 0 },
      },
      ports: {
        newId: () => crypto.randomUUID(),
        sandbox: { url: `${location.origin}/proxy.html`, origin: location.origin },
        hostInfo: { name: "Synthetic", version: "test" },
        calls: { read: () => ({ kind: "missing" as const }), subscribe: () => () => {} },
        timers: {
          after: (ms: number, elapsed: () => void) => {
            const handle = setTimeout(elapsed, ms)
            return () => clearTimeout(handle)
          },
        },
        page: () => ({ styles: {}, timeZone: "UTC", platform: "desktop" as const }),
        server: {
          readResource(_address: unknown, uri: string, signal: AbortSignal) {
            signal.addEventListener(
              "abort",
              () => {
                canceled = true
              },
              { once: true },
            )
            const token =
              reading.length === 0
                ? input.ticket
                : String(reading.length).padStart(43, "V")
            const result = api.fetchResource(token, input.expected, { signal }).then(
              (bytes: Uint8Array) => {
                apiAccepted = true
                acceptances += 1
                return {
                  kind: "ok" as const,
                  result: {
                    contents: [
                      {
                        uri,
                        mimeType: "text/html;profile=mcp-app",
                        text: new TextDecoder().decode(bytes),
                        _meta: { ui: {} },
                      },
                    ],
                  },
                }
              },
              (error: { code?: string }) => {
                errorKind =
                  error.code &&
                  ["integrity", "aborted", "unreachable", "timeout"].includes(error.code)
                    ? error.code
                    : "other"
                return { kind: "failed" as const }
              },
            )
            reading.push(result)
            return result
          },
          release: async () => {},
          callTool: async () => ({ kind: "failed" as const }),
          callWithin: 1000,
        },
      },
      post() {},
      host: { open() {}, close() {} },
      onView() {
        viewCallbacks += 1
      },
    }
    const initialize = (mounted: typeof bridge) => {
      if (mounted.view().lifecycle.kind !== "proxy") return
      mounted.receive({
        kind: "notification",
        notification: { method: sandboxMethods.proxyReady },
      })
      mounted.receive({
        kind: "request",
        id: 1,
        request: {
          method: "ui/initialize",
          initialize: { protocolVersion: "2026-01-26", appName: "Synthetic" },
        },
      })
      mounted.receive({
        kind: "notification",
        notification: { method: "ui/notifications/initialized" },
      })
    }
    bridge = createAppBridge(bridgeOptions as never)
    let second =
      input.control === "two-mounts" ? createAppBridge(bridgeOptions as never) : null
    await Promise.all(reading)
    await Promise.resolve()
    for (const mounted of [bridge, second].filter(Boolean)) initialize(mounted!)
    if (input.control.startsWith("later-")) {
      callbacksBeforeLater = viewCallbacks
      for (
        let index = 0;
        index < (input.control === "later-concurrent" ? 2 : 1);
        index += 1
      ) {
        bridge.receive({
          kind: "request",
          id: `later-${index}`,
          request: { method: "resources/read", uri: call.resourceUri },
        })
      }
      await Promise.all(reading)
      await Promise.resolve()
      callbacksAfterLater = viewCallbacks
      if (input.control === "later-replaced") {
        bridge.remove()
        second = createAppBridge(bridgeOptions as never)
        await Promise.all(reading)
        await Promise.resolve()
        initialize(second)
      }
    }
    if (["remove-after-live", "two-mounts"].includes(input.control)) bridge.remove()
    return {
      apiAccepted,
      acceptances,
      callbacksBeforeLater,
      callbacksAfterLater,
      canceled,
      state: bridge.view().lifecycle.kind,
      errorKind,
      secondState: second?.view().lifecycle.kind ?? null,
    }
  } finally {
    crypto.subtle.digest = digest
  }
}

export default story(
  {
    rule: "MCPHOST-001",
    scenario: "mcp-resource-read-integrity-and-mount-cancellation",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people }) => {
    const baseWindow = await people.owner.window("chromium")
    const origin = new URL(baseWindow.page.url()).origin
    const blankUrl = `${origin}/mcp-resource-read-integrity-eval`
    await baseWindow.page.context().grantPermissions(["local-network-access"], { origin })

    for (const control of CONTROLS) {
      const body = Buffer.from(`<html><body>${"synthetic ".repeat(64)}</body></html>`)
      const ticket = "T".repeat(43)
      const responseBody = (later: boolean) =>
        control === "corrupt" || (control === "later-corrupt" && later)
          ? Buffer.from(body.map((byte, index) => (index === 15 ? byte ^ 1 : byte)))
          : control === "truncated" || (control === "later-truncated" && later)
            ? body.subarray(0, body.length - 1)
            : body

      const server = createServer((request, response) => {
        const served = responseBody(request.headers["x-nessa-resource-ticket"] !== ticket)
        response.setHeader("Access-Control-Allow-Origin", origin)
        response.setHeader("Access-Control-Allow-Headers", "x-nessa-resource-ticket")
        if (request.method === "OPTIONS") {
          response.writeHead(204)
          response.end()
          return
        }
        response.writeHead(200, {
          "Content-Type": "text/html",
          "Content-Length": served.length,
        })
        if (control === "remove-during-fetch") {
          response.write(served.subarray(0, 1))
          const timer = setTimeout(() => response.end(served.subarray(1)), 500)
          response.on("close", () => clearTimeout(timer))
        } else {
          response.end(served)
        }
      })
      await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve))
      const port = (server.address() as AddressInfo).port
      const page = await baseWindow.page.context().newPage()
      const pageErrors: string[] = []
      const consoleErrors: string[] = []
      page.on("pageerror", (error) => pageErrors.push(error.message))
      page.on("console", (msg) => {
        if (msg.type() !== "error") return
        const text = msg.text()
        if (text.includes("favicon") || text.includes("ERR_ABORTED")) return
        consoleErrors.push(text)
      })

      try {
        await page.route(blankUrl, (route) =>
          route.fulfill({
            contentType: "text/html",
            body: "<!doctype html><html></html>",
          }),
        )
        await routeSourceModules(page, origin, MCP_SOURCES)
        await page.goto(blankUrl)
        const outcome = await page.evaluate(readFixtureInBrowser, {
          control,
          ticket,
          expected: {
            size: body.length,
            sha256: createHash("sha256").update(body).digest("hex"),
          },
          url: `http://127.0.0.1:${port}/mcp-resources`,
        })

        if (control === "complete") {
          assert.equal(outcome.apiAccepted, true)
          assert.equal(outcome.state, "live")
        }
        if (control === "corrupt" || control === "truncated") {
          assert.equal(outcome.apiAccepted, false)
          assert.equal(outcome.errorKind, "integrity")
        }
        if (control.startsWith("remove-")) {
          assert.equal(outcome.canceled, true)
        }
        if (control === "two-mounts") {
          assert.equal(outcome.secondState, "live")
        }
        if (control.startsWith("later-")) {
          assert.equal(
            outcome.callbacksAfterLater,
            outcome.callbacksBeforeLater,
            "resources/read must not republish already-live view",
          )
          if (control === "later-concurrent") assert.equal(outcome.acceptances, 3)
          if (control === "later-corrupt" || control === "later-truncated") {
            assert.equal(outcome.acceptances, 1)
            assert.equal(outcome.errorKind, "integrity")
          }
          if (control === "later-replaced") assert.equal(outcome.secondState, "live")
        }
        assert.deepEqual(pageErrors, [], `${control} pageErrors`)
        assert.deepEqual(consoleErrors, [], `${control} consoleErrors`)
      } finally {
        await page.close()
        server.closeAllConnections()
        await new Promise<void>((resolve) => server.close(() => resolve()))
      }
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
