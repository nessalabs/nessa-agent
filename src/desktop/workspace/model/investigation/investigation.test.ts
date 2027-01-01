import { describe, expect, it } from "vitest"
import whole from "../../../../../crates/nessa-chat-artifacts/tests/fixtures/investigation.json"
import { investigationLimits, readInvestigation, type Claim } from "./investigation"
import {
  chainOf,
  evidenceWords,
  headline,
  secondLookWords,
  stateWords,
  withAsked,
} from "./wording"

const read = (value: unknown) => readInvestigation(JSON.stringify(value))

describe("reading an investigation", () => {
  it("[INVESTIGATE-005|test|what-the-gateway-writes-is-read] reads every field", () => {
    const { format, ...fields } = whole
    expect(format).toBe("nessa.investigation/1")
    const shown = read(whole)
    expect(shown).toMatchObject(fields)
    expect(shown?.claims[1]?.becauseOf).toEqual([])
  })

  it("[INVESTIGATE-005|test|broken-files-are-refused] refuses what is not the format", () => {
    const [claim] = whole.claims
    const evidence = (one: unknown) => ({
      ...whole,
      claims: [{ id: "a", say: "b", evidence: [one] }],
    })
    const broken: readonly unknown[] = [
      null,
      [],
      {},
      { ...whole, format: "nessa.investigation/2" },
      { ...whole, question: " " },
      { ...whole, state: "toString" },
      { ...whole, claims: "none" },
      { ...whole, claims: [claim, claim] },
      {
        ...whole,
        claims: Array.from({ length: investigationLimits.claims + 1 }, (_, at) => ({
          ...claim,
          id: `c${at}`,
        })),
      },
      evidence({ kind: "quote", text: "a", url: "javascript:alert(1)" }),
      evidence({ kind: "quote", text: "a", url: "https://a b" }),
      evidence({ kind: "other", text: "a" }),
      evidence({ kind: "quote", text: "a", lookedUp: { lines: -1 } }),
      { ...whole, tried: { say: "a", held: "yes" } },
    ]
    expect(broken.filter((each) => read(each) !== undefined)).toEqual([])
    expect(readInvestigation("{")).toBeUndefined()
    const padded = JSON.stringify(whole) + " ".repeat(investigationLimits.bytes)
    expect(readInvestigation(padded)).toBeUndefined()
  })
})

const claim = (
  id: string,
  becauseOf: string[] = [],
  more: Partial<Claim> = {},
): Claim => ({
  id,
  say: id,
  becauseOf,
  evidence: [],
  ...more,
})

describe("saying what it holds", () => {
  it("[INVESTIGATE-006|test|words-for-every-state] never says more than was done", () => {
    const base = read({ ...whole, since: undefined })
    if (!base) throw new Error("unreadable")
    const rest = { ...base, answer: undefined, tried: undefined, secondLook: undefined }
    const held = { say: "a", held: true }
    const failed = { say: "a", held: false }
    const said = (
      [
        ["looking", undefined],
        ["found", undefined],
        ["found", held],
        ["likely", undefined],
        ["likely", failed],
        ["several", undefined],
        ["several", held],
        ["not_found", undefined],
      ] as const
    ).map(([state, tried]) => stateWords({ ...rest, state, ...(tried ? { tried } : {}) }))
    expect(said).toEqual([
      "Looking",
      "Found",
      "Found, and tested",
      "Likely, but not tested",
      "Likely, but the test did not hold",
      "More than one cause",
      "More than one cause, and tested",
      "No cause found yet",
    ])
    expect(headline({ ...rest, state: "looking" })).toBe(rest.question)
    expect(headline({ ...rest, state: "not_found" })).toBe("Nobody knows why yet")
    expect(headline({ ...rest, state: "found", answer: "It." })).toBe("It.")
    expect(secondLookWords(rest)).toBe("No second agent has tried to prove this wrong.")
    expect(secondLookWords({ ...rest, secondLook: { corrections: [] } })).toMatch(
      /could not$/,
    )
    expect(secondLookWords(base)).toMatch(/corrected 1 thing$/)
    expect(evidenceWords({ kind: "quote", text: "a" })).toBe(
      "Copied by the agent, not looked up",
    )
    expect(evidenceWords({ kind: "said", text: "a" })).toBe(
      "The agent’s own count or working",
    )
    expect(
      evidenceWords({ kind: "absent", text: "a", path: "b", lookedUp: { lines: 1200 } }),
    ).toBe("Nessa searched all 1,200 lines and did not find it")
  })

  it("[INVESTIGATE-006|test|chain-from-what-was-seen-to-its-causes] orders the claims", () => {
    const chain = chainOf([
      claim("cause", []),
      claim("seen", ["middle", "other"], { tie: "guess", tieNote: "same minute" }),
      claim("middle", ["cause"], { tie: "tested" }),
      claim("other", []),
      claim("aside", []),
    ])
    expect(
      chain.lines.map(({ claim, link, isGuess }) => [claim.id, link, isGuess]),
    ).toEqual([
      ["seen", "A guess: same minute", true],
      ["middle", "Tested", false],
      ["cause", "Another reason for “seen”:", true],
      ["other", undefined, false],
    ])
    expect(chain.apart.map((each) => each.id)).toEqual(["aside"])
    expect(chainOf([claim("a"), claim("b")])).toMatchObject({
      lines: [],
      apart: [{ id: "a" }, { id: "b" }],
    })
    const loop = chainOf([
      claim("top", ["a"]),
      claim("a", ["b"]),
      claim("b", ["a", "gone"]),
    ])
    expect(loop.lines.map((each) => each.claim.id)).toEqual(["top", "a", "b"])
  })

  it("keeps what was already written when a step is asked for", () => {
    expect(withAsked("", "Do it")).toBe("Do it")
    expect(withAsked("First this \n", "Do it")).toBe("First this\n\nDo it")
    expect(withAsked("First this\n\nDo it", "Do it")).toBe("First this\n\nDo it")
  })
})
