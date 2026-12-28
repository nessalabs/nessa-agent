import { randomUUID } from "node:crypto"
import type { WindowClient } from "@nessa/client/internal"
import { LEAD_AGENT } from "./world.ts"

export async function secondProject(
  client: WindowClient,
  name = "Second project",
): Promise<string> {
  const lead = (await client.agents.list()).items.find(
    (each) => each.agent === LEAD_AGENT,
  )
  if (lead === undefined)
    throw new Error(`the gateway has no ${LEAD_AGENT} agent configured`)
  const made = (
    await client.projects.create(
      {
        name,
        agent: LEAD_AGENT,
        model: lead.defaultModel,
        coordinator: false,
      },
      { requestId: randomUUID() },
    )
  ).project
  return made.projectId
}
