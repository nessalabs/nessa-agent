const call = "gateway-cloud-call"

function replaceOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error(`The expected unique cloud call text was not found: ${before}`)
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const without = (rule, name, expectedRules) => ({
  document: call,
  name,
  expectedRules,
  mutate: (spec) => replaceOnce(spec, `${rule} == TRUE`, `${rule} == FALSE`),
})

const reaches = (witness, name) => ({
  document: call,
  name,
  expectedRules: ["FewTries"],
  mutate: (spec) => replaceOnce(spec, "FewTries ==", `FewTries == ${witness} /\\`),
})

export const probes = [
  without("SameRequestId", "Make a new request id for each try", ["MadeOnce"]),
  without("RememberLostAnswers", "Believe a refusal although an earlier try was lost", [
    "NotDoneIsTrue",
  ]),
  without("LookBeforeSending", "Send a try after the person signed out", [
    "OnlyForItsSignIn",
  ]),
  without("LookBeforeTelling", "Tell an answer that came after the person signed out", [
    "OnlyForItsSignIn",
  ]),
  without("StayWithOneSignIn", "Sign a later try as whoever is signed in by then", [
    "OnlyForItsSignIn",
  ]),
  without("SetTheClockOnce", "Set the clock each time the service says it is off", [
    "FewTries",
  ]),
  reaches("NeverMadeUnheard", "A change that was made can end as unknown"),
  reaches("NeverMadeAfterTheEnd", "A try can still arrive after the call is over"),
  reaches("NeverDoneAfterAWrongClock", "A call with a wrong clock can still be answered"),
]
