import type { BrowserContext, Page, WebSocketRoute } from "playwright"
import agentsDescribed from "../../../../protocol/defaults/agents-described.json" with { type: "json" }
import { gatewayHost } from "../../src/desktop-host.mjs"
import { loadProductShapes } from "../../src/person.ts"
import { vaultStatus } from "./vault.ts"

export type RpcResponse =
  | { readonly ok: true; readonly payload: unknown }
  | {
      readonly ok: false
      readonly error: { readonly code: string; readonly message: string }
    }

export type ScriptedGatewayHandler = (
  method: string,
  params: Record<string, unknown>,
  socket: WebSocketRoute,
  emitEvent: (event: string, payload: unknown) => void,
) => RpcResponse | Promise<RpcResponse> | undefined

export type ScriptedGatewayOptions = {
  readonly now: () => number
  readonly methods?: readonly string[]
  readonly conversations?: readonly Record<string, unknown>[]
  readonly handle?: ScriptedGatewayHandler
  readonly desktopHost?: boolean
  readonly beforeGoto?: (page: Page) => Promise<void>
  readonly remotes?: readonly { readonly url: RegExp; readonly gatewayId: string }[]
}

const AGENTS_LIST = {
  defaultAgent: "claude",
  nativeHooks: { claude: "off", codex: "off" },
  launchSources: [],
  runtimes: [],
  catalog: { revision: 1, source: "baseline", overrideState: "none" },
  snapshotId: 1,
  gatewayEpoch: "0".repeat(32),
  agents: [
    {
      agent: "claude",
      launchSource: "default",
      defaultModel: "claude-sonnet-5",
      models: [
        {
          modelId: "claude-sonnet-5",
          displayName: "Claude Sonnet 5",
          maxContextWindowTokens: 200000,
          reasoning: true,
          imageInput: true,
          effortLevels: [],
          fastMode: false,
          approvalModes: [
            {
              id: "ask",
              name: "Provider asks",
              description: "The provider requests approval where required.",
            },
          ],
        },
      ],
    },
  ],
}

const DEFAULT_METHODS = [
  "server.health",
  "auth.session",
  "workspace.publish",
  "conversation.subscribeList",
  "conversation.unsubscribe",
  "conversation.read",
  "conversation.subscribe",
  "conversation.answer",
  "agents.subscribe",
  "agents.unsubscribe",
  "credential.list",
  "credential.revoke",
  "channel.list",
  "mcpServers.list",
  "terminal.list",
  "agents.describe",
  "agents.list",
  "voice.status",
  "share.received",
  "share.candidates",
  "org.linkStatus",
  "budget.list",
  "pairing.pending",
  "pairing.create",
  "pairing.cancel",
  "pairing.approve",
  "pairing.setLinking",
  "pairing.setTunnel",
  "pairing.tunnel",
  "vault.status",
]

function grant(action: string) {
  return {
    action,
    resource: { organizationId: "personal", id: "gateway" },
  }
}

export function makeSessionReady(
  methods: readonly string[] = DEFAULT_METHODS,
  gatewayId = "gateway",
) {
  return {
    version: 1,
    gatewayId,
    buildVersion: "0.2.1",
    principalId: "owner",
    organizationId: "personal",
    membershipId: "membership",
    credentialId: "owner-credential",
    audienceId: "gateway",
    expiresAt: 2_000_000_000,
    grants: [grant("conversation.read"), grant("credential.manage")],
    complete: true,
    methods: [...methods],
  }
}

