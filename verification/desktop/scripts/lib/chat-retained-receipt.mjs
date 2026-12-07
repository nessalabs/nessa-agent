import { DatabaseSync } from "node:sqlite"
import { readdirSync } from "node:fs"
import { basename, join } from "node:path"

export function applyProbe(directory, peerKey, stream) {
  const name = Buffer.from(peerKey).toString("hex") + ".sqlite3"
  const path = readdirSync(directory, { recursive: true }).find(
    (path) => basename(path) === name,
  )
  if (!path) throw new Error("The enrolled peer has no retained database")
  const db = new DatabaseSync(join(directory, path), { readOnly: true })
  db.exec("PRAGMA busy_timeout = 50")
  const stmt = db.prepare(`SELECT hex(r.position) AS position, hex(p.applied) AS applied
    FROM transcript_records r JOIN transcript_progress p USING(receiver, origin, stream)
    WHERE r.stream = ? AND r.position > ? AND r.position <= p.applied AND instr(r.payload, ?) > 0
    ORDER BY r.position LIMIT 1`)
  const retained = db.prepare(
    "SELECT EXISTS(SELECT 1 FROM grant_rows WHERE conversation_id = ?) OR EXISTS(SELECT 1 FROM transcript_progress WHERE stream = ?) AS held",
  )
  let previous = Buffer.alloc(8)
  return {
    read(marker, lowerBound) {
      let hit
      try {
        hit = stmt.get(
          stream,
          lowerBound ? Buffer.from(lowerBound, "hex") : previous,
          Buffer.from(marker),
        )
      } catch (error) {
        if (error.errcode === 5 || error.errcode === 6) return null
        throw error
      }
      if (hit && !lowerBound) previous = Buffer.from(hit.position, "hex")
      return hit ?? null
    },
    held: () => Boolean(retained.get(stream, stream).held),
    close: () => db.close(),
  }
}
