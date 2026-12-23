import { randomUUID } from "node:crypto"
import type { NessaClient } from "@nessa/client/internal"
import { LEAD_AGENT } from "./world.ts"

export async function secondProject(client: NessaClient): Promise<string> {
  const lead = (await client.agents.list()).agents.find(
    (each) => each.agent === LEAD_AGENT,
  )
  if (lead === undefined)
    throw new Error(`the gateway has no ${LEAD_AGENT} agent configured`)
  const made = await client.channels.create({
    requestId: randomUUID(),
    name: "Second project",
    agent: LEAD_AGENT,
    model: lead.defaultModel,
    coordinator: false,
  })
  return made.channelId
}
