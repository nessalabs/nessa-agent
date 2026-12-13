import { describe, expect, it } from "vitest"
import { browserAddress, parseBrowserInput, searchUrl, siteOf } from "./browser-address"

describe("browser address and search resolution", () => {
  it.each([
    ["example.com", "https://example.com/"],
    ["docs.rs/serde?x=1", "https://docs.rs/serde?x=1"],
    ["app.local:3000", "https://app.local:3000/"],
    ["example.com:8080/a?q=1#b", "https://example.com:8080/a?q=1#b"],
    ["localhost", "http://localhost/"],
    ["localhost:3000", "http://localhost:3000/"],
    ["localhost:1438/app", "http://localhost:1438/app"],
    ["127.0.0.1:3000", "http://127.0.0.1:3000/"],
    ["[::1]:3000/test", "http://[::1]:3000/test"],
    ["http://app.local:3000", "http://app.local:3000/"],
    ["https://gii/", "https://gii/"],
    ["10.0.0.2:8080", "https://10.0.0.2:8080/"],
    ["10.0.0.2", "https://10.0.0.2/"],
  ])("opens %s as site %s", (input, expected) => {
    expect(parseBrowserInput(input)).toEqual({ kind: "site", url: expected })
    expect(siteOf(input)).toBe(expected)
    expect(browserAddress(input)).toBe(expected)
  })

  it.each([
    ["browser tests", "https://www.google.com/search?q=browser%20tests"],
    ["  hello india  ", "https://www.google.com/search?q=hello%20india"],
    ["nessa", "https://www.google.com/search?q=nessa"],
    ["a.b c", "https://www.google.com/search?q=a.b%20c"],
    [
      "rust: error handling",
      "https://www.google.com/search?q=rust%3A%20error%20handling",
    ],
    [
      "site:github.com nessa",
      "https://www.google.com/search?q=site%3Agithub.com%20nessa",
    ],
    ["v1.2", "https://www.google.com/search?q=v1.2"],
    ["2+2", "https://www.google.com/search?q=2%2B2"],
  ])("searches Google for %s", (input, expected) => {
    expect(parseBrowserInput(input)).toEqual({
      kind: "search",
      query: input.trim(),
      url: expected,
    })
    expect(siteOf(input)).toBeNull()
    expect(browserAddress(input)).toBe(expected)
  })

  it("refuses empty input", () => {
    for (const empty of ["", "   "]) {
      expect(parseBrowserInput(empty)).toEqual({ kind: "empty" })
      expect(siteOf(empty)).toBeNull()
      expect(() => browserAddress(empty)).toThrow("Enter a web address or search")
    }
  })

  it.each([
    "file:///etc/hosts",
    "javascript:123",
    "example.com:65536",
    "localhost:65536",
    "https://user:pass@example.com",
    "https://",
  ])("refuses invalid web address %s", (input) => {
    expect(parseBrowserInput(input)).toEqual({ kind: "invalid" })
    expect(siteOf(input)).toBeNull()
    expect(() => browserAddress(input)).toThrow("Enter an HTTP or HTTPS address")
  })

  it("builds a Google search URL from trimmed text", () => {
    expect(searchUrl(" hello india ")).toBe(
      "https://www.google.com/search?q=hello%20india",
    )
  })

  it("encodes a search the way the engine contract does", () => {
    expect(searchUrl("it's")).toBe("https://www.google.com/search?q=it%27s")
    expect(searchUrl("a&b=c d")).toBe("https://www.google.com/search?q=a%26b%3Dc%20d")
  })

  it("refuses a search past the byte cap without extra fields", () => {
    const long = "a".repeat(2001)
    expect(parseBrowserInput(long)).toEqual({ kind: "invalid" })
    expect(() => browserAddress(long)).toThrow("That search is too long")
  })

  it("searches with the template Settings chose", () => {
    const duck = "https://duckduckgo.com/?q=%s"
    expect(searchUrl("nessa", duck)).toBe("https://duckduckgo.com/?q=nessa")
    expect(browserAddress("nessa", duck)).toBe("https://duckduckgo.com/?q=nessa")
  })
})
