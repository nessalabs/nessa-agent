import "../protocol/product-shapes-at-once.js"
import { describe, expect, it } from "vitest"
import { clientFollows } from "./client-follows.js"
import type { IssueCard } from "../generated/product.js"
import { followed } from "./testing/followed.js"

const id = (at: number) => `00000000-0000-4000-8000-00000000000${at}`
const row = (at: number) => ({
  sessionId: id(at),
  title: "t",
  preview: "p",
  createdAtMs: 1,
  updatedAtMs: at,
  archived: false,
})
const live = { part: 0, of: 1, serverNowMs: 5, sessions: [] as object[] }
const shared = { part: 0, of: 1, complete: true, sessions: [] as object[] }

describe("following the list of chats", () => {
  it("[FOLLOW-032|test|read-in-the-client] asks for active or archived chats and gives each change", async () => {
    const { connection, follower } = followed()
    const list = clientFollows(follower).sessions.followList({ archived: false })
    const first = list.next()
    expect(connection.sends).toMatchObject([
      { method: "sessions.followList", params: { followId: "f1", archived: false } },
    ])
    const changes = [
      { live: { ...live, sessions: [{ sessionId: id(1), running: true }] } },
      { shared },
      { rows: [row(1), row(2)] },
      { removed: id(1) },
    ]
    changes.forEach((change, at) =>
      connection.say("changed", {
        followId: "f1",
        change,
        place: "p",
        ...(at === 0 ? { whole: true } : {}),
        ...(at < changes.length - 1 ? { more: true } : {}),
      }),
    )
    const given = [(await first).value, (await list.next()).value]
    expect(given.flatMap((step) => step?.changes)).toEqual(changes)
    await list.return()
  })

  it("[FOLLOW-032|test|read-in-the-client] throws what it cannot read", async () => {
    const one = { sessionId: id(1), running: false }
    for (const change of [
      {},
      { removed: id(1), live },
      { rows: [{ ...row(1), archived: true }] },
      { rows: [row(1), row(1)] },
      { rows: [{ ...row(1), sessionId: "elsewhere" }] },
      { live: { ...live, part: 1 } },
      { live: { ...live, sessions: [one, one] } },
      { live: { ...live, sessions: [{ ...one, runningSinceMs: 1 }] } },
      { shared: { ...shared, sessions: [{ ...row(1), archived: true }] } },
    ]) {
      const { connection, follower } = followed()
      const next = clientFollows(follower).sessions.followList().next()
      connection.say("changed", { followId: "f1", whole: true, place: "p", change })
      await expect(next, JSON.stringify(change)).rejects.toThrow()
    }
  })
})

const artifactId = "a".repeat(32)

it("[ARTSTORE-028|test|read-as-it-stands] follows one artifact as it stands, and throws what it cannot read", async () => {
  const { connection, follower } = followed()
  const follow = clientFollows(follower).artifacts.follow(artifactId)
  const tell = (change: unknown) =>
    connection.say("changed", { followId: "f1", whole: true, change })
  const first = follow.next()
  expect(connection.sends).toMatchObject([
    { method: "artifacts.follow", params: { followId: "f1", artifactId } },
  ])
  tell({ version: 2, revision: 4 })
  expect((await first).value).toEqual({
    start: true,
    more: false,
    changes: [{ version: 2, revision: 4 }],
  })
  const second = follow.next()
  tell({ version: 2 })
  await expect(second).rejects.toThrow("revision")
})

