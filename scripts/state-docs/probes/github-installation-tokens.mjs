const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const witness = (spec, claim) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

const control = (name) => (spec) =>
  replaceOnce(spec, `\n${name} == TRUE`, `\n${name} == FALSE`)

const document = "gateway-github-installation-tokens"

export const probes = [
  {
    document,
    name: "Let every caller without a token post its own mint",
    expectedRules: ["OneMintAtATime"],
    mutate: control("SingleFlight"),
  },
  {
    document,
    name: "Hand out a cached token until it has expired",
    expectedRules: ["FreshAtHandout"],
    mutate: control("CacheMargin"),
  },
  {
    document,
    name: "Ask connector.use only before the token is fetched",
    expectedRules: ["AttachedAtIssue"],
    mutate: control("DecideAfter"),
  },
  {
    document,
    name: "Hand out a fetched token without a second look at its expiry",
    expectedRules: ["FreshAtHandout"],
    mutate: control("FreshAtIssue"),
  },
  {
    document,
    name: "Witness: two callers share one mint",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(spec, '~(posts = 1 /\\ \\A c \\in Callers : \\E i \\in issued : i.c = c)'),
  },
  {
    document,
    name: "Witness: a cached token is handed out after a mint",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        spec,
        '~(\\E i, j \\in issued : i.c # j.c /\\ i.exp = j.exp /\\ i.at # j.at /\\ posts = 1)',
      ),
  },
  {
    document,
    name: "Witness: a detach during a mint refuses the waiting caller",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        spec,
        '~(~attached /\\ posts = 1 /\\ \\A c \\in Callers : pc[c] = "done" /\\ issued = {} /\\ cache # None)',
      ),
  },
]
