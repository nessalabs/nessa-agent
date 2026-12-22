const people = "gateway-account-key-people"

function replaceOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error(`The expected unique account key text was not found: ${before}`)
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const without = (rule, name, expectedRules) => ({
  document: people,
  name,
  expectedRules,
  mutate: (spec) => replaceOnce(spec, `${rule} == TRUE`, `${rule} == FALSE`),
})

const reaches = (witness, name) => ({
  document: people,
  name,
  expectedRules: ["NothingInvented"],
  mutate: (spec) =>
    replaceOnce(spec, "NothingInvented ==", `NothingInvented == ${witness} /\\`),
})

export const probes = [
  without("TakeTheKeyFromTheList", "Ask the service whose key a shared entry had", [
    "NothingInvented",
  ]),
  without("CompareBeforeWriting", "Keep a late answer over a key compared meanwhile", [
    "ComparedStays",
  ]),
  without("WriteEveryShare", "Call a friend who is on the list shared with", [
    "SharedMeansLocked",
  ]),
  without("RefuseAnOlderList", "Work from any list the owner ever signed", [
    "TakenOffStaysOff",
  ]),
  reaches("NeverFooledAtFirst", "The first share has only the service's word"),
  reaches("NeverComparedLater", "A friend can be compared with, and taken off"),
]
