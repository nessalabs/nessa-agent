const takeover = "gateway-account-key-takeover"

function replaceOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error(`The expected unique takeover text was not found: ${before}`)
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const without = (rule, name, expectedRules) => ({
  document: takeover,
  name,
  expectedRules,
  mutate: (spec) => replaceOnce(spec, `${rule} == TRUE`, `${rule} == FALSE`),
})

export const probes = [
  without("NeedTheCode", "Follow a version the recovery code did not sign", [
    "ThiefIsNeverFollowed",
  ]),
  without("CheckEveryStep", "Look only at the last step to a new version", [
    "ThiefIsNeverFollowed",
  ]),
  without("KeepTheLastApproved", "Forget the last approved version after a yes", [
    "TheCodeCanTakeItBack",
  ]),
  without("KeepTheSecretWhenLeftOut", "Drop the secret when a stranger says so", [
    "TheCodeCanTakeItBack",
  ]),
  without("WalkByFollows", "Count every lower version as an earlier one", [
    "ThiefSignsNothing",
  ]),
  without("TakeOnlyAnApprovedCode", "Take the recovery code of any new version", [
    "VaultKeepsTheirCode",
  ]),
  without("GoOnOnlyFromAKnownOne", "Go on to a version that follows from nothing known", [
    "OneLine",
  ]),
  {
    document: takeover,
    name: "The key can be taken back, and every device follows",
    expectedRules: ["ThiefSignsNothing"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        'ThiefSignsNothing == \\A d \\in Devices: \\A v \\in Counts(d): Whose(v) = "thief" => yes[d]',
        "ThiefSignsNothing == NeverTakenBack",
      ),
  },
]
