import { createHash, randomBytes } from "node:crypto"
import { writeFileSync } from "node:fs"
import { createServer, type IncomingMessage, type ServerResponse } from "node:http"
import type { AddressInfo } from "node:net"
import { join } from "node:path"
import type { Person, World } from "../src/api.ts"
import { askedFromHere, send, type Answer, type Asked } from "../outside/http.ts"
import { waitFor } from "../src/index.ts"
import { asOwner } from "./client.ts"

export const FAKE_REPO = { id: 7001, fullName: "nessalabs/nessa-agent" } as const
export const FAKE_LOGIN = "eval-octo"
const REPO_NODE = "R_evalrepo7001"

const BASE_EPOCH_S = 1_796_000_000
const HEAD_OPEN = "a".repeat(40)
const HEAD_MERGED = "b".repeat(40)

type SeedIssue = {
  number: number
  title: string
  body: string
  state: "open" | "closed"
  state_reason: "completed" | "not_planned" | null
  updated_at: string
  html_url: string
}

export type FakeGithub = {
  readonly base: string
  readonly slug: string
  readonly repository: typeof FAKE_REPO
  approve(): void
  commented(number: number): readonly string[]
  finishChecks(conclusion: "success" | "failure"): void
  appFile(path: string): string
  close(): Promise<void>
}

export type FakeGithubOptions = {
  readonly port?: number
  readonly address?: string
  readonly first?: (asked: Asked) => Answer | undefined
}

