import { randomUUID } from "node:crypto"
import type { NessaClient } from "@nessa/client"

export async function secondProject(client: NessaClient): Promise<string> {
  const made = await client.channels.create({
    requestId: randomUUID(),
    name: "Second project",
    agent: "claude",
    model: "sonnet",
    coordinator: false,
  })
  return made.channelId
}
