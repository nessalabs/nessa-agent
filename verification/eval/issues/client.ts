import { readFileSync } from "node:fs"
import type { IssueCard, IssueCursor, NessaClient } from "@nessa/client/internal"
import type { GatewayEndpoint, Person, PersonClient } from "../src/api.ts"
import { connectPerson } from "../src/person.ts"

export async function asOwner<T>(
  people: Readonly<Record<string, Person>>,
  use: (client: PersonClient) => Promise<T>,
): Promise<T> {
  const owner = people.owner
  if (owner === undefined) throw new Error("the world has no person named owner")
  return use(await owner.client())
}

export async function asApp<T>(
  people: Readonly<Record<string, Person>>,
  use: (client: PersonClient) => Promise<T>,
): Promise<T> {
  const owner = people.owner
  if (owner === undefined) throw new Error("the world has no person named owner")
  return use(await owner.app())
}

export async function ownerConnection<T>(
  gateway: GatewayEndpoint,
  instance: string,
  use: (client: PersonClient) => Promise<T>,
  reconnect?: { readonly maxAttempts?: number },
): Promise<T> {
  const client = await connectPerson(
    gateway,
    `eval-issues-${instance}-${process.pid}`,
    readFileSync(gateway.ownerTokenFile, "utf8").trim(),
    "panel",
    reconnect,
  )
  try {
    return await use(client)
  } finally {
    client.close()
  }
}

export async function inAnotherWindow<T>(
  people: Readonly<Record<string, Person>>,
  use: (client: PersonClient) => Promise<T>,
): Promise<T> {
  const owner = people.owner
  if (owner === undefined) throw new Error("the world has no person named owner")
  const client = await owner.connect()
  try {
    return await use(client)
  } finally {
    client.close()
  }
}

export type Refusal = { readonly code: string; readonly details: unknown }

export async function refusal(attempt: Promise<unknown>): Promise<Refusal | undefined> {
  try {
    await attempt
    return undefined
  } catch (error) {
    const { code, details } = (error ?? {}) as { code?: unknown; details?: unknown }
    if (typeof code !== "string") throw error
    return { code, details }
  }
}

export async function everyIssue(
  client: NessaClient,
  projectId?: string,
): Promise<readonly IssueCard[]> {
  const cards: IssueCard[] = []
  let before: IssueCursor | undefined
  for (;;) {
    const page = await client.calls.issues.list({
      includeClosed: true,
      ...(projectId === undefined ? {} : { projectId }),
      ...(before === undefined ? {} : { before }),
    })
    if (page.restarted === true) cards.length = 0
    cards.push(...page.issues)
    if (!page.more || page.before === undefined) return cards
    before = page.before
  }
}
