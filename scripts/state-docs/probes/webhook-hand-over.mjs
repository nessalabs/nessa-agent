const handOver = "gateway-webhook-hand-over"

function replaceOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error(`The expected unique webhook hand-over text was not found: ${before}`)
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const without = (rule, name, expectedRules) => ({
  document: handOver,
  name,
  expectedRules,
  mutate: (spec) => replaceOnce(spec, `${rule} == TRUE`, `${rule} == FALSE`),
})

const reaches = (witness, name) => ({
  document: handOver,
  name,
  expectedRules: ["OneTurnEach"],
  mutate: (spec) => replaceOnce(spec, "OneTurnEach ==", `OneTurnEach == ${witness} /\\`),
})

export const probes = [
  without("SaveBeforeConfirming", "Confirm a webhook before it is saved", [
    "NothingGoesMissing",
  ]),
  without("HandleBeforeSaving", "Save the place before the webhook is dealt with", [
    "ThePlaceIsTrue",
  ]),
  without("OneTurnForOneWebhook", "Start a turn each time a webhook is handed over", [
    "OneTurnEach",
  ]),
  without("StartAgainInANewInbox", "Keep the old place in a new inbox", [
    "ThePlaceIsTrue",
  ]),
  without("ConfirmationsNameTheirInbox", "Let a late confirmation empty a new inbox", [
    "NothingGoesMissing",
  ]),
  without("TellWhatWasGivenUp", "Pass over webhooks that were given up on", [
    "ThePlaceIsTrue",
  ]),
  reaches("NeverAllDoneInTheNewInbox", "Everything in a new inbox can be dealt with"),
  reaches("NeverTold", "The person can hear that webhooks are missing"),
]
