const choices = "gateway-account-key-choices"

function replaceOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error(`The expected unique account key text was not found: ${before}`)
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const without = (rule, name, expectedRules) => ({
  document: choices,
  name,
  expectedRules,
  mutate: (spec) => replaceOnce(spec, `${rule} == TRUE`, `${rule} == FALSE`),
})

const reaches = (witness, name) => ({
  document: choices,
  name,
  expectedRules: ["NothingSentAfterOff"],
  mutate: (spec) =>
    replaceOnce(spec, "NothingSentAfterOff ==", `NothingSentAfterOff == ${witness} /\\`),
})

export const probes = [
  without(
    "RefuseAnotherInItsPlace",
    "Take another record in the place of the accepted one",
    ["ChoiceStays"],
  ),
  without("AlwaysWrite", "Call a choice done because the record says it already", [
    "ChoiceStays",
  ]),
  without("WriteUntilStored", "Call a choice done because another change came first", [
    "ChoiceStays",
  ]),
  without(
    "AskWhenSending",
    "Give a key to the servers for the record the work started with",
    ["NothingSentAfterOff"],
  ),
  without("CountDoubts", "Let a finished run overwrite a doubt raised meanwhile", [
    "SettledMeansLocked",
  ]),
  without("NewKeyWhenOff", "Turn access off and keep the key the servers have", [
    "ServersCannotOpenNewThings",
  ]),
  without(
    "DoubtAfterAChange",
    "Call the keys locked because access is off again, as before",
    ["SettledMeansLocked"],
  ),
  without(
    "FinishOnlyWhatIsWanted",
    "Call the newest record finished instead of the one started for",
    ["SettledMeansLocked"],
  ),
  reaches("NeverOffAgain", "Access can go on, reach the keys, and go off again"),
  reaches("NeverLate", "A key can be made for a record that is no longer the newest"),
]
