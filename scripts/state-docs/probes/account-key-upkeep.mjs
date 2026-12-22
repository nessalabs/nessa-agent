const upkeep = "gateway-account-key-upkeep"

function replaceOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error(`The expected unique account key text was not found: ${before}`)
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const without = (rule, name, expectedRules) => ({
  document: upkeep,
  name,
  expectedRules,
  mutate: (spec) => replaceOnce(spec, `${rule} == TRUE`, `${rule} == FALSE`),
})

const reaches = (witness, name) => ({
  document: upkeep,
  name,
  expectedRules: ["NeverRushed"],
  mutate: (spec) => replaceOnce(spec, "NeverRushed ==", `NeverRushed == ${witness} /\\`),
})

export const probes = [
  without("DropLateReads", "Hold a person the vault named before they signed out", [
    "WorksOnlyForThePresent",
  ]),
  without("ForgetOnChange", "Keep the person held until the next read of the vault", [
    "WorksOnlyForThePresent",
  ]),
  without("CheckWhichOpening", "Keep the person held for a vault that was opened again", [
    "WorksOnlyForThePresent",
  ]),
  without("CarryWhoAsked", "Make a waiting change for whoever is signed in by then", [
    "ChangesTheAskersOnly",
  ]),
  without("TakeTheSignalFirst", "Clear the signal when a run ends", [
    "KnownWorkIsPickedUp",
  ]),
  without("PauseAfterFailure", "Run again right after a failure", ["NeverRushed"]),
  without("KeepTheServicesPause", "Let a signal cut a pause the service asked for", [
    "NeverRushed",
  ]),
  without("StopWhereAsked", "Go on with a run after the service asked for a pause", [
    "NeverRushed",
  ]),
  without("HearEveryAnswer", "Miss the pause named in the answer to a person's change", [
    "NeverRushed",
  ]),
  without(
    "KeepThePauseWithTheAccount",
    "Forget the service's pause when the vault is opened again",
    ["NeverRushed"],
  ),
  without(
    "IgnoreAnothersRun",
    "Let the last person's run decide when the next one starts",
    ["PauseIsForThePresent"],
  ),
  reaches(
    "NeverHeldAgain",
    "Another person is worked for once the vault is opened again",
  ),
  reaches("NeverPausedForTwo", "The service's pause can last for two accounts at once"),
  reaches("NeverDoneAfterFailing", "Work can be waiting with a signal after a failure"),
]
