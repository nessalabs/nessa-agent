const document = "gateway-artifact-follow"

const probe = (name, expectedRules, before, after) => ({
  document,
  name,
  expectedRules,
  mutate: (spec) => {
    const first = spec.indexOf(before)
    if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
      throw new Error(`The expected unique artifact-follow text was not found: ${before}`)
    return spec.slice(0, first) + after + spec.slice(first + before.length)
  },
})

export const probes = [
  probe(
    "Read where the artifact stands before watching it",
    ["ShowsTheNewest"],
    'Watching == sub \\in {"registered", "on"}',
    'Watching == sub = "on"',
  ),
  probe(
    "Leave out what the answer to a follow says",
    ["ShowsTheNewest"],
    "WorthReading(change) == change > shown",
    "WorthReading(change) == change > shown /\\ (told # change \\/ Len(wire) > 1)",
  ),
  probe(
    "Ask who may read only when the follow begins",
    ["NothingToldAfterRevoke"],
    "MayTell == allowed",
    "MayTell == TRUE",
  ),
]
