import { describe, expect, it } from "vitest"
import { clientFollows } from "./client-follows.js"
import type { IssueCard } from "../generated/product.js"
import { followed } from "./testing/followed.js"

const id = (at: number) => `00000000-0000-4000-8000-00000000000${at}`
const row = (at: number) => ({
  conversationId: id(at),
  title: "t",
  preview: "p",
  createdAtMs: 1,
  updatedAtMs: at,
  archived: false,
})
const live = { part: 0, of: 1, serverNowMs: 5, conversations: [] as object[] }
const shared = { part: 0, of: 1, complete: true, conversations: [] as object[] }

describe("following the list of chats", () => {
  it("[FOLLOW-032|test|read-in-the-client] asks for active or archived chats and gives each change", async () => {
    const { connection, follower } = followed()
    const list = clientFollows(follower).sessions.followList({ archived: false })
    const first = list.next()
    expect(connection.sends).toMatchObject([
      { method: "conversation.followList", params: { followId: "f1", archived: false } },
    ])
    const changes = [
      { live: { ...live, conversations: [{ conversationId: id(1), running: true }] } },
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
    const one = { conversationId: id(1), running: false }
    for (const change of [
      {},
      { removed: id(1), live },
      { rows: [{ ...row(1), archived: true }] },
      { rows: [row(1), row(1)] },
      { rows: [{ ...row(1), conversationId: "elsewhere" }] },
      { live: { ...live, part: 1 } },
      { live: { ...live, conversations: [one, one] } },
      { live: { ...live, conversations: [{ ...one, runningSinceMs: 1 }] } },
      { shared: { ...shared, conversations: [{ ...row(1), archived: true }] } },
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
    { method: "artifact.follow", params: { followId: "f1", artifactId } },
  ])
  tell({ version: 2, change: 4 })
  expect((await first).value).toEqual({
    start: true,
    more: false,
    changes: [{ version: 2, change: 4 }],
  })
  const second = follow.next()
  tell({ version: 2 })
  await expect(second).rejects.toThrow("change")
})

const offered = {
  catalog: { revision: 1, source: "baseline", overrideState: "none" },
  snapshotId: 1,
  gatewayEpoch: "0123456789abcdef0123456789abcdef",
  defaultAgent: "claude",
  nativeHooks: { claude: "off", codex: "off" },
  launchSources: [],
  runtimes: [],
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
    createdAt: 1,
    updatedAt: 1,
    version: 1,
    changeSeq,
    helpers: [],
    helperCount: 0,
    entryCount: 0,
    lastEntryAt: 1,
    childCount: 0,
    doneChildren: 0,
  } as IssueCard
}

const source = {
  projectId: "default",
  source: { kind: "nessa", state: "armed" },
  sync: { state: "off", sourceVersion: 1 },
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
      { method: "issue.follow", params: { followId: "f1", ...what } },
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
