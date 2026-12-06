const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const safetyOnly = (spec) =>
  replaceOnce(spec, '\nSlotLetGo == <>(slot = "released")', "\nSlotLetGo == []TypeOK")
const both = (first, second) => (spec) => second(first(spec))
const witness = (claim) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

export const probes = [
  {
    document: "gateway-sandbox-lost-lease",
    name: "End answers released whatever the sandbox knows",
    expectedRules: ["NoOpeningBesideTheRun"],
    mutate: off("AnswerOnlyAccounted"),
  },
  {
    document: "gateway-sandbox-lost-lease",
    name: "A kept stop is never asked again",
    expectedRules: ["KeptStopIsAskedAgain"],
    mutate: both(off("RetryWhenAccounted"), safetyOnly),
  },
  {
    document: "gateway-sandbox-lost-lease",
    name: "No sweep for a runner gone past its budget",
    expectedRules: ["LostRunnerIsSwept"],
    mutate: both(off("SweepLostRunner"), safetyOnly),
  },
  {
    document: "gateway-sandbox-lost-lease",
    name: "An exit the runner could not confirm counts as gone at once",
    expectedRules: ["NoOpeningBesideTheRun"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        '\n  \\/ run = "exited"\n',
        '\n  \\/ run \\in {"exited", "unsure"}\n',
      ),
  },
  {
    document: "gateway-sandbox-lost-lease",
    name: "The exit word of a run already given up on is dropped",
    expectedRules: ["NoOpeningBesideTheRun"],
    mutate: off("WordSettlesGivenUp"),
  },
  {
    document: "gateway-sandbox-lost-lease",
    name: "Witness: a slot is kept with its End unanswered",
    expectedRules: ["Witness"],
    mutate: witness('slot # "retained"'),
  },
  {
    document: "gateway-sandbox-lost-lease",
    name: "Witness: the next lease opens after a crash",
    expectedRules: ["Witness"],
    mutate: witness('~(next /\\ runner = "dead" /\\ record = "asleep")'),
  },
]
