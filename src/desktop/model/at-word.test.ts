import { describe, expect, it } from "vitest"
import { atWordTyped, choicesFor, withAtWordAs } from "./at-word"

describe("the @ word being written", () => {
  it("[NAMEDSECRET-015|test|opens-on-the-sign] starts at a lone @, anywhere in the text", () => {
    expect(atWordTyped("", "@")).toEqual({ from: 0, to: 1, query: "" })
    expect(atWordTyped("use ", "use @")).toEqual({ from: 4, to: 5, query: "" })
    expect(atWordTyped("a b", "a @b")).toEqual({ from: 2, to: 4, query: "b" })
    expect(atWordTyped("a\n", "a\n@")).toEqual({ from: 2, to: 3, query: "" })
  })

  it("[NAMEDSECRET-015|test|stays-with-its-word] is the one that was changed", () => {
    expect(atWordTyped("@a @b", "@ac @b")?.query).toBe("ac")
    expect(atWordTyped("@a @b", "@a @bc")?.query).toBe("bc")
    expect(atWordTyped("@aa", "@aaa")?.query).toBe("aaa")
    expect(atWordTyped("@va", "@v")?.query).toBe("v")
    expect(atWordTyped("@v", "@v ")).toBeUndefined()
    expect(atWordTyped("@v", "@v\n")).toBeUndefined()
    expect(atWordTyped("@v too", "@v tool")).toBeUndefined()
  })

  it("[NAMEDSECRET-015|test|only-when-written] is not one that came with other text", () => {
    expect(atWordTyped("", "ask @openai")).toBeUndefined()
    expect(atWordTyped("", "@openai")).toBeUndefined()
    expect(atWordTyped("ask @openai", "ask @openaik")?.query).toBe("openaik")
  })

  it("[NAMEDSECRET-015|test|only-when-written] is not one that only moved", () => {
    expect(atWordTyped("fix @openai", "@openai")).toBeUndefined()
    expect(atWordTyped("a @openai", "a  @openai")).toBeUndefined()
  })

  it("[NAMEDSECRET-015|test|opens-on-the-sign] is not an address", () => {
    expect(atWordTyped("me", "me@")).toBeUndefined()
    expect(atWordTyped("me@vault.co", "me@vault.com")).toBeUndefined()
  })
})

it("[NAMEDSECRET-013|test|picked] gives way to what was picked", () => {
  const word = { from: 4, to: 6, query: "v" }
  expect(withAtWordAs("use @v here", word, "$ONE")).toBe("use $ONE here")
  expect(withAtWordAs("use @v", word, "$ONE")).toBe("use $ONE ")
})

describe("what fits", () => {
  const choices = [
    { label: "OPENAI_API_KEY", kind: "Vault" },
    { label: "VERCEL_TOKEN", kind: "Vault" },
    { label: "GROK_KEY", kind: "Vault" },
    { label: "Save a new key…", kind: "Vault" },
  ]
  const fits = (query: string) => choicesFor(query, choices).map(({ label }) => label)

  it("[NAMEDSECRET-015|test|narrows-as-typed] is everything for a lone @", () => {
    expect(fits("")).toEqual(choices.map(({ label }) => label))
    expect(fits("vault")).toEqual(choices.map(({ label }) => label))
  })

  it("[NAMEDSECRET-015|test|narrows-as-typed] is found by letters in order from the start of a word", () => {
    expect(fits("oak")).toEqual(["OPENAI_API_KEY"])
    expect(fits("token")).toEqual(["VERCEL_TOKEN"])
    expect(fits("KEY")).toEqual(["OPENAI_API_KEY", "GROK_KEY", "Save a new key…"])
    expect(fits("penai")).toEqual([])
    expect(fits("john")).toEqual([])
  })

  it("[NAMEDSECRET-015|test|narrows-as-typed] puts a name that fits before its kind", () => {
    expect(fits("v")[0]).toBe("VERCEL_TOKEN")
    expect(fits("v")).toHaveLength(4)
  })

  it("[NAMEDSECRET-015|test|narrows-as-typed] tells which letters fit", () => {
    expect(choicesFor("key", choices).map(({ hits }) => hits)).toEqual([
      [11, 12, 13],
      [5, 6, 7],
      [11, 12, 13],
    ])
    expect(choicesFor("vault", choices)[0].hits).toEqual([])
  })
})
