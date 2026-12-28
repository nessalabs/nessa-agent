const area = "gateway-cloud-area"

function replaceOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error(`The expected unique cloud area text was not found: ${before}`)
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const without = (rule, name, expectedRules) => ({
  document: area,
  name,
  expectedRules,
  mutate: (spec) => replaceOnce(spec, `${rule} == TRUE`, `${rule} == FALSE`),
})

const reaches = (witness, name) => ({
  document: area,
  name,
  expectedRules: ["NothingAfterItsEnd"],
  mutate: (spec) =>
    replaceOnce(spec, "NothingAfterItsEnd ==", `NothingAfterItsEnd == ${witness} /\\`),
})

export const probes = [
  without("AskWhoseAccount", "Let anybody use the account that is signed in", [
    "OnlyTheirOwn",
  ]),
  without("LookBeforeAsking", "Ask for a change after the sign-in ended", [
    "NothingAfterItsEnd",
  ]),
  without("LookBeforeShowing", "Show what was read after somebody else signed in", [
    "NothingAfterItsEnd",
  ]),
  without("SayUnknownWhenUnsure", "Call a change undone when no answer came", [
    "NoIsTrue",
  ]),
  without("HearOfEachOpening", "Hear only of the vault's first opening", [
    "ReadyOnceOpen",
  ]),
  without("LookBeforeUsingCodes", "Use codes that an ended opening lent", [
    "NothingAfterItsEnd",
  ]),
  reaches("NeverMadeUnheard", "A change that was made can end as unknown"),
  reaches("NeverLentAgain", "The area is lent the codes again after a lock"),
]
