import { describe, expect, it } from "vitest"
import { publishedKeys } from "../chrome/chat-context"
import { pinOutput } from "../../model/output-pins"
import { pinKey } from "./pinned-outputs"

const file = (artifactId: string, name: string, digest: string) => ({
  artifactId,
  name,
  digest,
  mediaType: "text/html",
  size: 1,
})

describe("a pinned output", () => {
  it("opens the key the Outputs view lists its artifact under, whichever version is newest", () => {
    const listings = [
      [file("a1", "a.html", "1")],
      [file("a1", "a.html", "1"), file("a2", "b.html", "2")],
      [file("a1", "a.html", "3"), file("a1", "a.html", "1"), file("a2", "b.html", "2")],
      [file("a9", "a.html", "4"), file("a2", "b.html", "2")],
    ]
    for (const published of listings)
      for (const { file: listed, key } of publishedKeys(published)) {
        const [pin] = pinOutput([], "s", "local", listed)
        expect(pinKey(pin)).toBe(key)
      }
  })

  it("never opens another artifact published later under the same name", () => {
    const [pin] = pinOutput([], "s", "local", file("a1", "a.html", "1"))
    const keys = publishedKeys([file("a9", "a.html", "4")]).map(({ key }) => key)
    expect(keys).not.toContain(pinKey(pin))
  })
})
