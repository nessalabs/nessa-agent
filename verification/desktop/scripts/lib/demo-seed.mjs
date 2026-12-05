import { randomUUID } from "node:crypto"
import { spawnSync } from "node:child_process"
import { mkdirSync, writeFileSync } from "node:fs"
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

async function untilAnswered(client, conversationId, text, now, settled = turnEnded) {
  const end = now() + TURN_DEADLINE_MS
  let last
  do {
    const view = await client.conversation.read(conversationId)
    last = view.messages.findLast((message) => message.userText === text)
    if (last && settled(last.status, view)) return last.status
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
  { kind: "changes", title: "Changes on a branch", ends: "completed" },
  { kind: "plan", title: "A plan in the tray", ends: "completed" },
  { kind: "question", title: "Waiting on your answer", ends: "question" },
  { kind: "permission", title: "Asking before it acts", ends: "permission" },
  { kind: "publish", title: "A report in Outputs", ends: "completed" },
  { kind: "retry", title: "Recovered after a retry", ends: "retried" },
  { kind: "table", title: "A table and a command", ends: "completed" },
  { kind: "fail", title: "A turn that failed", ends: "failed" },
  { kind: "limit", title: "Usage limit reached", ends: "failed" },
]

function tourRepository(scratch) {
  const folder = join(scratch, "ui-tour")
  mkdirSync(folder)
  const git = (...args) => {
    const ran = spawnSync("git", ["-c", "init.defaultBranch=main", ...args], {
      cwd: folder,
      env: {
        ...process.env,
        GIT_AUTHOR_NAME: "Nessa demo",
        GIT_AUTHOR_EMAIL: "demo@example.com",
        GIT_COMMITTER_NAME: "Nessa demo",
        GIT_COMMITTER_EMAIL: "demo@example.com",
      },
      encoding: "utf8",
    })
    if (ran.status !== 0) throw new Error(`git ${args.join(" ")}: ${ran.stderr}`)
  }
  git("init", "-q")
  mkdirSync(join(folder, "src"))
  writeFileSync(join(folder, DEMO_EDITS[0]), `${BEFORE}\n`)
  writeFileSync(join(folder, "README.md"), "# Tour\n")
  git("add", ".")
  git("-c", "commit.gpgsign=false", "commit", "-qm", "Start the tour")
  git("checkout", "-qb", "tour/cache-reads")
  return folder
}

const opened = {
  completed: (status) => turnEnded(status),
  failed: (status) => turnEnded(status),
  retried: (status) => status === "completed",
  question: (_status, view) => (view.questions?.length ?? 0) > 0,
  permission: (_status, view) => (view.permissions?.length ?? 0) > 0,
}

export async function seedTour(client, { scratch, agent, now = Date.now }) {
  const folder = tourRepository(scratch)
  const channel = await client.channels.create({
    requestId: randomUUID(),
    name: "UI tour",
    folder,
    agent,
    model: MODELS[agent],
    coordinator: false,
  })
  const chats = []
  for (const chat of TOUR_CHATS.filter(
    (each) => each.ends !== "question" || agent === "claude",
  )) {
    const conversationId = randomUUID()
    await client.conversation.create({
      conversationId,
      agent,
      channelId: channel.channelId,
    })
    const text = TOUR[chat.kind]
    await client.conversation.submit(client.conversation.prepare(conversationId, text))
    const status = await untilAnswered(
      client,
      conversationId,
      text,
      now,
      opened[chat.ends],
    )
    const reached =
      chat.ends === "question" || chat.ends === "permission"
        ? !turnEnded(status)
        : status === (chat.ends === "retried" ? "completed" : chat.ends)
    if (!reached)
      throw new DemoSeedFailure(
        chat.title,
        1,
        `the turn ended ${status}, not ${chat.ends}`,
      )
    await client.conversation.rename(conversationId, chat.title)
    chats.push({ conversationId, title: chat.title })
  }
  return { channelId: channel.channelId, folder, chats, git: gitTooOld() }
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