export async function openScriptedGatewayPage(
  basePage: Page,
  options: ScriptedGatewayOptions,
): Promise<{
  readonly page: Page
  readonly pageErrors: string[]
  readonly consoleErrors: string[]
  readonly close: () => Promise<void>
}> {
  const baseUrl = new URL("/desktop.html", basePage.url())
  baseUrl.searchParams.set("gateway", "1")
  const context: BrowserContext = basePage.context()
  const page = await context.newPage()
  const pageErrors: string[] = []
  const consoleErrors: string[] = []
  page.on("pageerror", (error) => pageErrors.push(error.message))
  page.on("console", (msg) => {
    if (msg.type() === "error" && !msg.text().includes("favicon"))
      consoleErrors.push(msg.text())
  })

  let subscriptions = 1_000_000
  const { checkedAnswer, checkedEvent, productMethodResults } = await loadProductShapes()
  const unknown = (options.methods ?? []).filter(
    (method) => !Object.hasOwn(productMethodResults, method),
  )
  if (unknown.length > 0)
    throw new Error(
      `the scripted gateway offers methods the product does not have: ${unknown.join(", ")}`,
    )
  const wireMistake = (error: unknown) => {
    const reason = `the scripted gateway sent what the real one never would: ${
      error instanceof Error ? error.message : String(error)
    }`
    pageErrors.push(reason)
    console.error(reason)
    void page.close({ reason })
  }

  const okJson = (route: import("playwright").Route) =>
    route.fulfill({ status: 200, contentType: "application/json", body: "{}" })

  await page.route("**/browser/check", okJson)
  await page.route("**/browser/login", okJson)
  const serve =
    (sessionReady: ReturnType<typeof makeSessionReady>) => (socket: WebSocketRoute) => {
      let publication: { windowId: string; revision: number } | undefined
      let seq = 1
      const nonce = `eval-${options.now()}`

      const answer = (id: string, method: string, response: RpcResponse) => {
        try {
          if (response.ok) checkedAnswer(method, response.payload)
        } catch (error) {
          wireMistake(error)
          return
        }
        try {
          socket.send(JSON.stringify({ type: "res", id, ...response }))
        } catch {
          return
        }
      }

      const emitEvent = (event: string, payload: unknown) => {
        try {
          checkedEvent(event, payload)
        } catch (error) {
          wireMistake(error)
          return
        }
        seq += 1
        socket.send(
          JSON.stringify({
            type: "event",
            event,
            seq,
            stateVersion: 0,
            payload,
          }),
        )
      }

      socket.send(
        JSON.stringify({
          type: "event",
          event: "session.challenge",
          seq: 1,
          stateVersion: 0,
          payload: { minVersion: 1, maxVersion: 1, nonce, expiresAt: 2_000_000_000 },
        }),
      )

      socket.onMessage((raw) => {
        let frame: { id?: string; method?: string; params?: Record<string, unknown> }
        try {
          frame = JSON.parse(String(raw))
        } catch {
          return
        }
        if (!frame || typeof frame.id !== "string" || typeof frame.method !== "string")
          return
        const params = frame.params ?? {}

        if (frame.method === "session.authenticate") {
          const matches = params.nonce === nonce
          socket.send(
            JSON.stringify(
              matches
                ? { type: "res", id: frame.id, ok: true, payload: sessionReady }
                : {
                    type: "res",
                    id: frame.id,
                    ok: false,
                    error: { code: "unauthorized", message: "nonce" },
                  },
            ),
          )
          return
        }

        const method = frame.method
        const id = frame.id
        const custom = options.handle?.(method, params, socket, emitEvent)
        if (custom !== undefined) {
          if (custom instanceof Promise) {
            void custom
              .then((resolved) => answer(id, method, resolved))
              .catch((error: unknown) =>
                answer(id, method, {
                  ok: false,
                  error: {
                    code: "internal_error",
                    message: error instanceof Error ? error.message : String(error),
                  },
                }),
              )
          } else {
            answer(id, method, custom)
          }
          return
        }

        let result: RpcResponse
        if (frame.method === "server.health") {
          result = {
            ok: true,
            payload: { ok: true, runtimeStatus: "ready", uptimeMs: 1 },
          }
        } else if (frame.method === "workspace.publish") {
          const windowId = String(params.windowId ?? "")
          const revision = Number(params.revision ?? 0)
          const held =
            publication?.windowId === windowId ? publication.revision : undefined
          const applied = held === undefined || revision >= held
          if (applied) publication = { windowId, revision }
          result = { ok: true, payload: { revision: applied ? revision : held, applied } }
        } else if (frame.method === "conversation.subscribeList") {
          subscriptions += 1
          const subscriptionId = String(subscriptions)
          answer(id, method, { ok: true, payload: { subscriptionId } })
          emitEvent("conversation.listed", {
            subscriptionId,
            replace: true,
            conversations: options.conversations ?? [],
            removed: [],
            complete: true,
            serverNowMs: options.now(),
          })
          return
        } else if (frame.method === "conversation.unsubscribe") {
          result = {
            ok: true,
            payload: { subscriptionId: String(params.subscriptionId ?? "") },
          }
        } else if (frame.method === "auth.session") {
          result = { ok: true, payload: sessionReady }
        } else if (frame.method === "channel.list") {
          result = { ok: true, payload: { channels: [], complete: true } }
        } else if (frame.method === "mcpServers.list") {
          result = {
            ok: true,
            payload: { complete: true, revision: "eval-fixture", servers: [] },
          }
        } else if (frame.method === "terminal.list") {
          result = { ok: true, payload: { terminals: [] } }
        } else if (frame.method === "agents.describe") {
          result = { ok: true, payload: agentsDescribed }
        } else if (frame.method === "agents.list") {
          result = { ok: true, payload: AGENTS_LIST }
        } else if (frame.method === "agents.subscribe") {
          subscriptions += 1
          const subscriptionId = String(subscriptions)
          answer(id, method, { ok: true, payload: { subscriptionId } })
          emitEvent("agents.listed", { subscriptionId, catalog: AGENTS_LIST })
          return
        } else if (frame.method === "agents.unsubscribe") {
          result = {
            ok: true,
            payload: { subscriptionId: String(params.subscriptionId ?? "") },
          }
        } else if (frame.method === "remote.list") {
          result = { ok: true, payload: { items: [] } }
        } else if (frame.method === "voice.status") {
          result = { ok: true, payload: { keySaved: false, model: "gpt-realtime" } }
        } else if (frame.method === "share.received") {
          result = { ok: true, payload: { shares: [], serverNowMs: options.now() } }
        } else if (frame.method === "share.candidates") {
          result = { ok: true, payload: { people: [], teams: [], complete: true } }
        } else if (frame.method === "org.linkStatus") {
          result = { ok: true, payload: {} }
        } else if (frame.method === "budget.list") {
          result = { ok: true, payload: { revision: 0, limits: [] } }
        } else if (frame.method === "credential.list") {
          result = { ok: true, payload: { credentials: [] } }
        } else if (frame.method === "vault.status") {
          result = { ok: true, payload: vaultStatus("unlocked") }
        } else {
          result = {
            ok: false,
            error: { code: "invalid_request", message: `unhandled ${frame.method}` },
          }
        }
        answer(id, method, result)
      })
    }
  await page.routeWebSocket(
    /\/(?:browser\/)?session(?:\?|$)/,
    serve(makeSessionReady(options.methods)),
  )
  for (const remote of options.remotes ?? [])
    await page.routeWebSocket(
      remote.url,
      serve(makeSessionReady(options.methods, remote.gatewayId)),
    )

  await page.setViewportSize({ width: 1280, height: 900 })
  if (options.desktopHost) {
    await page.addInitScript(gatewayHost, {
      endpoint: baseUrl.origin.replace(/^http/, "ws"),
      credential: "eval-scripted-token",
    })
  }
  await options.beforeGoto?.(page)
  await page.goto(baseUrl.href)

  return {
    page,
    pageErrors,
    consoleErrors,
    close: async () => {
      await page.close()
    },
  }
}
