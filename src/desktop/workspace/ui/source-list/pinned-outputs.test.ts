import { describe, expect, it } from "vitest"
import { publishedKeys } from "../chrome/chat-context"
import { pinOutput } from "../../model/output-pins"
import { pinKey } from "./pinned-outputs"

const file = (name: string, digest: string) => ({
  name,
  digest,
  mimeType: "text/html",
  size: 1,
})

describe("a pinned output", () => {
  it("opens the key the Outputs view lists its file under", () => {
    const listings = [
      [file("a.html", "1")],
      [file("a.html", "1"), file("b.html", "2")],
      [file("a.html", "1"), file("a.html", "3"), file("b.html", "2")],
      [file("a.html", "3"), file("b.html", "2"), file("a.html", "1")],
    ]
    for (const published of listings)
      for (const { file: listed, key } of publishedKeys(published)) {
        const [pin] = pinOutput([], "s", listed)
        expect(pinKey(pin, published)).toBe(key)
      }
  })

  it("opens nothing when a newer version of its name is what the view shows", () => {
    const [pin] = pinOutput([], "s", file("a.html", "1"))
    expect(pinKey(pin, [file("a.html", "3"), file("a.html", "1")])).toBeNull()
    expect(pinKey(pin, [file("a.html", "3")])).toBeNull()
    expect(pinKey(pin, [file("b.html", "2")])).toBe(publishedKeys([pin])[0].key)
  })

  it("falls back to the newest file of its name before the listing is read", () => {
    const [pin] = pinOutput([], "s", file("a.html", "1"))
    expect(pinKey(pin, undefined)).toBe(publishedKeys([pin])[0].key)
  })
})
