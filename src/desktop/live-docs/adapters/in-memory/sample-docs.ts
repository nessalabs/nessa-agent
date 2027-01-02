import {
  MemoryRoom,
  MemoryWriter,
  type MemorySession,
} from "@nessa-ui/react/document-editor/live/memory-session"
import type { LiveDocKey, LiveDocs } from "../../application/ports"
import type { DocPerson } from "../../model/doc"

interface Scene {
  readonly people: number
  readonly canWrite?: boolean
  readonly then?: (session: MemorySession) => void
  readonly outline?: string
}

const outline = `# Lisbon notes

Three days in June, four people.

## Where we stay

A two-bedroom flat in Alfama, a short walk from the cathedral.

## Getting around

## What it costs

## Still to decide
`

const scenes: Readonly<Record<string, Scene>> = {
  alone: { people: 0 },
  together: { people: 5 },
  reading: { people: 2, canWrite: false },
  away: { people: 2, then: (session) => session.drop() },
  outline: { people: 0, outline },
  closed: { people: 2, then: (session) => session.end("no_access") },
}

export const sampleDocScenes: readonly string[] = Object.keys(scenes)

const someone = (name: string, kind: DocPerson["kind"] = "person"): DocPerson => ({
  key: name,
  id: `${kind}:${name}`,
  name,
  kind,
})
const everyone = [
  someone("Maya"),
  someone("Rita"),
  someone("Tom"),
  someone("Claude", "agent"),
  someone("Jonas"),
]

export function sampleDocScene(search: string): Scene | undefined {
  const name = new URLSearchParams(search).get("liveDoc")
  if (name === null) return undefined
  const scene = Object.hasOwn(scenes, name) ? scenes[name] : undefined
  if (scene === undefined)
    throw new Error(
      `No sample is named liveDoc=${name}. Pick one of: ${sampleDocScenes.join(", ")}`,
    )
  return scene
}

export function sampleDocs(
  { people, canWrite, then, outline }: Scene,
  {
    textOf,
    saveVersion,
    after,
  }: {
    textOf: (key: LiveDocKey) => string | undefined
    saveVersion: (key: LiveDocKey, text: string) => number
    after: (ms: number, run: () => void) => () => void
  },
): LiveDocs {
  const rooms = new Map<string, MemoryRoom>()
  const roomOf = (key: LiveDocKey) => {
    const held = rooms.get(key.artifactId)
    if (held) return held
    const text = outline ?? textOf(key)
    if (text === undefined) return undefined
    const made = new MemoryRoom(text, (run) => queueMicrotask(run))
    rooms.set(key.artifactId, made)
    const lines = text.split("\n").filter((line) => /\w$/.test(line))
    everyone.slice(0, people).forEach((person, index) => {
      const writer = new MemoryWriter(made.session(person))
      const line = lines[(index * 2 + 1) % Math.max(1, lines.length)]
      if (line !== undefined) writer.type(line, "")
    })
    return made
  }
  return {
    keepName: async () => {},
    kept: async () => [],
    session: (key, { notLive }) => ({
      open(listener) {
        const room = roomOf(key)
        const session = room?.session(someone("Me"), canWrite)
        if (room === undefined || session === undefined) {
          const cancel = after(0, notLive)
          return {
            change: () => {},
            presence: () => {},
            saveVersion: async () => ({ refused: "away" }),
            leave: cancel,
          }
        }
        const connection = session.open(listener)
        const cancel = then && after(0, () => then(session))
        return {
          ...connection,
          saveVersion: async () =>
            canWrite === false
              ? { refused: "read_only" }
              : { version: saveVersion(key, room.markdown) },
          leave: () => {
            cancel?.()
            connection.leave()
          },
        }
      },
    }),
  }
}
