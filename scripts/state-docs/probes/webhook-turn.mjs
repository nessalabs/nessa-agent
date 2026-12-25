const webhookTurn = "gateway-webhook-turn"

function replaceOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error(`The expected unique webhook turn text was not found: ${before}`)
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const without = (rule, name, expectedRules) => ({
  document: webhookTurn,
  name,
  expectedRules,
  mutate: (spec) => replaceOnce(spec, `${rule} == TRUE`, `${rule} == FALSE`),
})

const reaches = (witness, name) => ({
  document: webhookTurn,
  name,
  expectedRules: ["StartedIsTrue"],
  mutate: (spec) =>
    replaceOnce(spec, "StartedIsTrue ==", `StartedIsTrue == ${witness} /\\`),
})

export const probes = [
  without("KeepTheChat", "Look the chat up again on every try", ["OneTurnInOneChat"]),
  without("TryOneChatOnly", "Try the other chat after a refusal", ["OneTurnInOneChat"]),
  without("SetAsideWhatNobodyKnows", "Wait for a turn nobody can confirm", [
    "AlwaysAWayOn",
  ]),
  without("KeepTheAttempt", "Start a turn without recording the attempt", [
    "OneTurnInOneChat",
  ]),
  without("OnlyDispatchedIsStarted", "Count every settled attempt as a turn", [
    "StartedIsTrue",
  ]),
  reaches("NeverUnsure", "A webhook can be set aside as one that may have started"),
  reaches("NeverStartedAfterAMove", "A webhook can start after its issue moved"),
]
