import { randomUUID } from "node:crypto"
import { spawnSync } from "node:child_process"
import { mkdirSync, rmSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { setTimeout as sleep } from "node:timers/promises"
import { MODELS } from "../../../../scripts/mcp-test-server/local-gateway.mjs"
import { turnEnded } from "../../../../scripts/mcp-test-server/evidence.mjs"
import {
  BEFORE,
  DEMO_EDITS,
  TOUR,
} from "../../../../scripts/mcp-test-server/scenarios/demo.mjs"

export const TURN_DEADLINE_MS = 120_000
const POLL_MS = 200

export class DemoSeedFailure extends Error {
  constructor(title, turn, detail, options) {
    super(turn ? `${title}, turn ${turn}: ${detail}` : `${title}: ${detail}`, options)
    this.name = "DemoSeedFailure"
  }
}

async function untilAnswered(client, conversationId, text, now) {
  const end = now() + TURN_DEADLINE_MS
  let last
  do {
    const view = await client.conversation.read(conversationId)
    last = view.messages.findLast((message) => message.userText === text)
    if (last && turnEnded(last.status)) return last.status
    await sleep(POLL_MS)
  } while (now() < end)
  return last?.status ?? "absent"
}

export async function seedChat(
  client,
  chat,
  { channelId, now = Date.now, onTurn = () => {} } = {},
) {
  const conversationId = randomUUID()
  await client.conversation.create({
    conversationId,
    agent: chat.agent,
    ...(channelId ? { channelId } : {}),
  })
  for (const [index, said] of chat.prompts.entries()) {
    await client.conversation.submit(
      client.conversation.prepare(conversationId, said.text),
    )
    const status = await untilAnswered(client, conversationId, said.text, now)
    if (status !== "completed")
      throw new DemoSeedFailure(chat.title, index + 1, `the turn ended ${status}`)
    onTurn(index + 1)
  }
  await client.conversation.rename(conversationId, chat.title)
  return { conversationId, title: chat.title, turns: chat.prompts.length }
}

const TASK_ACTIONS = { done: "close", canceled: "cancel", backlog: "park" }

async function seedTask(client, projectId, task, parent) {
  try {
    return await seedTaskOnce(client, projectId, task, parent)
  } catch (error) {
    if (error instanceof DemoSeedFailure) throw error
    throw new DemoSeedFailure(`task "${task.title}"`, 0, error.message, { cause: error })
  }
}

async function seedTaskOnce(client, projectId, task, parent) {
  const made = await client.issues.create({
    projectId,
    title: task.title,
    ...(task.priority && task.priority !== "none" ? { priority: task.priority } : {}),
    ...(parent ? { parent } : {}),
  })
  const issue = made.issue ?? made
  const action = TASK_ACTIONS[task.state]
  if (action)
    await client.issues.setStatus({
      issue: issue.issueId,
      version: issue.version,
      action,
    })
  let count = 1
  for (const sub of task.subs ?? [])
    count += await seedTask(client, projectId, sub, issue.issueId)
  return count
}

export async function seedTasks(client, channels) {
  let count = 0
  for (const channel of channels)
    for (const task of channel.tasks ?? [])
      count += await seedTask(client, channel.channelId, task)
  return count
}

async function pool(jobs, width) {
  const results = new Array(jobs.length)
  let next = 0
  const failures = []
  await Promise.all(
    Array.from({ length: Math.min(width, jobs.length) }, async () => {
      while (next < jobs.length && failures.length === 0) {
        const at = next
        next += 1
        try {
          results[at] = await jobs[at]()
        } catch (error) {
          failures.push(error)
        }
      }
    }),
  )
  if (failures.length > 0) throw failures[0]
  return results
}

export async function seedDemo(
  client,
  plan,
  { parallel = 4, report = () => {}, now } = {},
) {
  const started = (now ?? Date.now)()
  const channels = []
  for (const project of plan.projects) {
    const channel = await client.channels.create({
      requestId: randomUUID(),
      name: project.name,
      agent: project.agent,
      model: MODELS[project.agent],
      coordinator: false,
    })
    channels.push({ ...project, channelId: channel.channelId })
  }
  const tasks = await seedTasks(client, channels)
  if (tasks > 0) report(`seeded ${tasks} tasks`)
  let done = 0
  const total =
    channels.reduce((sum, each) => sum + each.chats.length, 0) + plan.loose.length
  const counted = (seeded) => {
    done += 1
    if (done % 10 === 0 || done === total) report(`seeded ${done}/${total} chats`)
    return seeded
  }
  const jobs = [
    ...channels.flatMap((channel) =>
      channel.chats.map(
        (chat) => async () =>
          counted({
            ...(await seedChat(client, chat, { channelId: channel.channelId, now })),
            project: channel.name,
          }),
      ),
    ),
    ...plan.loose.map(
      (chat) => async () => counted(await seedChat(client, chat, { now })),
    ),
  ]
  const longJob = plan.long
    ? seedChat(client, plan.long, {
        now,
        onTurn: (turn) => {
          if (turn % 100 === 0)
            report(`long chat: ${turn}/${plan.long.prompts.length} turns`)
        },
      }).then((seeded) => {
        report(`seeded the long chat: ${seeded.turns} turns`)
        return seeded
      })
    : Promise.resolve(null)
  const [chats, long] = await Promise.all([pool(jobs, parallel), longJob])
  return {
    channels: channels.map(({ name, channelId }) => ({ name, channelId })),
    chats,
    tasks,
    long,
    ms: (now ?? Date.now)() - started,
  }
}

export const TOUR_CHATS = [
  { kind: "changes", title: "Changes on a branch", shows: "completed" },
  { kind: "plan", title: "A plan in the tray", shows: "completed" },
  { kind: "question", title: "Waiting on your answer", shows: "question" },
  { kind: "permission", title: "Asking before it acts", shows: "permission" },
  { kind: "publish", title: "A report in Outputs", shows: "completed" },
  { kind: "retry", title: "Recovered after a retry", shows: "completed" },
  { kind: "table", title: "A table and a command", shows: "completed" },
  { kind: "fail", title: "A turn that failed", shows: "failed" },
  { kind: "limit", title: "Usage limit reached", shows: "failed" },
]

const GIT_PLACES = [
  "GIT_DIR",
  "GIT_WORK_TREE",
  "GIT_INDEX_FILE",
  "GIT_COMMON_DIR",
  "GIT_OBJECT_DIRECTORY",
  "GIT_ALTERNATE_OBJECT_DIRECTORIES",
  "GIT_CEILING_DIRECTORIES",
  "GIT_CONFIG",
  "GIT_CONFIG_COUNT",
  "GIT_CONFIG_PARAMETERS",
  "GIT_NAMESPACE",
]

export function withoutGitPlaces(env) {
  return Object.fromEntries(
    Object.entries(env).filter(
      ([key]) => !GIT_PLACES.includes(key) && !/^GIT_CONFIG_(KEY|VALUE)_\d+$/.test(key),
    ),
  )
}

function tourGit(folder, outer) {
  const env = withoutGitPlaces(outer)
  return (...args) => {
    const ran = spawnSync("git", ["-c", "init.defaultBranch=main", ...args], {
      cwd: folder,
      env: {
        ...env,
        GIT_CONFIG_GLOBAL: "/dev/null",
        GIT_CONFIG_NOSYSTEM: "1",
        GIT_AUTHOR_NAME: "Nessa demo",
        GIT_AUTHOR_EMAIL: "demo@example.com",
        GIT_COMMITTER_NAME: "Nessa demo",
        GIT_COMMITTER_EMAIL: "demo@example.com",
      },
      encoding: "utf8",
    })
    if (ran.status !== 0)
      throw new Error(
        `git ${args.find((arg) => !arg.startsWith("-") && !arg.includes("="))} failed: ${ran.error?.message ?? ran.stderr.trim()}`,
      )
  }
}

export function tourRepository(scratch, tooOld = gitTooOld(), outer = process.env) {
  const folder = join(scratch, "ui-tour")
  mkdirSync(join(folder, "src"), { recursive: true })
  writeFileSync(join(folder, DEMO_EDITS[0]), BEFORE)
  writeFileSync(join(folder, "README.md"), "# Tour\n")
  writeFileSync(join(folder, ".gitignore"), "reports/\n")
  if (tooOld) return { folder, note: `${tooOld}, so the tour's Changes row stays hidden` }
  try {
    const git = tourGit(folder, outer)
    git("init", "-q", "--template=")
    git("add", ".")
    git(
      "-c",
      "commit.gpgsign=false",
      "commit",
      "-q",
      "--no-verify",
      "-m",
      "Start the tour",
    )
    git("checkout", "-qb", "tour/cache-reads")
    return { folder, note: null }
  } catch (error) {
    rmSync(join(folder, ".git"), { recursive: true, force: true })
    return { folder, note: `${error.message}; the tour's Changes row stays hidden` }
  }
}

const shows = {
  completed: (status) => status === "completed",
  failed: (status) => status === "failed",
  question: (_status, view) => (view.questions?.length ?? 0) > 0,
  permission: (_status, view) => (view.permissions?.length ?? 0) > 0,
}

async function untilShown(client, conversationId, text, now, shown) {
  const end = now() + TURN_DEADLINE_MS
  let status = "absent"
  do {
    const view = await client.conversation.read(conversationId)
    const last = view.messages.findLast((message) => message.userText === text)
    status = last?.status ?? "absent"
    if (last && shown(status, view)) return { status, shown: true }
    if (last && turnEnded(status) && last.retryOwed !== true)
      return { status, shown: false }
    await sleep(POLL_MS)
  } while (now() < end)
  return { status, shown: false }
}

export async function seedTour(client, { scratch, agents, now = Date.now }) {
  const [agent] = agents
  const { folder, note } = tourRepository(scratch)
  const notes = note ? [note] : []
  const channel = await client.channels.create({
    requestId: randomUUID(),
    name: "UI tour",
    folder,
    agent,
    model: MODELS[agent],
    coordinator: false,
  })
  const chats = []
  for (const chat of TOUR_CHATS) {
    const asker =
      chat.shows === "question" ? (agents.includes("claude") ? "claude" : null) : agent
    if (!asker) {
      notes.push(`no claude agent, so the tour has no "${chat.title}" chat`)
      continue
    }
    const conversationId = randomUUID()
    await client.conversation.create({
      conversationId,
      agent: asker,
      channelId: channel.channelId,
    })
    const text = TOUR[chat.kind]
    await client.conversation.submit(client.conversation.prepare(conversationId, text))
    const { status, shown } = await untilShown(
      client,
      conversationId,
      text,
      now,
      shows[chat.shows],
    )
    if (!shown)
      throw new DemoSeedFailure(
        chat.title,
        1,
        `the turn was ${status}, not ${chat.shows}`,
      )
    await client.conversation.rename(conversationId, chat.title)
    chats.push({ conversationId, title: chat.title })
  }
  return { channelId: channel.channelId, folder, chats, notes }
}

const CHANGES_GIT = [2, 44]

export function gitTooOld(
  said = spawnSync("git", ["--version"], { encoding: "utf8" }).stdout,
) {
  const found = /(\d+)\.(\d+)/.exec(said ?? "")
  if (!found) return "git was not found"
  const [major, minor] = [Number(found[1]), Number(found[2])]
  const [wantMajor, wantMinor] = CHANGES_GIT
  return major > wantMajor || (major === wantMajor && minor >= wantMinor)
    ? null
    : `git ${major}.${minor} is older than ${wantMajor}.${wantMinor}`
}
