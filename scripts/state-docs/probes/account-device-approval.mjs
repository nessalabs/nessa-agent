const approval = "gateway-account-device-approval"

function replaceOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error(`The expected unique device approval text was not found: ${before}`)
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const without = (rule, name, expectedRules) => ({
  document: approval,
  name,
  expectedRules,
  mutate: (spec) => replaceOnce(spec, `${rule} == TRUE`, `${rule} == FALSE`),
})

export const probes = [
  without(
    "SaveBeforeSpeaking",
    "Speak before saving what was read, and read again after a restart",
    ["OnlyTheNewDeviceIsLetIn", "NeverInAStrangersAccount"],
  ),
  without("KeepFirst", "Take a second value from the service", [
    "OnlyTheNewDeviceIsLetIn",
    "NeverInAStrangersAccount",
  ]),
  without("CheckPromise", "Skip the check against the promise", [
    "OnlyTheNewDeviceIsLetIn",
  ]),
  without("ShowAfterAnswer", "Show the new device's nonce before reading the answer", [
    "OnlyTheNewDeviceIsLetIn",
    "NeverInAStrangersAccount",
  ]),
  without("NewDeviceConfirms", "Ask the person only on the approving device", [
    "InMeansLetIn",
    "NeverInAStrangersAccount",
  ]),
  without("CheckOpened", "Trust whatever secret the lock holds", [
    "NeverInAStrangersAccount",
  ]),
  without("CountEveryAnswer", "Forget an answer when the service ends the approval", [
    "FewGuesses",
  ]),
  {
    document: approval,
    name: "An honest approval lets the new device in",
    expectedRules: ["OnlyTheNewDeviceIsLetIn"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "OnlyTheNewDeviceIsLetIn ==",
        "OnlyTheNewDeviceIsLetIn == NobodyEverJoins /\\",
      ),
  },
]
