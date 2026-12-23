const phone = "gateway-phone-cloud-account"

function replaceOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error(`The expected unique phone account text was not found: ${before}`)
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const without = (rule, name, expectedRules) => ({
  document: phone,
  name,
  expectedRules,
  mutate: (spec) => replaceOnce(spec, `${rule} == TRUE`, `${rule} == FALSE`),
})

// Two sign-ins finishing for two people would pass the checker's limit.
const forOnePerson = (probe) => ({
  ...probe,
  mutate: (spec) =>
    replaceOnce(probe.mutate(spec), `p[3] = "a"`, `p[2] = "a" /\\ p[3] = "a"`),
})

const reaches = (witness, name) => ({
  document: phone,
  name,
  expectedRules: ["SignedOutStaysSignedOut"],
  mutate: (spec) =>
    replaceOnce(
      spec,
      "SignedOutStaysSignedOut ==",
      `SignedOutStaysSignedOut == ${witness} /\\`,
    ),
})

export const probes = [
  forOnePerson(
    without("OneFinishesAtATime", "Finish two sign-ins at once", ["TheLatestStays"]),
  ),
  forOnePerson(
    without("LookBeforeFinishing", "Finish a sign-in after a later one began", [
      "TheLatestStays",
    ]),
  ),
  without("LookBeforeKeeping", "Keep a sign-in after the person signed out", [
    "SignedOutStaysSignedOut",
  ]),
  forOnePerson(
    without("KeepWhatWasFinished", "Drop a finished sign-in because a later one began", [
      "TheLatestStays",
    ]),
  ),
  without("LeaveTheOtherPerson", "Forget the other person's sign-in", [
    "NothingIsLeftBehind",
  ]),
  without("LeaveWhatIsNotKept", "Forget a sign-in that wasn't kept", [
    "NothingIsLeftBehind",
  ]),
  forOnePerson(
    without("HearOnlyForItsOwn", "Believe a refusal of an earlier sign-in", [
      "ToldOnlyWhenTrue",
    ]),
  ),
  without(
    "DoubtBeforeFinishing",
    "Finish a sign-in without noting that it may replace one",
    ["WhatIsKeptCounts"],
  ),
  without("DoubtWhatIsNotKept", "Forget that a sign-in that wasn't kept replaced one", [
    "WhatIsKeptCounts",
  ]),
  without("DoubtWhatMayArrive", "Forget that an earlier request may still arrive", [
    "WhatIsKeptCounts",
  ]),
  reaches("NeverToldOfAnEnd", "The phone can hear that it was removed"),
  reaches("NeverSignedOutInDoubt", "A lost answer can sign the phone out"),
  reaches("NeverLeavesTwo", "Two sign-ins can wait to end"),
  reaches(
    "NeverKeepsAfterNewerBegan",
    "One can be kept while a later one is in the browser",
  ),
]
