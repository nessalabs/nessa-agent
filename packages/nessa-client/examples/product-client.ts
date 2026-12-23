import {
  ClientRole,
  ClientPlatform,
  SurfaceKind,
  ConnectionProfile,
  Stage,
  connect,
  type ConnectedClient,
} from "../src/entrances/node.js"

/** Caller loads credential evidence from its own private storage. */
export async function checkHealth(credential: string) {
  const client = await connect({
    profile: ConnectionProfile.Product,
    stage: Stage.Dev,
    role: ClientRole.Surface,
    surface: { kind: SurfaceKind.Cli, instance: "terminal" },
    client: { id: "terminal", version: "1.0.0", platform: ClientPlatform.Node },
    auth: { credential },
  })
  try {
    return await client.connection.getGatewayHealth()
  } finally {
    client.close()
  }
}

export async function startSession(client: ConnectedClient, text: string) {
  const { conversationId } = await client.sessions.create({
    conversationId: crypto.randomUUID(),
  })
  const { executionId } = await client.sessions.send(
    {
      conversationId,
      executionId: crypto.randomUUID(),
      text,
      attachments: [],
      files: [],
    },
    { requestId: crypto.randomUUID() },
  )
  return { conversationId, executionId }
}
