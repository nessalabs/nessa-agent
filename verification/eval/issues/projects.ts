import { randomUUID } from "node:crypto"
import type { WindowClient } from "@nessa/client/internal"
import { LEAD_AGENT } from "./world.ts"

export async function secondProject(client: WindowClient): Promise<string> {
  const lead = (await client.agents.list()).agents.find(
    (each) => each.agent === LEAD_AGENT,
  )
  if (lead === undefined)
    throw new Error(`the gateway has no ${LEAD_AGENT} agent configured`)
  const made = (
    await client.projects.create(
      {
        name: "Second project",
        agent: LEAD_AGENT,
        model: lead.defaultModel,
        coordinator: false,
      },
      { requestId: randomUUID() },
    )
  ).channel
  return made.channelId
}
