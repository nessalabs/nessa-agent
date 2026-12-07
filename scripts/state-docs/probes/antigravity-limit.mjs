const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (claim) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

const scope = (claim) => (spec) =>
  replaceOnce(spec, "\nControlScope == TRUE", `\nControlScope == ${claim}`)
const both =
  (...changes) =>
  (spec) =>
    changes.reduce((changed, change) => change(changed), spec)

const document = "sdk-runtime-antigravity-usage-limits"

export const probes = [
  {
    document,
    name: "A limit that continues at the earlier of two resets",
    expectedRules: ["NoContinueIntoExhaustion"],
    mutate: off("LatestResetWins"),
  },
  {
    document,
    name: "A 1970 reset read as an instant",
    expectedRules: ["UnknownStaysUnknownRule", "NoContinueIntoExhaustion"],
    mutate: both(off("UnknownStaysUnknown"), scope("failures <= 1")),
  },
  {
    document,
    name: "A reader that counts the other group's windows",
    expectedRules: ["KnownIsTimed"],
    mutate: off("GeminiGroupOnly"),
  },
  {
    document,
    name: "A usage read on a timer",
    expectedRules: ["ReadsBounded"],
    mutate: both(off("ReadOnlyAfterFailure"), scope("now = 0 /\\ failures = 0")),
  },
  {
    document,
    name: "A continuation is delivered",
    expectedRules: ["Witness"],
    mutate: witness('\\A t \\in Turns : turn[t] # "due"'),
  },
]
