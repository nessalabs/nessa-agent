const trust = "gateway-account-device-trust"

function replaceOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error(`The expected unique device trust text was not found: ${before}`)
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const without = (rule, name, expectedRules) => ({
  document: trust,
  name,
  expectedRules,
  mutate: (spec) => replaceOnce(spec, `${rule} == TRUE`, `${rule} == FALSE`),
})

export const probes = [
  without("CheckSignatures", "Take an introduction nobody signed", ["ThiefIsOut"]),
  without(
    "LeaveOutWhatOnlyTheLostOneKnew",
    "Keep what only the removed device introduced",
    ["ThiefIsOut"],
  ),
  without(
    "IntroduceOnlyCompared",
    "Introduce devices that were only heard of from another one",
    ["ThiefIsOut"],
  ),
  without("CheckTheWholeCard", "Trust a device by its name alone", ["ThiefIsOut"]),
  without("IntroduceItself", "Let nobody stand for the first device's lock", [
    "TheirOwnStay",
  ]),
  without("RememberWhoWasIn", "Believe that a device that left the list is out", [
    "NobodyHides",
  ]),
  {
    document: trust,
    name: "A device can be removed after the thief changed the record",
    expectedRules: ["TheirOwnStay"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "TheirOwnStay == ~strayed",
        "TheirOwnStay == NeverRemovedAfterTampering",
      ),
  },
]
