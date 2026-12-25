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
  const { sessionId: conversationId } = await client.sessions.create({
    sessionId: crypto.randomUUID(),
  })
  const { turnId: executionId } = await client.sessions.send(
    {
      sessionId: conversationId,
      turnId: crypto.randomUUID(),
      text,
      attachments: [],
      files: [],
    },
    { requestId: crypto.randomUUID() },
  )
  return { sessionId: conversationId, turnId: executionId }
}
