import { describe, expect, it } from "vitest"
import whole from "../../../../../crates/nessa-chat-artifacts/tests/fixtures/investigation.json"
import published from "./generated/contract?raw"
import { investigationLimits } from "./generated/contract"
import { readInvestigation, type Claim } from "./investigation"
import {
  chainsOf,
  evidenceWords,
  headline,
  isLookedUp,
  isStillLooking,
  notRightWords,
  nowWords,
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
      { ...whole, answer: "é".repeat(investigationLimits.line + 1) },
      { ...whole, summary: "a".repeat(investigationLimits.text + 1) },
    ]
    expect(broken.filter((each) => read(each) !== undefined)).toEqual([])
    expect(readInvestigation("{")).toBeUndefined()
    const padded = JSON.stringify(whole) + " ".repeat(investigationLimits.bytes)
    expect(readInvestigation(padded)).toBeUndefined()
  })
})

it("[INVESTIGATE-005|test|the-window-keeps-the-same-limits] takes them from the gateway", async () => {
  const { renderInvestigationContract } =
    await import("../../../../../scripts/generate-investigation-contract.mjs")
  expect(published).toBe(renderInvestigationContract())
  const longest = "🐈".repeat(investigationLimits.line)
  expect(read({ ...whole, answer: longest })?.answer).toBe(longest)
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
        ["several", failed],
        ["several", held],
        ["not_found", undefined],
      ] as const
    ).map(([state, tried]) =>
      stateWords({ ...rest, state, ...(tried ? { tried } : {}) }, true),
    )
    expect(said).toEqual([
      "Looking",
      "Found, not tested",
      "Found, and tested",
      "Likely, not tested",
      "Likely, but the test did not hold",
      "More than one cause, not tested",
      "More than one cause, but the test did not hold",
      "More than one cause, and the test held",
      "No cause found yet",
    ])
    const looking = { ...rest, state: "looking", now: "the logs" } as const
    expect(stateWords(looking, false)).toBe("Not finished")
    expect(nowWords(looking, true)).toBe("Now: the logs")
    expect(nowWords(looking, false)).toBe("Last looked at: the logs")
    expect(stateWords({ ...rest, state: "not_found", since: "06:36" }, true)).toBe(
      "No cause found yet. Happening since 06:36",
    )
    expect(base.claims.map(isLookedUp)).toEqual(
      whole.claims.map(({ evidence }) => evidence.some((one) => "lookedUp" in one)),
    )
    expect(headline({ ...rest, state: "looking" })).toBe(rest.question)
    expect(headline({ ...rest, state: "not_found" })).toBe("Nobody knows why yet")
    expect(headline({ ...rest, state: "found", answer: "It." })).toBe("It.")
    expect(secondLookWords(rest)).toBe("No second agent has checked what it says now.")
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
    const { chains, apart } = chainsOf([
      claim("cause", []),
      claim("seen", ["middle", "other"], { tie: "guess", tieNote: "same minute" }),
      claim("middle", ["cause"], { tie: "tested" }),
      claim("other", ["cause"], { tie: "guess" }),
      claim("aside", []),
      claim("second", ["third"], { tie: "guess" }),
      claim("third", []),
    ])
    expect(
      chains.map((lines) =>
        lines.map(({ claim, links, isGuess, leads }) => [
          claim.id,
          links,
          isGuess,
          ...(leads ? [leads] : []),
        ]),
      ),
    ).toEqual([
      [
        ["seen", ["A guess: same minute"], true],
        ["middle", ["Tested"], false],
        ["cause", [], true, "Another reason for “seen”:"],
        ["other", ["A guess", "It comes from “cause”"], false],
      ],
      [
        ["second", ["A guess"], true],
        ["third", [], false],
      ],
    ])
    expect(apart.map((each) => each.id)).toEqual(["aside"])
    expect(chainsOf([claim("a"), claim("b")])).toMatchObject({
      chains: [],
      apart: [{ id: "a" }, { id: "b" }],
    })
  })

  it("[INVESTIGATE-006|test|every-link-of-every-graph-is-drawn] draws each claim once and each cause", () => {
    const names = ["a", "b", "c", "d"]
    const pairs = names.flatMap((of, at) => names.slice(at + 1).map((to) => [of, to]))
    for (let bits = 0; bits < 2 ** pairs.length; bits += 1) {
      const linked = pairs.filter((_, at) => bits & (1 << at))
      const claims = names.map((name) =>
        claim(
          name,
          linked.filter(([of]) => of === name).map(([, to]) => to ?? ""),
          { tie: "guess" },
        ),
      )
      const { chains, apart } = chainsOf(claims)
      const drawn = [...chains.flat().map((each) => each.claim), ...apart]
      expect(drawn.map(({ id }) => id).sort()).toEqual(names)
      for (const lines of chains)
        for (const [index, { claim: each, links }] of lines.entries()) {
          if (each.becauseOf.length === 0) continue
          expect(links[0]).toBe("A guess")
          const words = links.join(" ")
          const below = lines
            .slice(index + 1)
            .filter(
              (_, at) =>
                at === 0 ||
                ["Together with:", `Another reason for “${each.id}”:`].includes(
                  lines[index + at]?.leads ?? "",
                ),
            )
            .map(({ claim }) => claim.id)
          for (const cause of each.becauseOf)
            expect(words.includes(`“${cause}”`) || below.includes(cause)).toBe(true)
        }
    }
  })

  it("[INVESTIGATE-006|test|only-the-turn-that-wrote-it-is-looking] tells an old turn from this one", () => {
    const running = {
      running: true,
      runningSince: 90_000,
      runningSinceOnGateway: 50_000,
    } as const
    expect(isStillLooking(running, 51_000)).toBe(true)
    expect(isStillLooking(running, 40_000)).toBe(false)
    expect(isStillLooking({}, 51_000)).toBe(false)
    expect(isStillLooking(undefined, 51_000)).toBe(false)
  })

  it("keeps what was already written when a step is asked for", () => {
    expect(withAsked("", "Do it")).toBe("Do it")
    expect(withAsked("First this \n", "Do it")).toBe("First this\n\nDo it")
    expect(withAsked("First this\n\nDo it", "Do it")).toBe("First this\n\nDo it")
    expect(withAsked("Do it twice", "Do it")).toBe("Do it twice\n\nDo it")
  })

  it("[INVESTIGATE-011|test|a-step-is-quoted-for-the-person-to-finish] leaves room for what is wrong", () => {
    const quoted = notRightWords(claim("It fails."))
    expect(quoted).toBe("“It fails.” is not right: ")
    expect(withAsked("Hello", quoted)).toBe(`Hello\n\n${quoted}`)
    expect(withAsked(quoted, quoted)).toBe(quoted)
  })
})