export async function startFakeGithub({
  port: chosen = 0,
  address,
  first,
}: FakeGithubOptions = {}): Promise<FakeGithub> {
  const clientId = "Iv23.evalfake01"
  const slug = "nessa-eval-fake"
  const token = `ghu_${randomBytes(18).toString("hex")}`
  let latestCode: string | null = null
  const codes = new Map<string, { approved: boolean; taken: boolean }>()
  let clock = BASE_EPOCH_S
  let stressEnded: "success" | "failure" | null = null
  const iso = (seconds: number) =>
    new Date(seconds * 1000).toISOString().replace(/\.\d+Z$/, "Z")
  const stamp = () => iso((clock += 1))
  const issues = new Map<number, SeedIssue>([
    [
      1,
      {
        number: 1,
        title: "Apply app ownership and grants",
        body: "See nessalabs/nessa-agent#1519 for context.",
        state: "open",
        state_reason: null,
        updated_at: stamp(),
        html_url: `https://github.com/${FAKE_REPO.fullName}/issues/1`,
      },
    ],
    [
      2,
      {
        number: 2,
        title: "Declare two gateways the same person",
        body: "Merged work.",
        state: "open",
        state_reason: null,
        updated_at: stamp(),
        html_url: `https://github.com/${FAKE_REPO.fullName}/issues/2`,
      },
    ],
  ])
  const repoObj = {
    id: FAKE_REPO.id,
    node_id: REPO_NODE,
    full_name: FAKE_REPO.fullName,
    private: false,
    archived: false,
  }
  const comments = new Map<number, { id: string; body: string }[]>()
  const issueNode = (issue: SeedIssue, window: number) => ({
    __typename: "Issue",
    id: `I_${issue.number}`,
    number: issue.number,
    title: issue.title,
    body: issue.body,
    state: issue.state === "open" ? "OPEN" : "CLOSED",
    stateReason:
      issue.state === "open"
        ? null
        : issue.state_reason === "not_planned"
          ? "NOT_PLANNED"
          : "COMPLETED",
    url: issue.html_url,
    updatedAt: issue.updated_at,
    locked: false,
    author: { login: FAKE_LOGIN },
    repository: { databaseId: FAKE_REPO.id, nameWithOwner: FAKE_REPO.fullName },
    milestone: null,
    labels: { nodes: [] },
    assignees: { nodes: [] },
    reactionGroups: [],
    timelineItems: { nodes: [] },
    comments: latestComments(issue.number, window),
  })
  const latestComments = (number: number, window: number) => ({
    nodes: (window > 0 ? (comments.get(number) ?? []).slice(-window) : []).map(
      (each) => ({
        id: each.id,
        body: each.body,
        author: { login: FAKE_LOGIN },
        reactionGroups: [],
      }),
    ),
  })
  const byNode = (id: unknown) =>
    typeof id === "string" && id.startsWith("I_")
      ? issues.get(Number(id.slice(2)))
      : undefined
  const missing = {
    data: { node: null },
    errors: [{ type: "NOT_FOUND", message: "Could not resolve to a node" }],
  }
  const graphql = (query: string, variables: Record<string, unknown>) => {
    const window = Number(variables.comments ?? 0) || 0
    if (query.includes("addComment(")) {
      const issue = byNode(variables.subject)
      if (!issue) return missing
      const list = comments.get(issue.number) ?? []
      const id = `IC_${issue.number}_${list.length + 1}`
      list.push({ id, body: String(variables.body ?? "") })
      comments.set(issue.number, list)
      issue.updated_at = stamp()
      return { data: { addComment: { commentEdge: { node: { id } } } } }
    }
    if (query.includes("addReaction(") || query.includes("removeReaction(")) {
      return byNode(variables.subject)
        ? { data: { reaction: { reaction: { content: variables.content } } } }
        : missing
    }
    if (query.includes("issues(first")) {
      if (variables.repository !== REPO_NODE) return missing
      const since = typeof variables.since === "string" ? variables.since : null
      const after = Number(variables.after ?? 0) || 0
      const size = Number(variables.size ?? 10) || 10
      const listed = [...issues.values()]
        .filter((each) => !since || each.updated_at >= since)
        .sort((a, b) => a.number - b.number)
      const page = listed
        .slice(after, after + size)
        .map((each) => issueNode(each, window))
      const end = after + page.length
      return {
        data: {
          node: {
            issues: {
              pageInfo: { hasNextPage: end < listed.length, endCursor: String(end) },
              nodes: page,
            },
          },
        },
      }
    }
    if (query.includes("nodes(ids:")) {
      const ids = Array.isArray(variables.ids) ? variables.ids : []
      return {
        data: {
          nodes: ids.map((id) => {
            const issue = byNode(id)
            return issue ? { id, repository: { databaseId: FAKE_REPO.id } } : null
          }),
        },
      }
    }
    if (query.includes("__typename")) {
      const issue = byNode(variables.id)
      return issue ? { data: { node: issueNode(issue, window) } } : missing
    }
    return { errors: [{ type: "UNKNOWN_QUERY" }] }
  }

  const sendJson = (
    req: IncomingMessage,
    res: ServerResponse,
    status: number,
    body: unknown,
  ) => {
    const text = JSON.stringify(body)
    const headers: Record<string, string> = {
      "content-type": "application/json",
      date: new Date(clock * 1000).toUTCString(),
      "x-ratelimit-limit": "5000",
      "x-ratelimit-remaining": "4999",
      "x-ratelimit-reset": String(clock + 3600),
    }
    if (status === 200 && req.method === "GET") {
      const etag = `"${createHash("sha256").update(text).digest("hex").slice(0, 32)}"`
      headers.etag = etag
      if (req.headers["if-none-match"] === etag) {
        res.writeHead(304, headers)
        res.end()
        return
      }
    }
    res.writeHead(status, headers)
    res.end(text)
  }

  const authed = (req: IncomingMessage) => req.headers.authorization === `Bearer ${token}`

  let base = ""
  const server = createServer((req, res) => {
    if (!askedFromHere(req.headers)) return void res.writeHead(403).end()
    let body = ""
    req.on("data", (chunk: Buffer) => {
      body += chunk.toString("utf8")
    })
    req.on("end", () => {
      const form = new URLSearchParams(body)
      const url = new URL(req.url ?? "/", "http://fake")
      const early = first?.({
        method: req.method ?? "GET",
        url,
        headers: req.headers,
        body,
      })
      if (early) return send(res, early)
      if (req.method === "POST" && url.pathname === "/login/device/code") {
        const deviceCode = randomBytes(12).toString("hex")
        codes.set(deviceCode, { approved: false, taken: false })
        latestCode = deviceCode
        return sendJson(req, res, 200, {
          device_code: deviceCode,
          user_code: "EVAL-1234",
          verification_uri: `${base}/login/device`,
          expires_in: 900,
          interval: 1,
        })
      }
      if (req.method === "POST" && url.pathname === "/login/oauth/access_token") {
        const entry = codes.get(form.get("device_code") ?? "")
        if (!entry || entry.taken)
          return sendJson(req, res, 200, { error: "incorrect_device_code" })
        if (!entry.approved)
          return sendJson(req, res, 200, { error: "authorization_pending" })
        entry.taken = true
        return sendJson(req, res, 200, {
          access_token: token,
          token_type: "bearer",
          scope: "",
        })
      }
      if (!authed(req)) return sendJson(req, res, 401, { message: "Bad credentials" })
      if (req.method === "POST" && url.pathname === "/graphql") {
        const request = JSON.parse(body || "{}") as {
          query?: string
          variables?: Record<string, unknown>
        }
        return sendJson(
          req,
          res,
          200,
          graphql(request.query ?? "", request.variables ?? {}),
        )
      }
      if (req.method === "GET" && url.pathname === "/user")
        return sendJson(req, res, 200, { id: 4242, login: FAKE_LOGIN })
      if (req.method === "GET" && url.pathname === "/user/installations")
        return sendJson(req, res, 200, {
          total_count: 1,
          installations: [{ id: 77, app_slug: slug, suspended_at: null }],
        })
      if (req.method === "GET" && url.pathname === "/user/installations/77/repositories")
        return sendJson(req, res, 200, { total_count: 1, repositories: [repoObj] })
      if (
        req.method === "GET" &&
        (url.pathname === `/repos/${FAKE_REPO.fullName}` ||
          url.pathname === `/repositories/${FAKE_REPO.id}`)
      )
        return sendJson(req, res, 200, repoObj)
      if (
        req.method === "GET" &&
        url.pathname === `/repositories/${FAKE_REPO.id}/issues`
      ) {
        const since = url.searchParams.get("since")
        const list = [...issues.values()]
          .filter((each) => !since || each.updated_at >= since)
          .sort((a, b) => a.number - b.number)
        return sendJson(req, res, 200, list)
      }
      const byIdIssue = new RegExp(`^/repositories/${FAKE_REPO.id}/issues/(\\d+)$`).exec(
        url.pathname,
      )
      if (req.method === "GET" && byIdIssue) {
        const found = issues.get(Number(byIdIssue[1]))
        return found
          ? sendJson(req, res, 200, found)
          : sendJson(req, res, 404, { message: "Not Found" })
      }
      const prefix = `/repos/${FAKE_REPO.fullName}/`
      if (req.method === "GET" && url.pathname.startsWith(prefix)) {
        const rest = url.pathname.slice(prefix.length)
        const one = /^issues\/(\d+)$/.exec(rest)
        if (one && issues.has(Number(one[1])))
          return sendJson(req, res, 200, issues.get(Number(one[1])))
        if (rest === "issues/1/timeline")
          return sendJson(req, res, 200, [
            {
              event: "cross-referenced",
              source: {
                issue: {
                  number: 3,
                  pull_request: {},
                  repository: { full_name: FAKE_REPO.fullName },
                },
              },
            },
            {
              event: "cross-referenced",
              source: {
                issue: {
                  number: 4,
                  pull_request: {},
                  repository: { full_name: FAKE_REPO.fullName },
                },
              },
            },
          ])
        if (rest === "issues/2/timeline")
          return sendJson(req, res, 200, [
            {
              event: "cross-referenced",
              source: {
                issue: {
                  number: 4,
                  pull_request: {},
                  repository: { full_name: FAKE_REPO.fullName },
                },
              },
            },
          ])
        if (/^issues\/\d+\/timeline$/.test(rest)) return sendJson(req, res, 200, [])
        if (rest === "pulls/3")
          return sendJson(req, res, 200, {
            state: "open",
            draft: false,
            number: 3,
            html_url: `https://github.com/${FAKE_REPO.fullName}/pull/3`,
            title: "Fix the export menu on Safari",
            commits: 2,
            base: { ref: "main" },
            head: { sha: HEAD_OPEN },
            mergeable: true,
            merged: false,
            merged_at: null,
          })
        if (rest === "pulls/3/reviews")
          return sendJson(req, res, 200, [
            { user: { login: "eval-reviewer" }, state: "APPROVED" },
          ])
        if (rest === "pulls/3/comments") return sendJson(req, res, 200, [])
        if (rest === "pulls/4")
          return sendJson(req, res, 200, {
            state: "closed",
            draft: false,
            title: "Merge the gateway identity change",
            commits: 1,
            base: { ref: "main" },
            head: { sha: HEAD_MERGED },
            mergeable: null,
            merged: true,
            merged_at: "2026-11-28T12:00:00Z",
            merged_by: { login: "Claude" },
          })
        if (rest === "pulls/4/reviews")
          return sendJson(req, res, 200, [
            { user: { login: "eval-reviewer" }, state: "APPROVED" },
          ])
        if (rest === `commits/${HEAD_OPEN}/status`)
          return sendJson(req, res, 200, {
            state: "success",
            total_count: 1,
            statuses: [
              {
                context: "ci/legacy",
                state: "success",
                created_at: "2026-11-30T10:00:00Z",
                updated_at: "2026-11-30T10:01:05Z",
              },
            ],
          })
        if (rest === `commits/${HEAD_OPEN}/check-runs`)
          return sendJson(req, res, 200, {
            total_count: 2,
            check_runs: [
              {
                name: "Unit tests",
                status: "completed",
                conclusion: "success",
                started_at: "2026-11-30T10:00:00Z",
                completed_at: "2026-11-30T10:06:12Z",
              },
              {
                name: "Desktop stress",
                status: stressEnded === null ? "in_progress" : "completed",
                conclusion: stressEnded,
              },
            ],
          })
      }
      sendJson(req, res, 404, { message: "Not Found" })
    })
  })
  await new Promise<void>((resolve, reject) => {
    const onError = (error: Error) => {
      server.off("listening", onListening)
      reject(error)
    }
    const onListening = () => {
      server.off("error", onError)
      resolve()
    }
    server.once("error", onError)
    server.once("listening", onListening)
    server.listen(chosen, "127.0.0.1")
  })
  server.unref()
  const { port } = server.address() as AddressInfo
  base = address ?? `http://127.0.0.1:${port}`
  return {
    base,
    slug,
    repository: FAKE_REPO,
    commented(number: number) {
      return (comments.get(number) ?? []).map((each) => each.body)
    },
    finishChecks(conclusion) {
      stressEnded = conclusion
    },
    approve() {
      if (latestCode === null) throw new Error("no device code has been issued")
      const entry = codes.get(latestCode)
      if (entry) entry.approved = true
    },
    appFile(path) {
      writeFileSync(path, JSON.stringify({ clientId, slug, webUrl: base, apiUrl: base }))
      return path
    },
    close: () =>
      new Promise<void>((resolve) => {
        server.close(() => resolve())
        server.closeAllConnections()
      }),
  }
}

export async function withFakeGithub<T>(
  world: World,
  people: Readonly<Record<string, Person>>,
  abort: AbortSignal,
  use: (github: FakeGithub) => Promise<T>,
): Promise<T> {
  const github = await startFakeGithub()
  try {
    const appPath = github.appFile(join(world.server.directory, "github-app.json"))
    await world.server.restart({ env: { NESSA_GITHUB_APP: appPath } })
    await asOwner(people, async (client) => {
      const vault = await client.account.getVaultStatus()
      if (vault.state === "locked") {
        await client.account.unlockVault({ passphrase: "eval-vault-passphrase" })
      } else if (vault.state === "unconfigured") {
        await client.account.createVault({ passphrase: "eval-vault-passphrase" })
      }
      await client.issues.connectGithub()
      await waitFor(
        async () => {
          const status = await client.issues.getGithubStatus()
          if (status.state === "connecting") github.approve()
          return status
        },
        (status) => status.state === "connected",
        abort,
        "gateway GitHub sign-in to connect",
      )
    })
    return await use(github)
  } finally {
    await github.close()
  }
}
