function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique found-servers action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const document = "gateway-found-servers"

export const probes = [
  {
    document,
    name: "A look that ends last counts, however old it is",
    expectedRules: ["NeverBack"],
    mutate: (spec) => replaceExactlyOnce(spec, "IF n > list.look\n", "IF TRUE\n"),
  },
  {
    document,
    name: "A look is answered with the list as it was before",
    expectedRules: ["NotOlderThanAsked"],
    mutate: (spec) => replaceExactlyOnce(spec, "told == now\n", "told == list\n"),
  },
  {
    document,
    name: "The list goes while another look is under way",
    expectedRules: ["NeverBack"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "IF UnderWay(stages) = {} THEN None ELSE now",
        "[None EXCEPT !.there = UnderWay(stages) # {}]",
      ),
  },
  {
    document,
    name: "The list stays once no look is under way",
    expectedRules: ["NothingIsKept"],
    mutate: (spec) =>
      replaceExactlyOnce(spec, "IF UnderWay(stages) = {} THEN None ELSE now", "now"),
  },
]
