import { readFileSync } from "node:fs"
import { createInterface } from "node:readline"

const vectors = new URL("../../protocol/providers/vectors.json", import.meta.url)
const { frames } = JSON.parse(readFileSync(vectors, "utf8"))
const frame = (name) => frames.find((entry) => entry.name === name).frame
const next = frame("opaque-resume").body.cursor
const page = frame("issue-with-custom-workflow")
const initial = page.body.changes[0]
const moved = frame("renamed-address-same-lineage").body.changes[0]
const renamed = {
  ...initial,
  address: { ...initial.address, item: moved.address.item },
  version: "changed-after-rename",
}
const replacement = { ...initial, handle: "new-lineage", version: "initial-version" }
const mode = process.argv[2] ?? "normal"
let opened = false

function respond({ id, direction, v, op, body }) {
  const failure = (code) => ({ v: 1, direction: "failure", id, code })
  if (direction !== "request" || v !== 1) return failure("unsupported")
  if (!opened) {
    if (op !== "open" || body?.scope !== initial.address.scope) return failure("revoked")
    opened = true
    return { ...frame("read-only-poll"), id }
  }
  if (op !== "changed") return failure("unsupported")
  const changed = (cursor, more, changes) => ({
    ...page,
    id,
    body: { cursor, more, changes },
  })
  switch (body?.cursor) {
    case null:
      return changed(next, true, [initial])
    case next:
      if (mode === "rateLimited" || mode === "revoked") return failure(mode)
      return changed(page.body.cursor, false, [renamed, replacement])
    case page.body.cursor:
      return changed(page.body.cursor, false, [])
    default:
      return failure("cursorExpired")
  }
}

const input = createInterface({ input: process.stdin })
for await (const line of input) {
  const request = JSON.parse(line)
  const reply = respond(request)
  const encoded = JSON.stringify(reply)
  if (mode === "truncate" && reply.op === "changed" && request.body.cursor === next) {
    process.stdout.write(encoded.slice(0, -1))
    process.stdin.destroy()
    break
  }
  process.stdout.write(encoded + "\n")
  if (reply.code === "revoked") {
    process.stdin.destroy()
    break
  }
}
