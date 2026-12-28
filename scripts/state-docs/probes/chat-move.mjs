function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique chat-move action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const control = (name, expectedRules, before, after) => ({
  document: "gateway-chat-move",
  name,
  expectedRules,
  mutate: (spec) => replaceExactlyOnce(spec, before, after),
})

export const probes = [
  control(
    "Let the chat run there as soon as its copy arrives",
    ["OpenOnlyWhenSaved"],
    `[stands |-> "held", trip |-> m.trip, said |-> m.said]`,
    `[stands |-> "open", trip |-> m.trip, said |-> m.said]`,
  ),
  control(
    "Take the copy of a trip a second time",
    ["OneChat"],
    `CanTake(t) == far.stands # "gone" /\\ t > far.trip`,
    `CanTake(t) == far.stands # "gone" /\\ (t > far.trip \\/ (far.stands = "open" /\\ t = far.trip))`,
  ),
  control(
    "Hold the chat there while its agent works",
    ["OneChat"],
    `CanHold(m.trip) /\\ runs # "there"`,
    `CanHold(m.trip)`,
  ),
  control(
    "Open only the trip that the box knows",
    ["NeverStuck"],
    `CanOpen(t) == far.stands = "held" /\\ t >= far.trip`,
    `CanOpen(t) == far.stands = "held" /\\ t = far.trip`,
  ),
  control(
    "Take the chat back without saying what was lost",
    ["HomeIsNewest"],
    `place' = "here" /\\ told' = TRUE`,
    `place' = "here" /\\ UNCHANGED told`,
  ),
]
