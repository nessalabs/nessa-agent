import { randomUUID } from "node:crypto"
import type { Person, PersonClient, World } from "../src/api.ts"
import { asOwner } from "./client.ts"

export type ProviderCard = { title: string; status: string; issueId: string }

export type ProviderSource = {
  lastOutcome(client: PersonClient): Promise<string | undefined>
  sync(client: PersonClient): Promise<void>
  board(client: PersonClient): Promise<readonly ProviderCard[]>
  discussion(
    client: PersonClient,
    issueId: string,
  ): Promise<{ body: string; comments: readonly { author: string; body: string }[] }>
}

export type ProviderBinding = {
  readonly program: string
  readonly scopes: readonly string[]
  readonly providerId: string
  readonly env?: Readonly<Record<string, string>>
}

function providerEnv(
  session: { organizationId: string; principalId: string },
  binding: ProviderBinding,
  instance: string,
): Record<string, string> {
  return {
    ...binding.env,
    NESSA_ISSUE_PROVIDER_PROGRAM: binding.program,
    NESSA_ISSUE_PROVIDER_PROTOCOL: "mcp",
    NESSA_ISSUE_PROVIDER_SCOPE: binding.scopes.join(" "),
    NESSA_ISSUE_PROVIDER_ORGANIZATION: session.organizationId,
    NESSA_ISSUE_PROVIDER_PRINCIPAL: session.principalId,
    NESSA_ISSUE_PROVIDER_ID: binding.providerId,
    NESSA_ISSUE_PROVIDER_PROJECT: "default",
    NESSA_ISSUE_PROVIDER_INSTANCE: instance,
  }
}

export async function bindProvider(
  world: World,
  people: Readonly<Record<string, Person>>,
  binding: ProviderBinding,
): Promise<ProviderSource & { restart(): Promise<void> }> {
  const session = await asOwner(people, (client) => client.connection.get())
  const env = providerEnv(session, binding, randomUUID())
  await world.server.restart({ env })
  const version = async (client: PersonClient) =>
    (await client.issues.getSource({ projectId: "default" })).sync.sourceRevision
  await asOwner(people, async (client) =>
    client.issues.setSource({
      projectId: "default",
      source: { kind: "provider", providerId: binding.providerId },
      ifSourceRevision: await version(client),
    }),
  )
  return {
    async restart() {
      await world.server.restart({ env })
    },
    async lastOutcome(client) {
      return (await client.issues.getSource({ projectId: "default" })).sync.lastOutcome
    },
    async sync(client) {
      await client.issues.syncSource({
        projectId: "default",
        ifSourceRevision: await version(client),
      })
    },
    async board(client) {
      const providerSourceVersion = await version(client)
      const { providerBoard } = await client.issues.list({
        projectId: "default",
        ifSourceRevision: providerSourceVersion,
      })
      if (providerBoard === undefined) throw new Error("no provider board was answered")
      return providerBoard.issues.map((card) => ({
        title: card.title,
        status: card.status,
        issueId: card.issueId,
      }))
    },
    async discussion(client, issueId) {
      const providerSourceVersion = await version(client)
      const { providerBoard } = await client.issues.list({
        projectId: "default",
        ifSourceRevision: providerSourceVersion,
        providerDiscussionFor: issueId,
      })
      const card = providerBoard?.issues.find((each) => each.issueId === issueId)
      if (card?.discussion === undefined) throw new Error("no discussion was answered")
      return card.discussion
    },
  }
}
