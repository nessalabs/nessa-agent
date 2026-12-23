import type { Issue } from "@nessa/client/internal"
import type { PersonClient } from "../../src/api.ts"
import { LEAD_AGENT } from "../world.ts"

export type Seeded = "todo" | "backlog" | "working" | "done" | "canceled"

const MOVE: Readonly<Record<Seeded, "park" | "close" | "cancel" | undefined>> = {
  todo: undefined,
  backlog: "park",
  working: undefined,
  done: "close",
  canceled: "cancel",
}

export async function seedIssue(
  client: PersonClient,
  title: string,
  status: Seeded,
  projectId = "default",
): Promise<Issue> {
  const opened = (
    await client.calls.issues.create({
      projectId,
      title,
      ...(status === "working" ? { startLead: { agent: LEAD_AGENT } } : {}),
    })
  ).issue
  const action = MOVE[status]
  if (action === undefined) return opened
  return client.calls.issues
    .setStatus({ issue: opened.issueId, version: opened.version, action })
    .then(({ issue }) => issue)
}
