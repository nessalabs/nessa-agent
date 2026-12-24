import { createHash, randomUUID } from "node:crypto"
import {
  chmodSync,
  existsSync,
  mkdirSync,
  readFileSync,
  realpathSync,
  writeFileSync,
} from "node:fs"
import { join } from "node:path"
import { fileURLToPath } from "node:url"
import type { Person, PersonClient } from "../../src/api.ts"
import { gateway, person } from "../../src/index.ts"
import { gatewayExecutable } from "../../src/gateway-env.ts"
import { systemProcesses } from "../../src/process.ts"
import { realTimer, type Timer } from "../../src/time.ts"
import { waitFor } from "../../src/wait.ts"
import { startWorld, systemWorldDependencies } from "../../src/world.ts"
import { asOwner } from "../client.ts"
import {
  bindProvider,
  type ProviderCard,
  type ProviderSource,
} from "../provider-source.ts"
import { issueRecords } from "../records/issues.ts"
import { acknowledgedRecords } from "../records/acknowledged.ts"
import { openSlot } from "../../src/client-steps.ts"

const repoRoot = fileURLToPath(new URL("../../../../", import.meta.url))
const TAP = join(repoRoot, "scripts/providers/mcp-tap.mjs")
const API = "https://api.github.com"
const PROVIDER_ID = "github"
const PATIENCE_MS = 120_000
const POLL_MS = 3_000

type Repo = { owner: string; name: string; id: number; nodeId: string }
type Issue = { repo: Repo; number: number; nodeId: string; title: string }
type Step = { name: string; ok: boolean; detail: string }
type Json = Record<string, unknown>

const timer = realTimer()

function at(value: unknown, ...path: string[]): unknown {
  let here = value
  for (const key of path) {
    if (typeof here !== "object" || here === null || !Object.hasOwn(here, key))
      return undefined
    here = (here as Json)[key]
  }
  return here
}
const text = (value: unknown, ...path: string[]) => String(at(value, ...path))
const number = (value: unknown, ...path: string[]) => Number(at(value, ...path))

function required(name: string): string {
  const value = process.env[name]
  if (value === undefined || value.trim() === "") throw new Error(`${name} is not set`)
  return value.trim()
}

