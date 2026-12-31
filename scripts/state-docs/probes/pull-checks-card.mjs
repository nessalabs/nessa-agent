const card = "desktop-chat-pull-checks-card"

function replaceOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error(`The expected unique checks-card text was not found: ${before}`)
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const probe = (name, expectedRules, before, after) => ({
  document: card,
  name,
  expectedRules,
  mutate: (spec) => replaceOnce(spec, before, after),
})

export const probes = [
  probe(
    "Go on asking for a card that left the screen",
    ["StartsOnlyWhileSeen"],
    "/\\ seen' = FALSE\n  /\\ due' = FALSE",
    "/\\ seen' = FALSE\n  /\\ UNCHANGED due",
  ),
  probe(
    "Read beside a read that has not answered",
    ["OneReadAtATime", "NeverGoesBack"],
    "NothingOutstanding(flights) == flights = {}",
    "NothingOutstanding(flights) == TRUE",
  ),
  probe(
    "Show what an earlier sign-in read",
    ["ShownIsOfThisSignIn"],
    "Taken(f) == f.of = account",
    "Taken(f) == TRUE",
  ),
  probe(
    "Keep what the last sign-in read",
    ["ShownIsOfThisSignIn"],
    "/\\ shown' = Nothing\n  /\\ shownOf' = account'",
    "/\\ UNCHANGED <<shown, shownOf>>",
  ),
  probe(
    "Stop after GitHub refused",
    ["NeverLeftWaiting"],
    "ELSE shown\n  /\\ due' = seen",
    "ELSE shown\n  /\\ UNCHANGED due",
  ),
  probe(
    "Stop after a read that got lost",
    ["NeverLeftWaiting"],
    "/\\ due' = seen\n  /\\ UNCHANGED <<truth, account, shown, shownOf, seen, back>>",
    "/\\ UNCHANGED <<truth, account, shown, shownOf, seen, due, back>>",
  ),
]
