const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const turnOff = (name, guard, expectedRules) => ({
  document: "gateway-call",
  name,
  expectedRules,
  mutate: (spec) => replaceOnce(spec, `\n${guard} == TRUE`, `\n${guard} == FALSE`),
})

export const probes = [
  turnOff("Enter a handler without a yes for this request", "AsksBeforeEntering", [
    "EntersOnlyWhenAllowed",
  ]),
  turnOff("Give the place back when the caller is answered", "WorkKeepsItsPlace", [
    "RunningWorkHoldsItsPlace",
  ]),
  turnOff("Keep the place of work that broke", "WorkGivesItsPlaceBack", [
    "PlacesComeBack",
  ]),
  turnOff("Say nothing happened after a panic or the deadline", "LostWorkIsUnknown", [
    "NoMeansNothingHappened",
  ]),
  turnOff("Let a handler refuse after it made the change", "RefusalsAreTrue", [
    "NoMeansNothingHappened",
  ]),
  turnOff("Answer again when late work ends", "FirstAnswerStands", ["OneEnd"]),
  turnOff("Say unknown for a method that changes nothing", "ReadsSayNothingHappened", [
    "ReadsAreNeverUnknown",
  ]),
  turnOff("Let an app's call run on without its caller", "AppWorkEndsWithCaller", [
    "AppWorkStops",
  ]),
  turnOff("Let an app's call run on after its answer", "AppWorkEndsWithAnswer", [
    "AppWorkStops",
  ]),
  turnOff("Stop listening without saying who writes the record", "ClaimsBeforeClosing", [
    "RecordIsTheAnswer",
  ]),
  turnOff("Forget to record a call stopped with its caller", "EndIsRecordedOnce", [
    "OneEnd",
  ]),
]