const offered = {
  catalog: { revision: 1, source: "baseline", overrideState: "none" },
  snapshotId: 1,
  gatewayEpoch: "0123456789abcdef0123456789abcdef",
  defaultAgent: "claude",
  nativeHooks: { claude: "off", codex: "off" },
  launchSources: [],
  runtimes: [],
  items: [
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
          startLevels: [],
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

it("[FOLLOW-022|test|read-as-they-are-listed] follows the agents as they are listed, and throws ones it cannot read", async () => {
  const { connection, follower } = followed()
  const agents = clientFollows(follower).agents.follow()
  const tell = (change: unknown) =>
    connection.say("changed", { followId: "f1", whole: true, change })
  const first = agents.next()
  expect(connection.sends).toMatchObject([
    { method: "agents.follow", params: { followId: "f1" } },
  ])
  tell(offered)
  expect((await first).value).toEqual({ start: true, changes: [offered], more: false })
  const second = agents.next()
  tell({ ...offered, defaultAgent: "nobody" })
  await expect(second).rejects.toThrow("Default agent is not configured")
  const strange = clientFollows(follower).agents.follow().next()
  connection.say("changed", { followId: "f2", change: { ...offered, more: 1 } })
  await expect(strange).rejects.toThrow("unexpected more")
})

function card(issueId: string, changeSeq: number): IssueCard {
  return {
    issueId: `iss_${issueId.padStart(32, "0")}`,
    number: Number(issueId),
    projectId: "default",
    title: `Issue ${issueId}`,
    descriptionBytes: 0,
    status: "todo",
    priority: "none",
    labels: [],
    external: [],
    createdBy: { kind: "person", id: "owner" },
    createdAtMs: 1,
    updatedAtMs: 1,
    revision: 1,
    changeSeq,
    helpers: [],
    helperCount: 0,
    entryCount: 0,
    lastEntryAtMs: 1,
    childCount: 0,
    doneChildren: 0,
  } as IssueCard
}

const source = {
  projectId: "default",
  source: { kind: "nessa", state: "armed" },
  sync: { state: "off", sourceRevision: 1 },
}

describe("following issues", () => {
  it("[FOLLOW-025|test|read-in-the-client] asks for what to follow and gives each task and fact", async () => {
    const { connection, follower } = followed()
    const what = {
      projectId: "default",
      owner: { kind: "person" as const, id: "someone" },
      closedSince: 5,
    }
    const issues = clientFollows(follower).issues.follow(what)
    const first = issues.next()
    expect(connection.sends).toMatchObject([
      { method: "issues.follow", params: { followId: "f1", ...what } },
    ])
    const changes = [
      { issue: card("1", 3) },
      { source },
      { github: { reads: [{ issueId: card("1", 3).issueId, mark: 4 }] } },
      { counts: { projects: [{ projectId: "default", open: 1 }] } },
    ]
    changes.forEach((change, at) =>
      connection.say("changed", {
        followId: "f1",
        change,
        place: "p",
        ...(at === 0 ? { whole: true } : {}),
        ...(at < changes.length - 1 ? { more: true } : {}),
      }),
    )
    const given = [(await first).value, (await issues.next()).value]
    expect(given.map((step) => step?.start)).toEqual([true, false])
    expect(given.flatMap((step) => step?.changes)).toEqual(changes)
    await issues.return()
  })

  it("[FOLLOW-025|test|read-in-the-client] throws what it cannot read", async () => {
    const provider = { ...source, source: { kind: "provider", state: "pending" } }
    for (const change of [
      {},
      { source, counts: { projects: [] } },
      { source: provider },
      { source: { ...source, source: { kind: "linear", state: "armed" } } },
      { source: { ...source, sync: { state: "off" } } },
      { issue: { ...card("1", 3), changeSeq: -1 } },
      { github: { reads: [{ mark: 4 }] } },
      { more: true },
    ]) {
      const { connection, follower } = followed()
      const next = clientFollows(follower).issues.follow().next()
      connection.say("changed", { followId: "f1", whole: true, place: "p", change })
      await expect(next, JSON.stringify(change)).rejects.toThrow()
    }
  })
})

it("[FOLLOW-042|test|records-in-every-client] follows a plugin's records, from any program that holds its key", async () => {
  const { connection, follower } = followed()
  const records = clientFollows(follower).records.follow(
    { prefix: "todo/" },
    { after: "4" },
  )
  const first = records.next()
  expect(connection.sends).toMatchObject([
    { method: "records.follow", params: { followId: "f1", prefix: "todo/", after: "4" } },
  ])
  const change = {
    key: "todo/a",
    json: "1",
    revision: 5,
    sessionId: "11111111-1111-4111-8111-111111111111",
  }
  connection.say("changed", { followId: "f1", change, place: "5" })
  expect((await first).value).toMatchObject({ start: false, changes: [change] })
  const next = records.next()
  connection.say("changed", { followId: "f1", change: { key: "todo/a" }, place: "6" })
  await expect(next).rejects.toThrow()
})

it("[WORKFLOW-027|test|in-every-client] follows workflows, the runs of one and one run", async () => {
  const run = {
    runId: "run",
    standing: "running",
    tries: 1,
    startedAtMs: 1,
  }
  const view = {
    ...run,
    workflowId: "refunds",
    revision: 1,
    steps: [{ stepId: "start", standing: "done" }],
  }
  const list = { workflowId: "refunds", name: "Refunds", revision: 1, changedAtMs: 1 }
  for (const [method, params, change] of [
    ["workflows.followList", {}, { items: [list], complete: true }],
    [
      "workflowRuns.followList",
      { workflowId: "refunds" },
      { items: [run], complete: true },
    ],
    ["workflowRuns.followView", { runId: "run" }, view],
  ] as const) {
    const { connection, follower } = followed()
    const { workflows } = clientFollows(follower)
    const following = {
      "workflows.followList": () => workflows.followList(),
      "workflowRuns.followList": () => workflows.followRunList("refunds"),
      "workflowRuns.followView": () => workflows.followRunView("run"),
    }[method]()
    const first = following.next()
    expect(connection.sends).toMatchObject([
      { method, params: { followId: "f1", ...params } },
    ])
    connection.say("changed", { followId: "f1", whole: true, change })
    expect((await first).value).toMatchObject({ start: true, changes: [change] })
    const next = following.next()
    connection.say("changed", { followId: "f1", whole: true, change: { odd: 1 } })
    await expect(next).rejects.toThrow()
  }
})

it("[BOOKMARKS-011|test|followed-from-the-client] follows the bookmarks, and throws what it cannot read", async () => {
  const { connection, follower } = followed()
  const bookmarks = clientFollows(follower).window.followBookmarks()
  const first = bookmarks.next()
  expect(connection.sends).toMatchObject([
    { method: "bookmarks.follow", params: { followId: "f1" } },
  ])
  const items = [
    { itemId: "work", name: "Work" },
    { itemId: "docs", name: "Docs", url: "https://docs.test/", folderId: "work" },
  ]
  connection.say("changed", { followId: "f1", change: { revision: 3, items } })
  expect((await first).value).toMatchObject({ changes: [{ revision: 3, items }] })
  const next = bookmarks.next()
  connection.say("changed", { followId: "f1", change: { items } })
  await expect(next).rejects.toThrow()
})

it("[REMINDERS-006|test|followed-from-the-client] follows the reminders, and throws what it cannot read", async () => {
  const { connection, follower } = followed()
  const reminders = clientFollows(follower).window.followReminders()
  const first = reminders.next()
  expect(connection.sends).toMatchObject([
    { method: "reminders.follow", params: { followId: "f1" } },
  ])
  const items = [
    { sessionId: "10000000-0000-4000-8000-000000000001", untilMs: 5 },
    { sessionId: "10000000-0000-4000-8000-000000000002" },
  ]
  connection.say("changed", { followId: "f1", change: { revision: 3, items } })
  expect((await first).value).toMatchObject({ changes: [{ revision: 3, items }] })
  const next = reminders.next()
  connection.say("changed", { followId: "f1", change: { items } })
  await expect(next).rejects.toThrow()
})

it("follows the kept pages, and throws what it cannot read (CHATVIEW-027)", async () => {
  const { connection, follower } = followed()
  const kept = clientFollows(follower).artifacts.followKeptPages()
  const first = kept.next()
  expect(connection.sends).toMatchObject([
    { method: "keptPages.follow", params: { followId: "f1" } },
  ])
  const page = {
    artifactId: "0123456789abcdef0123456789abcdef",
    version: 2,
    title: "Tempo",
    digest: `sha256:${"a".repeat(64)}`,
    size: 40,
  }
  connection.say("changed", { followId: "f1", change: { pages: [page] } })
  expect((await first).value).toMatchObject({ changes: [{ pages: [page] }] })
  const next = kept.next()
  connection.say("changed", { followId: "f1", change: { pages: [{ title: "Tempo" }] } })
  await expect(next).rejects.toThrow()
})

it("follows browser agent tabs, and throws what it cannot read", async () => {
  const { connection, follower } = followed()
  const agentTabs = clientFollows(follower).window.followAgentTabs()
  const first = agentTabs.next()
  expect(connection.sends).toMatchObject([
    { method: "window.followAgentTabs", params: { followId: "f1" } },
  ])
  connection.say("changed", { followId: "f1", change: { tabs: ["web:1", "web:2"] } })
  expect((await first).value).toMatchObject({ changes: [{ tabs: ["web:1", "web:2"] }] })
  const next = agentTabs.next()
  connection.say("changed", { followId: "f1", change: { tabs: [42] } })
  await expect(next).rejects.toThrow()
})

it("follows project rule changes, and throws what it cannot read", async () => {
  const { connection, follower } = followed()
  const rules = clientFollows(follower).projects.followRules()
  const first = rules.next()
  expect(connection.sends).toMatchObject([
    { method: "projects.followRules", params: { followId: "f1" } },
  ])
  connection.say("changed", { followId: "f1", change: { revision: 1 } })
  expect((await first).value).toMatchObject({ changes: [{ revision: 1 }] })
  const next = rules.next()
  connection.say("changed", { followId: "f1", change: { revision: -1 } })
  await expect(next).rejects.toThrow()
})
