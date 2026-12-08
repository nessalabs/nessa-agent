import { mkdirSync, rmSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { namespaceOf } from "./namespace.ts"

function writePrivate(directory: string, name: string, value: unknown) {
  mkdirSync(directory, { recursive: true, mode: 0o700 })
  writeFileSync(join(directory, name), `${JSON.stringify(value)}\n`, { mode: 0o600 })
}

export function conversationsOf(directory: string): string {
  return join(namespaceOf(directory), "conversations")
}

export function asOlderHere(directory: string, id: string) {
  writePrivate(join(conversationsOf(directory), "places"), `${id}.json`, {
    schemaVersion: 1,
    placed: "here",
  })
}

export function asPlacedOnWorker(directory: string, id: string) {
  const conversations = conversationsOf(directory)
  rmSync(join(conversations, "places", `${id}.json`), { force: true })
  writePrivate(join(conversations, "placements"), `${id}.json`, {
    schemaVersion: 1,
    host: `peer:${"ab".repeat(32)}`,
  })
}
