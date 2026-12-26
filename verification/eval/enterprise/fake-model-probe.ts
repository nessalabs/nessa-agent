import assert from "node:assert/strict"
import { createHash, randomBytes } from "node:crypto"
import { mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { createServer, type IncomingMessage, type Server } from "node:http"
import type { AddressInfo } from "node:net"
import { tmpdir } from "node:os"
import { join } from "node:path"
import type { PersonClient, World } from "../src/index.ts"

export type ModelCallRecord = {
  readonly providerRequestId: string
  readonly credential: "known" | "unknown" | "missing"
  readonly account: string | null
  readonly fingerprint: string | null
}

export type ModelProviderHandle = {
  readonly url: string
  readonly anthropicUrl: string
  readonly openaiUrl: string
  readonly reportAccountsPath: string
  key(account: string): string
  lists(account: string, models: readonly string[]): void
  revoke(key: string): void
  seen(): readonly ModelCallRecord[]
  reportCosts(
    api: "anthropic" | "openai",
    scope: string,
    days: Readonly<Record<string, string>>,
  ): void
  close(): Promise<void>
}

function credentialOf(
  api: "anthropic" | "openai",
  headers: IncomingMessage["headers"],
): string | null {
  if (api === "anthropic" && typeof headers["x-api-key"] === "string") {
    return headers["x-api-key"]
  }
  const auth = headers.authorization
  const bearer = typeof auth === "string" ? /^Bearer\s+(.+)$/i.exec(auth) : null
  return bearer?.[1] ?? null
}

function readBody(req: IncomingMessage): Promise<string> {
  return new Promise((resolve, reject) => {
    const chunks: Buffer[] = []
    req.on("data", (chunk: Buffer) => chunks.push(chunk))
    req.on("end", () => resolve(Buffer.concat(chunks).toString("utf8")))
    req.on("error", reject)
  })
}

export async function startModelProvider(): Promise<ModelProviderHandle> {
  const keys = new Map<string, { readonly account: string; revoked: boolean }>()
  const listed = new Map<string, readonly string[]>()
  const reportedCosts = new Map<string, Map<string, Record<string, string>>>()
  const records: ModelCallRecord[] = []
  let sequence = 0
  const directory = mkdtempSync(join(tmpdir(), "nessa-eval-model-provider-"))
  const reportAccountsPath = join(directory, "report-accounts.json")
  writeFileSync(
    reportAccountsPath,
    `${JSON.stringify({ everyMs: 300, finalAfterMs: 0, accounts: [] })}\n`,
    { mode: 0o600 },
  )

  const server: Server = createServer((req, res) => {
    void (async () => {
      const url = new URL(req.url ?? "/", "http://127.0.0.1")
      if (
        req.method === "POST" &&
        (url.pathname === "/v1/messages" ||
          url.pathname === "/anthropic/v1/messages" ||
          url.pathname === "/v1/responses" ||
          url.pathname === "/openai/v1/responses")
      ) {
        const api: "anthropic" | "openai" = url.pathname.includes("messages")
          ? "anthropic"
          : "openai"
        const raw = await readBody(req)
        const parsed = raw
          ? (JSON.parse(raw) as { model?: string; stream?: boolean })
          : {}
        const presented = credentialOf(api, req.headers)
        const entry = presented !== null ? keys.get(presented) : undefined
        sequence += 1
        const providerRequestId = `req_fake_${sequence}`
        const fingerprint =
          presented === null
            ? null
            : createHash("sha256").update(presented).digest("hex").slice(0, 16)
        records.push({
          providerRequestId,
          credential:
            presented === null
              ? "missing"
              : entry && !entry.revoked
                ? "known"
                : "unknown",
          account: entry && !entry.revoked ? entry.account : null,
          fingerprint,
        })
        if (presented === null || (entry && entry.revoked)) {
          res.writeHead(401, {
            "content-type": "application/json",
            "x-request-id": providerRequestId,
          })
          res.end(JSON.stringify({ error: { type: "authentication_error" } }))
          return
        }
        const model =
          parsed.model ?? (api === "anthropic" ? "claude-fake-1" : "gpt-fake-1")
        if (parsed.stream) {
          res.writeHead(200, {
            "content-type": "text/event-stream",
            "x-request-id": providerRequestId,
          })
          const payload =
            api === "anthropic"
              ? `event: message_start\ndata: ${JSON.stringify({ type: "message_start", message: { id: providerRequestId, type: "message", role: "assistant", model, content: [], usage: { input_tokens: 10, output_tokens: 1 } } })}\n\nevent: message_delta\ndata: ${JSON.stringify({ type: "message_delta", delta: { stop_reason: "end_turn" }, usage: { output_tokens: 5 } })}\n\nevent: message_stop\ndata: {"type":"message_stop"}\n\n`
              : `event: response.completed\ndata: ${JSON.stringify({ type: "response.completed", response: { id: providerRequestId, status: "completed", model, usage: { input_tokens: 10, output_tokens: 5, total_tokens: 15 } } })}\n\n`
          res.end(payload)
          return
        }
        res.writeHead(200, {
          "content-type": "application/json",
          "x-request-id": providerRequestId,
        })
        res.end(
          JSON.stringify(
            api === "anthropic"
              ? {
                  id: providerRequestId,
                  type: "message",
                  role: "assistant",
                  model,
                  content: [{ type: "text", text: "ok" }],
                  usage: { input_tokens: 10, output_tokens: 5 },
                }
              : {
                  id: providerRequestId,
                  status: "completed",
                  model,
                  output: [],
                  usage: { input_tokens: 10, output_tokens: 5, total_tokens: 15 },
                },
          ),
        )
        return
      }
      if (
        req.method === "GET" &&
        (url.pathname === "/v1/models" ||
          url.pathname === "/anthropic/v1/models" ||
          url.pathname === "/openai/v1/models")
      ) {
        const api: "anthropic" | "openai" =
          url.pathname === "/anthropic/v1/models" ||
          (url.pathname === "/v1/models" && typeof req.headers["x-api-key"] === "string")
            ? "anthropic"
            : "openai"
        const presented = credentialOf(api, req.headers)
        const holder = presented !== null ? keys.get(presented) : undefined
        if (holder?.revoked) {
          res.writeHead(401, { "content-type": "application/json" })
          res.end(
            JSON.stringify({
              error: { type: "authentication_error", message: "revoked fake key" },
            }),
          )
          return
        }
        res.writeHead(200, { "content-type": "application/json" })
        const models = (holder && listed.get(holder.account)) ?? []
        res.end(JSON.stringify({ data: models.map((id) => ({ id })), has_more: false }))
        return
      }
      if (
        req.method === "GET" &&
        (url.pathname === "/v1/organizations/cost_report" ||
          url.pathname === "/anthropic/v1/organizations/cost_report")
      ) {
        const presented = credentialOf("anthropic", req.headers)
        const entry = presented !== null ? keys.get(presented) : undefined
        if (!entry || entry.revoked) {
          res.writeHead(401, { "content-type": "application/json" })
          res.end(JSON.stringify({ error: { type: "authentication_error" } }))
          return
        }
        const from = url.searchParams.get("starting_at") ?? ""
        const day = from.slice(0, 10)
        const results: {
          readonly amount: string
          readonly currency: string
          readonly workspace_id: string | null
          readonly description: null
        }[] = []
        for (const [scope, days] of reportedCosts.get("anthropic") ?? []) {
          results.push({
            amount: Object.hasOwn(days, day) ? days[day]! : "0",
            currency: "USD",
            workspace_id: scope === "" ? null : scope,
            description: null,
          })
        }
        const body =
          results.length === 0
            ? { data: [], has_more: false, next_page: null }
            : {
                data: [
                  {
                    starting_at: from,
                    ending_at: url.searchParams.get("ending_at"),
                    results,
                  },
                ],
                has_more: false,
                next_page: null,
              }
        res.writeHead(200, { "content-type": "application/json" })
        res.end(JSON.stringify(body))
        return
      }
      res.writeHead(404)
      res.end()
    })().catch((error: unknown) => {
      if (!res.headersSent) res.writeHead(500)
      res.end(String(error))
    })
  })

  try {
    await new Promise<void>((resolve, reject) => {
      const onError = (error: Error) => reject(error)
      server.once("error", onError)
      server.listen(0, "127.0.0.1", () => {
        server.off("error", onError)
        resolve()
      })
    })
  } catch (error) {
    rmSync(directory, { recursive: true, force: true })
    throw error
  }

  const address = server.address() as AddressInfo
  const url = `http://127.0.0.1:${address.port}`
  return {
    url,
    anthropicUrl: `${url}/anthropic`,
    openaiUrl: `${url}/openai/v1`,
    reportAccountsPath,
    key(account) {
      const created = `sk-eval-${account}-${randomBytes(6).toString("hex")}`
      keys.set(created, { account, revoked: false })
      return created
    },
    lists(account, models) {
      listed.set(account, models)
    },
    revoke(key) {
      const entry = keys.get(key)
      if (entry) entry.revoked = true
    },
    seen: () => [...records],
    reportCosts(api, scope, days) {
      let byScope = reportedCosts.get(api)
      if (!byScope) {
        byScope = new Map()
        reportedCosts.set(api, byScope)
      }
      byScope.set(scope, { ...days })
    },
    close: () =>
      new Promise<void>((resolve, reject) => {
        server.closeAllConnections()
        server.close((error) => {
          rmSync(directory, { recursive: true, force: true })
          if (error) reject(error)
          else resolve()
        })
      }),
  }
}

export async function withModelProvider<T>(
  world: World,
  use: (provider: ModelProviderHandle) => Promise<T>,
): Promise<T> {
  const provider = await startModelProvider()
  try {
    await world.server.restart({
      env: {
        NESSA_EGRESS_ANTHROPIC_URL: provider.anthropicUrl,
        NESSA_EGRESS_OPENAI_URL: provider.openaiUrl,
        NESSA_EGRESS_REPORT_ACCOUNTS: provider.reportAccountsPath,
      },
    })
    return await use(provider)
  } finally {
    await provider.close()
  }
}

export async function withOpenAiProbe<T>(
  world: World,
  use: () => Promise<T>,
): Promise<T> {
  return withModelProvider(world, () => use())
}

export async function setOrgOpenAiKey(
  admin: PersonClient,
  rootId: string,
  requestId: string,
): Promise<void> {
  const account = await admin.account.listModelKeys({ groupId: rootId })
  if (account.items.includes("openai")) return
  await admin.account.setModelKey(
    {
      ifRevision: account.revision,
      groupId: rootId,
      provider: "openai",
      apiKey: "sk-eval-team-payer",
    },
    { requestId },
  )
  const after = await admin.account.listModelKeys({ groupId: rootId })
  assert.ok(after.items.includes("openai"), "the organization holds an openai payer key")
}