function github(token: string) {
  const call = async (method: string, path: string, body?: unknown) => {
    const response = await fetch(`${API}${path}`, {
      method,
      headers: {
        authorization: `Bearer ${token}`,
        accept: "application/vnd.github+json",
        "user-agent": "nessa-provider-live-check",
        "x-github-api-version": "2022-11-28",
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    })
    const raw = await response.text()
    if (!response.ok) throw new Error(`${method} ${path}: ${response.status} ${raw}`)
    return raw === "" ? undefined : (JSON.parse(raw) as unknown)
  }
  const graph = async (query: string, variables: Record<string, unknown>) => {
    const answer = await call("POST", "/graphql", { query, variables })
    if (at(answer, "errors") !== undefined)
      throw new Error(JSON.stringify(at(answer, "errors")))
    return at(answer, "data")
  }
  return {
    async viewer() {
      const user = await call("GET", "/user")
      return { id: number(user, "id"), login: text(user, "login") }
    },
    async repo(full: string): Promise<Repo> {
      const repo = await call("GET", `/repos/${full}`)
      return {
        owner: text(repo, "owner", "login"),
        name: text(repo, "name"),
        id: number(repo, "id"),
        nodeId: text(repo, "node_id"),
      }
    },
    async open(repo: Repo, title: string, body: string): Promise<Issue> {
      const issue = await call("POST", `/repos/${repo.owner}/${repo.name}/issues`, {
        title,
        body,
      })
      return {
        repo,
        number: number(issue, "number"),
        nodeId: text(issue, "node_id"),
        title,
      }
    },
    async retitle(issue: Issue, title: string): Promise<Issue> {
      await call(
        "PATCH",
        `/repos/${issue.repo.owner}/${issue.repo.name}/issues/${issue.number}`,
        {
          title,
        },
      )
      return { ...issue, title }
    },
    async comment(issue: Issue, body: string) {
      await call(
        "POST",
        `/repos/${issue.repo.owner}/${issue.repo.name}/issues/${issue.number}/comments`,
        {
          body,
        },
      )
    },
    async comments(issue: Issue): Promise<string[]> {
      const list = await call(
        "GET",
        `/repos/${issue.repo.owner}/${issue.repo.name}/issues/${issue.number}/comments?per_page=100`,
      )
      return (list as unknown as { body: string }[]).map((each) => each.body)
    },
    async reactions(issue: Issue): Promise<{ content: string; login: string }[]> {
      const list = await call(
        "GET",
        `/repos/${issue.repo.owner}/${issue.repo.name}/issues/${issue.number}/reactions?per_page=100`,
      )
      return (list as unknown as { content: string; user: { login: string } }[]).map(
        (each) => ({
          content: each.content,
          login: each.user.login,
        }),
      )
    },
    async transfer(issue: Issue, to: Repo): Promise<Issue> {
      const data = await graph(
        "mutation($issue:ID!,$repo:ID!){transferIssue(input:{issueId:$issue,repositoryId:$repo}){issue{id number}}}",
        { issue: issue.nodeId, repo: to.nodeId },
      )
      return {
        repo: to,
        number: number(data, "transferIssue", "issue", "number"),
        nodeId: text(data, "transferIssue", "issue", "id"),
        title: issue.title,
      }
    },
    async oldAddress(issue: Issue): Promise<string> {
      const response = await fetch(
        `${API}/repositories/${issue.repo.id}/issues/${issue.number}`,
        {
          redirect: "manual",
          headers: {
            authorization: `Bearer ${token}`,
            accept: "application/vnd.github+json",
            "user-agent": "nessa-provider-live-check",
            "x-github-api-version": "2022-11-28",
          },
        },
      )
      await response.text()
      const node = await call("POST", "/graphql", {
        query:
          "query($ids:[ID!]!){nodes(ids:$ids){... on Issue{id repository{databaseId}}}}",
        variables: { ids: [issue.nodeId] },
      })
      const listing = await call("POST", "/graphql", {
        query:
          "query($r:ID!){node(id:$r){... on Repository{issues(last:5){nodes{id number repository{databaseId} timelineItems(itemTypes:[TRANSFERRED_EVENT],last:1){nodes{... on TransferredEvent{fromRepository{databaseId}}}} reactionGroups{content viewerHasReacted reactors{totalCount}} comments(last:100){nodes{id}}}}}}}",
        variables: { r: issue.repo.nodeId },
      })
      return `REST ${response.status} location ${response.headers.get("location") ?? "none"}; node ${JSON.stringify(node)}; repository listing ${JSON.stringify(listing)}`
    },
    async remove(issue: Issue) {
      await graph(
        "mutation($issue:ID!){deleteIssue(input:{issueId:$issue}){clientMutationId}}",
        {
          issue: issue.nodeId,
        },
      )
    },
  }
}

async function seedSignIn(
  data: string,
  account: { id: number; login: string },
  token: string,
) {
  const service = `ai.nessalabs.nessa.${createHash("sha256").update(realpathSync(data)).digest("hex")}`
  const env: Record<string, string> = {}
  for (const name of ["PATH", "DBUS_SESSION_BUS_ADDRESS", "XDG_RUNTIME_DIR"]) {
    const value = process.env[name]
    if (value !== undefined) env[name] = value
  }
  const stored = await systemProcesses().runUntil(
    {
      command: "secret-tool",
      args: [
        "store",
        "--label=nessa provider live check",
        "service",
        service,
        "username",
        "github-issue-provider",
      ],
      env,
      tag: "github-live-seed",
      stdin: JSON.stringify({ accountId: account.id, login: account.login, token }),
    },
    AbortSignal.timeout(30_000),
  )
  if (stored.status !== 0) throw new Error(`secret-tool store failed: ${stored.stderr}`)
}

function providerProgram(directory: string): string {
  const data = join(directory, "data")
  mkdirSync(data, { recursive: true })
  const nessa = gatewayExecutable(undefined, process.env, repoRoot)
  const program = join(directory, "provider")
  const kept = ["DBUS_SESSION_BUS_ADDRESS", "XDG_RUNTIME_DIR"].map(
    (name) => `export ${name}='${process.env[name] ?? ""}'`,
  )
  writeFileSync(
    program,
    [
      "#!/bin/sh",
      `export NESSA_PROVIDER_DATA='${data}'`,
      ...kept,
      `exec "${process.execPath}" "${TAP}" "${directory}" -- "${nessa}" issue-provider github`,
      "",
    ].join("\n"),
  )
  chmodSync(program, 0o755)
  return program
}

const patient: Timer = {
  now: () => timer.now(),
  sleep: (_ms, abort) => timer.sleep(POLL_MS, abort),
}

async function eventually<T>(
  what: string,
  read: () => Promise<T | undefined>,
): Promise<T> {
  const value = await waitFor(
    read,
    (value) => value !== undefined,
    AbortSignal.timeout(PATIENCE_MS),
    what,
    patient,
  )
  return value as T
}

async function main() {
  const token = required("LIVE_CHECK_TOKEN")
  const repos = required("NESSA_LIVE_GITHUB_REPOS").split(/\s+/)
  if (repos.length !== 2)
    throw new Error("NESSA_LIVE_GITHUB_REPOS names two repositories")
  const hub = github(token)
  const [a, b] = await Promise.all(repos.map((full) => hub.repo(full)))
  const viewer = await hub.viewer()
  const run = randomUUID().slice(0, 8)
  const mark = (text: string) => `[live ${run}] ${text}`
  const steps: Step[] = []
  const created: Issue[] = []
  const ids: Record<string, string> = {}
  const track = (before: Issue, after: Issue) => {
    created[created.indexOf(before)] = after
    if (Object.hasOwn(ids, before.nodeId)) ids[after.nodeId] = ids[before.nodeId]!
    return after
  }

  const world = await startWorld(
    {
      needs: ["world.local", "records.read"],
      gateway: gateway.local(),
      records: [issueRecords, acknowledgedRecords],
      people: { owner: person({ role: "owner" }) },
    },
    systemWorldDependencies(),
  )
  const people: Record<string, Person> = { owner: world.person("owner") }
  const directory = join(world.server.directory, "github-live")

  const gatewayLog = join(directory, "gateway.log")
  const step = async (name: string, check: () => Promise<string>) => {
    try {
      steps.push({ name, ok: true, detail: await check() })
    } catch (error) {
      steps.push({
        name,
        ok: false,
        detail: error instanceof Error ? error.message : String(error),
      })
    }
    const last = steps[steps.length - 1]!
    process.stdout.write(`${last.ok ? "ok  " : "FAIL"} ${name}: ${last.detail}\n`)
    const answers = join(directory, "answers.jsonl")
    if (!last.ok && existsSync(answers)) {
      const failed = readFileSync(answers, "utf8").trim().split("\n").slice(-10)
      process.stdout.write(`provider failures:\n${failed.join("\n")}\n`)
    }
    if (!last.ok && existsSync(gatewayLog)) {
      const lines = readFileSync(gatewayLog, "utf8")
        .split("\n")
        .filter((line) => /WARN|ERROR|provider|issue/i.test(line))
        .slice(-40)
      process.stdout.write(`gateway log:\n${lines.join("\n")}\n`)
    }
  }
  const calls = () =>
    existsSync(join(directory, "calls.jsonl"))
      ? readFileSync(join(directory, "calls.jsonl"), "utf8")
          .trim()
          .split("\n")
          .map(
            (line) =>
              JSON.parse(line) as {
                tool: string
                expired: boolean
                scope: string | null
                handle: string | null
              },
          )
      : []
  const readIn = (scope: string, handle: string) =>
    calls().some(
      (call) =>
        (call.tool === "provider_read" || call.tool === "provider_visible") &&
        call.scope === scope &&
        call.handle === handle,
    )

  let source: ProviderSource & { restart(): Promise<void> }
  const ours = (cards: readonly ProviderCard[]) =>
    cards.filter((card) => card.title.includes(`[live ${run}]`))
  const synced = (
    client: PersonClient,
    label: string,
    holds: (cards: readonly ProviderCard[]) => boolean,
  ) =>
    eventually(label, async () => {
      await source.sync(client).catch((error: unknown) => {
        throw new Error(`sync: ${error instanceof Error ? error.message : String(error)}`)
      })
      const cards = ours(
        await source.board(client).catch((error: unknown) => {
          throw new Error(
            `board: ${error instanceof Error ? error.message : String(error)}`,
          )
        }),
      )
      return holds(cards) ? cards : undefined
    })
  const one = (cards: readonly ProviderCard[], title: string) => {
    const found = cards.filter((card) => card.title === title)
    if (found.length !== 1) throw new Error(`${found.length} cards titled ${title}`)
    return found[0]!
  }
  const openPage = async (client: PersonClient, issueId: string) => {
    const shown = await openSlot(client, { issue: issueId, slot: "issue.details" })
    if (shown.opened === undefined)
      throw new Error(`no issue.details page: ${JSON.stringify(shown)}`)
    return shown.opened.pageId
  }

  const opened = async (repo: Repo, title: string, body: string) => {
    const issue = await hub.open(repo, mark(title), body)
    created.push(issue)
    return issue
  }

  let problems: readonly unknown[] | undefined
  try {
    mkdirSync(directory, { recursive: true })
    const program = providerProgram(directory)
    await seedSignIn(join(directory, "data"), viewer, token)

    let exportIssue = await opened(a, "Export fails on Safari", "Seen on 17.4")
    let sidebar = await opened(a, "Sidebar flickers", "")
    const login = await opened(a, "Login loops", "")
    await opened(b, "Docs link is broken", "")

    source = await bindProvider(world, people, {
      program,
      scopes: [`repository-${a.id}`, `repository-${b.id}`],
      providerId: PROVIDER_ID,
      env: { NESSA_EVAL_LOG: gatewayLog },
    })

    await asOwner(people, async (client) => {
      await step("mirrors issues from two repositories", async () => {
        const cards = await synced(
          client,
          "four issues mirrored",
          (cards) => cards.length >= 4,
        )
        for (const issue of created) ids[issue.nodeId] = one(cards, issue.title).issueId
        return `${cards.length} cards, outcome ${await source.lastOutcome(client)}`
      })

      await step("a retitle on GitHub keeps the issue id", async () => {
        exportIssue = track(
          exportIssue,
          await hub.retitle(exportIssue, mark("Export fails on Safari 18")),
        )
        const cards = await synced(client, "retitle seen", (cards) =>
          cards.some((card) => card.title === exportIssue.title),
        )
        const card = one(cards, exportIssue.title)
        if (card.issueId !== ids[exportIssue.nodeId])
          throw new Error("the issue id changed")
        return card.issueId
      })

      await step("a GitHub comment shows in the discussion", async () => {
        const body = mark("comment written on GitHub")
        await hub.comment(exportIssue, body)
        const discussion = await eventually("comment in discussion", async () => {
          await source.sync(client)
          const read = await source.discussion(client, ids[exportIssue.nodeId]!)
          return read.comments.some((each) => each.body === body) ? read : undefined
        })
        return `${discussion.comments.length} comments`
      })

      await step("a comment from the slot page reaches GitHub once", async () => {
        const body = mark("comment sent from Nessa")
        const page = await openPage(client, ids[exportIssue.nodeId]!)
        const answer = await client.calls.issues.callSlot({
          page,
          call: { tool: "provider_comment", body },
        })
        if (answer.outcome !== "applied") throw new Error(JSON.stringify(answer))
        const bodies = await hub.comments(exportIssue)
        const count = bodies.filter((each) => each === body).length
        if (count !== 1) throw new Error(`GitHub has ${count} copies`)
        return "applied, 1 copy on GitHub"
      })

      await step("a reaction from the slot page reaches GitHub", async () => {
        const issueId = ids[exportIssue.nodeId]!
        const page = await eventually("fresh page after the comment", async () => {
          await source.sync(client)
          return openPage(client, issueId)
        })
        const answer = await client.calls.issues.callSlot({
          page,
          call: {
            tool: "provider_react",
            target: { kind: "issue" },
            reaction: "+1",
            on: true,
          },
        })
        if (answer.outcome !== "applied") throw new Error(JSON.stringify(answer))
        const mine = (await hub.reactions(exportIssue)).filter(
          (each) => each.content === "+1" && each.login === viewer.login,
        )
        if (mine.length !== 1)
          throw new Error(`${mine.length} +1 reactions by ${viewer.login}`)
        return "applied, on GitHub"
      })

      await step("a gateway restart keeps mirrors and issue ids", async () => {
        await source.restart()
        return "restarted"
      })
    })

    await asOwner(people, async (client) => {
      await step("after the restart the same issues and ids are listed", async () => {
        const cards = await synced(
          client,
          "board after restart",
          (cards) => cards.length >= 4,
        )
        const changed = created.filter(
          (issue) => one(cards, issue.title).issueId !== ids[issue.nodeId],
        )
        if (changed.length > 0)
          throw new Error(`new ids for ${changed.map((issue) => issue.title).join(", ")}`)
        return `${cards.length} cards, ${created.length} ids kept`
      })

      await step("after the restart a reaction is taken back", async () => {
        const page = await openPage(client, ids[exportIssue.nodeId]!)
        const answer = await client.calls.issues.callSlot({
          page,
          call: {
            tool: "provider_react",
            target: { kind: "issue" },
            reaction: "+1",
            on: false,
          },
        })
        if (answer.outcome !== "applied") throw new Error(JSON.stringify(answer))
        const mine = (await hub.reactions(exportIssue)).filter(
          (each) => each.content === "+1" && each.login === viewer.login,
        )
        if (mine.length !== 0) throw new Error("the +1 is still on GitHub")
        return "applied, gone on GitHub"
      })

      const sidebarId = ids[sidebar.nodeId]!
      let movedOn = false
      await step("an issue moved to the other repository is listed once", async () => {
        const before = sidebar.nodeId
        const old = sidebar
        const moved = track(sidebar, await hub.transfer(sidebar, b))
        sidebar = moved
        movedOn = true
        try {
          process.stdout.write(
            `old address after the move: ${await hub.oldAddress(old)}\n`,
          )
          process.stdout.write(
            `new address after the move: ${await hub.oldAddress(moved)}\n`,
          )
        } catch (error) {
          process.stdout.write(`old address after the move: unknown, ${String(error)}\n`)
        }
        const cards = await synced(
          client,
          "moved issue read from its new repository",
          (cards) =>
            cards.some((card) => card.title === moved.title) &&
            readIn(`repository-${b.id}`, before),
        )
        const copies = cards.filter((card) => card.title === moved.title)
        if (copies.length !== 1 || copies[0]!.issueId !== sidebarId)
          throw new Error(
            `the moved issue shows ${copies.length} card(s) and ${copies.some((card) => card.issueId === sidebarId) ? "kept" : "lost"} its issue id`,
          )
        return `node id ${before === moved.nodeId ? "kept" : "changed"}, one card, issue id kept`
      })

      await hub.remove(login)
      created.splice(created.indexOf(login), 1)

      await step(
        "a cursor expiry rescans and closes the moved and deleted issues",
        async () => {
          writeFileSync(join(directory, "expire-next"), "")
          const cards = await synced(
            client,
            "scan closed the old copies",
            (cards) =>
              !cards.some((card) => card.title === login.title) &&
              cards.filter((card) => card.title === sidebar.title).length === 1,
          )
          const expired = calls().filter((call) => call.expired).length
          if (expired === 0)
            throw new Error("no provider_changed call carried the expired cursor")
          const survivor = one(cards, sidebar.title)
          if (movedOn && survivor.issueId !== sidebarId)
            throw new Error("the moved issue's mirror got a new issue id")
          const move = movedOn
            ? `moved issue id ${survivor.issueId === sidebarId ? "kept" : "new"}`
            : "no move to check (the move step failed)"
          return `${cards.length} cards, expired cursors sent ${expired}, ${move}`
        },
      )
    })
  } finally {
    for (const issue of created) {
      try {
        await hub.remove(issue)
      } catch (error) {
        process.stdout.write(`cleanup: ${issue.title}: ${String(error)}\n`)
      }
    }
    const seen = calls()
    const report = await world.stop()
    problems = report.problems
    const out = join(repoRoot, "target/eval")
    mkdirSync(out, { recursive: true })
    const tools: Record<string, number> = {}
    for (const call of seen) tools[call.tool] = (tools[call.tool] ?? 0) + 1
    writeFileSync(
      join(out, "github-live.json"),
      JSON.stringify({ run, steps, tools, problems: report.problems }, null, 2),
    )
    process.stdout.write(`provider calls: ${JSON.stringify(tools)}\n`)
    if (report.problems.length > 0)
      process.stdout.write(`world problems: ${JSON.stringify(report.problems)}\n`)
  }
  const failed = steps.filter((each) => !each.ok)
  process.stdout.write(
    `${steps.length - failed.length} of ${steps.length} steps passed\n`,
  )
  process.exitCode = failed.length === 0 && problems?.length === 0 ? 0 : 1
}

main().catch((error) => {
  process.stderr.write(`${error instanceof Error ? error.stack : String(error)}\n`)
  process.exitCode = 1
})
