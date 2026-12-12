import { readFileSync } from "node:fs"
import { dirname, join } from "node:path"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { profileAnswer } from "./window"

const answers = JSON.parse(
  readFileSync(
    join(dirname(fileURLToPath(import.meta.url)), "browser-profile-answers.json"),
    "utf8",
  ),
) as unknown[]

describe("browser profile answers", () => {
  it("reads the host contract and nothing else", () => {
    for (const answer of answers) expect(profileAnswer(answer)).toEqual(answer)
    expect(profileAnswer({ kind: "refused", code: "other", message: "no" })).toBeNull()
    expect(profileAnswer({ kind: "kept", extra: true })).toEqual({ kind: "kept" })
  })
})
