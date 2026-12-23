import * as Y from "yjs"

export function typedWords(updates: Uint8Array[]): string {
  const readable = updates.filter(isReadable)
  const { ds } = Y.decodeUpdate(Y.mergeUpdates(readable))
  const structs = readable.flatMap((update) => Y.decodeUpdate(update).structs)
  let words = ""
  let before: { client: number; clock: number } | undefined
  for (const struct of structs) {
    if (!(struct instanceof Y.Item)) continue
    const { client, clock } = struct.id
    if (!(struct.content instanceof Y.ContentString)) continue
    const goesOn =
      before?.client === client &&
      before.clock === clock &&
      struct.origin?.client === client &&
      struct.origin.clock === clock - 1
    const kept = struct.content.str
      .split("")
      .filter((_, at) => !isDeleted(ds, client, clock + at))
      .join("")
    if (kept !== "") words += words === "" || goesOn ? kept : `\n${kept}`
    before = { client, clock: clock + struct.length }
  }
  return words
}

function isReadable(update: Uint8Array): boolean {
  try {
    Y.decodeUpdate(update)
    return true
  } catch {
    return false
  }
}

function isDeleted(ds: DeleteSet, client: number, clock: number): boolean {
  return (ds.clients.get(client) ?? []).some(
    ({ clock: from, len }) => clock >= from && clock < from + len,
  )
}

type DeleteSet = ReturnType<typeof Y.decodeUpdate>["ds"]
