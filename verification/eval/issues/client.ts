import { readFileSync } from "node:fs"
import type { IssueCard, IssueCursor, NessaClient } from "@nessa/client"
import type { GatewayEndpoint, World } from "../src/api.ts"
import { NotReachedError } from "../src/api.ts"

type ClientModule = typeof import("@nessa/client")

let loaded: Promise<ClientModule> | undefined

async function clientModule(): Promise<ClientModule> {
  loaded ??= (async () => {
    const { register } = await import("tsx/esm/api")
    register()
    return import("@nessa/client")
  })()
  return loaded
}

let instances = 0

export async function connectOwner(gateway: GatewayEndpoint): Promise<NessaClient> {
  const { NessaClient } = await clientModule()
  instances += 1
  const instance = `eval-issues-${process.pid}-${instances}`
  return NessaClient.connect({
    stage: "ci",
    url: gateway.url.replace(/^http/, "ws"),
    role: "surface",
    surface: { kind: "panel", instance },
    client: { id: instance, version: "0.1.0", platform: "node" },
    profile: "product",
    auth: { credential: readFileSync(gateway.ownerTokenFile, "utf8").trim() },
  })
}

export function endpoint(world: World): GatewayEndpoint {
  if (world.gateway === undefined) throw new NotReachedError(["world.local"])
  return world.gateway
}

export async function asOwner<T>(
  gateway: GatewayEndpoint,
  use: (client: NessaClient) => Promise<T>,
): Promise<T> {
  const client = await connectOwner(gateway)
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
    const page = await client.issues.list({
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
