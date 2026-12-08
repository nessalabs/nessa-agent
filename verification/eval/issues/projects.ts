import { randomUUID } from "node:crypto"
import type { NessaClient } from "@nessa/client"
import { LEAD_AGENT } from "./world.ts"

export async function secondProject(client: NessaClient): Promise<string> {
  const made = await client.channels.create({
    requestId: randomUUID(),
    name: "Second project",
    agent: LEAD_AGENT,
    model: "sonnet",
    coordinator: false,
  })
  return made.channelId
}
