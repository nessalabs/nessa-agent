import type { AgentFrame, AgentHandle } from "../src/api.ts"
import { waitFor } from "../src/index.ts"

export type Sessions = {
  readonly made: readonly string[]
  readonly deleted: ReadonlySet<string>
}

type Rpc = {
  readonly id?: unknown
  readonly method?: unknown
  readonly params?: {
    readonly sessionId?: unknown
    readonly mcpServers?: readonly { readonly name?: unknown }[]
  }
  readonly result?: { readonly sessionId?: unknown }
}

const rpc = (frame: AgentFrame): Rpc =>
  typeof frame.frame === "object" && frame.frame !== null ? (frame.frame as Rpc) : {}

export async function sessions(agent: AgentHandle): Promise<Sessions> {
  const frames = await agent.frames()
  const asked = new Set(
    frames
      .filter(
        (each) => each.direction === "received" && rpc(each).method === "session/new",
      )
      .map((each) => JSON.stringify(rpc(each).id)),
  )
  const made = frames
    .filter(
      (each) => each.direction === "sent" && asked.has(JSON.stringify(rpc(each).id)),
    )
    .map((each) => rpc(each).result?.sessionId)
    .filter((id): id is string => typeof id === "string")
  const deleted = new Set(
    frames
      .filter(
        (each) => each.direction === "received" && rpc(each).method === "session/delete",
      )
      .map((each) => rpc(each).params?.sessionId)
      .filter((id): id is string => typeof id === "string"),
  )
  return { made, deleted }
}

export const madeSince = (before: Sessions, after: Sessions): readonly string[] =>
  after.made.filter((id) => !before.made.includes(id))

export async function sessionsThrough(
  agent: AgentHandle,
  brief: string,
  abort: AbortSignal,
): Promise<{ readonly sessions: Sessions; readonly briefed: string }> {
  const frames = await waitFor(
    () => agent.frames(),
    (now) => briefOf(now, brief) !== undefined,
    abort,
    `a prompt naming ${JSON.stringify(brief)} in the agent's frames`,
  )
  const briefed = briefOf(frames, brief) as string
  return { sessions: await sessions(agent), briefed }
}

function briefOf(frames: readonly AgentFrame[], brief: string): string | undefined {
  const prompt = frames.find(
    (each) =>
      each.direction === "received" &&
      rpc(each).method === "session/prompt" &&
      JSON.stringify(each.frame).includes(brief),
  )
  const id = prompt === undefined ? undefined : rpc(prompt).params?.sessionId
  return typeof id === "string" ? id : undefined
}
