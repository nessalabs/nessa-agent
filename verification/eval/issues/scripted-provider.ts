import { randomUUID } from "node:crypto"
import { chmodSync, copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import type { Person, PersonClient, World } from "../src/api.ts"
import { asOwner } from "./client.ts"

// The scripted MCP issue provider (scripts/providers/mcp-scripted-provider.mjs)
// as the gateway's configured provider for the owner's default project. It
// reads its world from world.json in its own directory on every call, so a
// story changes the provider's issues by rewriting that file between syncs.

const SCRIPT = new URL("../../../scripts/providers/mcp-scripted-provider.mjs", import.meta.url)

export const PROVIDER_ID = "scripted"

export type ProviderItem = {
  readonly scope: string
  readonly item: string
  readonly version: string
  readonly title: string
  readonly state?: string
  readonly classification?: "shareable" | "localOnly"
  readonly gone?: boolean
}

type WorldFile = {
  items: Record<string, ProviderItem>
  log: Array<Record<string, unknown>>
  floor: number
  page: number
}

export type ScriptedProvider = {
  /** Changes one item and logs a put of it, as the provider's feed would. */
  put(handle: string, item: ProviderItem): void
  /** Deletes one item and logs its removal. */
  remove(handle: string): void
  /** Deletes one item with nothing in the feed, and expires every cursor. */
  vanishAndExpire(handle: string): void
  /** issue.sync at the project's current provider source version. */
  sync(client: PersonClient): Promise<void>
  /** The saved mirrors the provider board lists, by title. */
  board(client: PersonClient): Promise<readonly { title: string; status: string; issueId: string }[]>
}

export async function withScriptedProvider<T>(
  world: World,
  people: Readonly<Record<string, Person>>,
  items: Record<string, ProviderItem>,
  scopes: readonly string[],
  use: (provider: ScriptedProvider) => Promise<T>,
): Promise<T> {
  const directory = join(world.server.directory, "scripted-provider")
  mkdirSync(directory, { recursive: true })
  copyFileSync(SCRIPT, join(directory, "provider.mjs"))
  const program = join(directory, "provider")
  writeFileSync(program, `#!/bin/sh\nexec "${process.execPath}" "${join(directory, "provider.mjs")}"\n`)
  chmodSync(program, 0o755)
  const file = join(directory, "world.json")
  const read = (): WorldFile => JSON.parse(readFileSync(file, "utf8")) as WorldFile
  const write = (state: WorldFile) => writeFileSync(file, JSON.stringify(state))
  write({ items: { ...items }, log: [], floor: 0, page: 2 })

  const session = await asOwner(people, (client) => client.auth.session())
  await world.server.restart({
    env: {
      NESSA_ISSUE_PROVIDER_PROGRAM: program,
      NESSA_ISSUE_PROVIDER_PROTOCOL: "mcp",
      NESSA_ISSUE_PROVIDER_SCOPE: scopes.join(" "),
      NESSA_ISSUE_PROVIDER_ORGANIZATION: session.organizationId,
      NESSA_ISSUE_PROVIDER_PRINCIPAL: session.principalId,
      NESSA_ISSUE_PROVIDER_ID: PROVIDER_ID,
      NESSA_ISSUE_PROVIDER_PROJECT: "default",
      NESSA_ISSUE_PROVIDER_INSTANCE: randomUUID(),
    },
  })
  const version = async (client: PersonClient) =>
    (await client.issues.readSource("default")).sync.sourceVersion
  await asOwner(people, async (client) =>
    client.issues.setSource({
      projectId: "default",
      source: { kind: "provider", providerId: PROVIDER_ID },
      sourceVersion: await version(client),
    }),
  )

  return use({
    put(handle, item) {
      const state = read()
      state.items[handle] = item
      state.log.push({ ...item, kind: "put", handle })
      write(state)
    },
    remove(handle) {
      const state = read()
      const item = state.items[handle]
      if (item === undefined) throw new Error(`the provider has no ${handle}`)
      state.items[handle] = { ...item, gone: true }
      state.log.push({ kind: "remove", handle, scope: item.scope })
      write(state)
    },
    vanishAndExpire(handle) {
      const state = read()
      const item = state.items[handle]
      if (item === undefined) throw new Error(`the provider has no ${handle}`)
      state.items[handle] = { ...item, gone: true }
      state.floor = state.log.length + 1
      write(state)
    },
    async sync(client) {
      await client.issues.sync("default", await version(client))
    },
    async board(client) {
      const providerSourceVersion = await version(client)
      const { providerBoard } = await client.issues.list({
        projectId: "default",
        providerSourceVersion,
      })
      if (providerBoard === undefined) throw new Error("no provider board was answered")
      return providerBoard.issues.map((card) => ({
        title: card.title,
        status: card.status,
        issueId: card.issueId,
      }))
    },
  })
}
