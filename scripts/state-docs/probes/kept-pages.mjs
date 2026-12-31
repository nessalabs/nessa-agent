const keptPages = "gateway-kept-pages"

function replaceOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error(`The expected unique kept-pages text was not found: ${before}`)
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const probe = (name, expectedRules, before, after) => ({
  document: keptPages,
  name,
  expectedRules,
  mutate: (spec) => replaceOnce(spec, before, after),
})

export const probes = [
  probe(
    "Leave a deleted artifact's kept rows behind",
    ["KeptIsThere"],
    "there' = there \\ {a} /\\ Commit(kept \\ {a})",
    "there' = there \\ {a} /\\ Commit(kept)",
  ),
  probe(
    "Bring back a list with artifacts of another moment",
    ["KeptIsThere"],
    "Whole(artifacts, list) == list \\subseteq artifacts /\\ Cardinality(list) <= Limit",
    "Whole(artifacts, list) == Cardinality(list) <= Limit",
  ),
  probe(
    "Change the list without waking the follow",
    ["Settled"],
    "Commit(set) == kept' = set /\\ dirty' = TRUE",
    "Commit(set) == kept' = set /\\ UNCHANGED dirty",
  ),
  probe(
    "Go on after a lost connection without the whole list",
    ["Settled"],
    "/\\ told' = <<>> /\\ dirty' = TRUE",
    "/\\ told' = <<>> /\\ UNCHANGED dirty",
  ),
  probe(
    "Keep a page past the limit",
    ["WithinLimit"],
    "Keepable(a) == a \\in there /\\ Cardinality(kept \\cup {a}) <= Limit",
    "Keepable(a) == a \\in there",
  ),
  probe(
    "Keep drawing a page that lost its dot",
    ["OnScreenIsKept"],
    "Still(list) == IF viewed \\in list THEN viewed ELSE 0",
    "Still(list) == viewed",
  ),
]
