import { randomUUID } from "node:crypto"
import { setTimeout as sleep } from "node:timers/promises"
import { MODELS } from "../../../../scripts/mcp-test-server/local-gateway.mjs"
import { turnEnded } from "../../../../scripts/mcp-test-server/evidence.mjs"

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

/** What `issue.setStatus` does to a new (todo) task to leave it in `state`. */
const TASK_ACTIONS = { done: "close", canceled: "cancel", backlog: "park" }

async function seedTask(client, projectId, task, parent) {
  try {
    return await seedTaskOnce(client, projectId, task, parent)
  } catch (error) {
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
  // Moved before its sub-tasks are added, so the version it was made at holds.
  const action = TASK_ACTIONS[task.state]
  if (action)
    await client.issues.setStatus({
      issue: issue.issueId,
      version: issue.version,
      action,
    })
  for (const sub of task.subs ?? []) await seedTask(client, projectId, sub, issue.issueId)
  return 1 + (task.subs?.length ?? 0)
}

/** Every project's tasks, one project at a time: a handful of calls each. */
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
