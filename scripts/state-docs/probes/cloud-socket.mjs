const socket = "gateway-cloud-socket"

function replaceOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error(`The expected unique cloud socket text was not found: ${before}`)
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const without = (rule, name, expectedRules) => ({
  document: socket,
  name,
  expectedRules,
  mutate: (spec) => replaceOnce(spec, `${rule} == TRUE`, `${rule} == FALSE`),
})

const safetyOnly = (spec) =>
  replaceOnce(
    spec,
    '(socket = "open" /\\ line = "dead") ~> (socket = "closed")',
    "[]TRUE",
  )

const withoutEnding = (rule, name, expectedRules) => ({
  ...without(rule, name, expectedRules),
  mutate: (spec) => safetyOnly(replaceOnce(spec, `${rule} == TRUE`, `${rule} == FALSE`)),
})

const reaches = (witness, name) => ({
  document: socket,
  name,
  expectedRules: ["FewPings"],
  mutate: (spec) => replaceOnce(spec, "FewPings ==", `FewPings == ${witness} /\\`),
})

export const probes = [
  without("LookBeforeTelling", "Tell a message that came after the person signed out", [
    "OnlyForItsSignIn",
  ]),
  without("LookBeforeSending", "Send a message after the person signed out", [
    "OnlyForItsSignIn",
  ]),
  without("StayWithOneSignIn", "Keep the socket for whoever is signed in by then", [
    "OnlyForItsSignIn",
  ]),
  without(
    "DropWhatOpensLate",
    "Hand over a socket that opened after the person signed out",
    ["OnlyForItsSignIn"],
  ),
  withoutEnding("CloseForGood", "Go on with a socket whose end was told", [
    "ClosedForGood",
  ]),
  withoutEnding("SilenceCounts", "Wait forever for a service that doesn't answer", [
    "FewPings",
  ]),
  {
    document: socket,
    name: "Never give up on a line that died",
    expectedRules: ["NeverStuck"],
    mutate: (spec) =>
      safetyOnly(
        replaceOnce(spec, "/\\ unanswered = MostPings\n", "/\\ unanswered > MostPings\n"),
      ),
  },
  without("ReadBeforeEnding", "Tell the end before a message that had arrived", [
    "ArrivedIsTold",
  ]),
  reaches(
    "NeverToldAfterItsEnd",
    "A message can wait when the service closes the socket",
  ),
  reaches("NeverQuiet", "A socket can close because nothing answers"),
  reaches("NeverOpenedLate", "A socket can open while somebody else is signed in"),
]
