const people = "gateway-account-key-people"

function replaceOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error(`The expected unique account key text was not found: ${before}`)
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const bothParts = 'Init ==\n  /\\ part \\in {"keys", "lists"}'

const anyDevice = "\\E d \\in Devices: WhoseKey(d)"

const without = (rule, name, expectedRules, part, device) => ({
  document: people,
  name,
  expectedRules,
  mutate: (spec) => {
    const broken = replaceOnce(
      replaceOnce(spec, `${rule} == TRUE`, `${rule} == FALSE`),
      bothParts,
      `Init ==\n  /\\ part = "${part}"`,
    )
    return device ? replaceOnce(broken, anyDevice, `WhoseKey("${device}")`) : broken
  },
})

const reaches = (witness, name) => ({
  document: people,
  name,
  expectedRules: ["NothingInvented"],
  mutate: (spec) =>
    replaceOnce(spec, "NothingInvented ==", `NothingInvented == ${witness} /\\`),
})

export const probes = [
  without(
    "TakeTheKeyFromTheList",
    "Ask the service whose key a shared entry had",
    ["NeverGoesBack", "NothingInvented"],
    "keys",
  ),
  without(
    "CompareBeforeWriting",
    "Keep a late answer over a key compared meanwhile",
    ["ComparedStays"],
    "keys",
    "laptop",
  ),
  without(
    "WriteEveryShare",
    "Call a friend who is on the list shared with",
    ["SharedMeansLocked"],
    "keys",
    "laptop",
  ),
  without(
    "RefuseAnOlderList",
    "Work from any list the owner ever signed",
    ["TakenOffStaysOff"],
    "lists",
  ),
  without(
    "RefuseAnotherInItsPlace",
    "Take a second list with a revision seen before",
    ["TakenOffStaysOff"],
    "lists",
  ),
  without(
    "AlwaysWriteTheStop",
    "Call a friend who is not on the list taken off",
    ["TakenOffStaysOff"],
    "lists",
  ),
  without(
    "StartFromTheNewerKey",
    "Go on from the older key this device kept",
    ["NeverGoesBack"],
    "keys",
  ),
  without(
    "NeverBackToTheOldSigner",
    "Take a removed computer's list after one signed with the new key",
    ["TakenOffStaysOff"],
    "lists",
  ),
  without(
    "OneChangeAtATime",
    "Change a list while the device is replacing it",
    ["TakenOffStaysOff"],
    "lists",
  ),
  reaches("NeverFooledAtFirst", "The first share has only the service's word"),
  reaches("NeverTakenOff", "A friend can be taken off"),
]
