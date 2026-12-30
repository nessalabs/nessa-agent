const document = "sdk-own-calls-that-do-not-ask"

const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec
const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (rule) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${rule}`)

export const probes = [
  {
    document,
    name: "A turn that a schedule started makes the next one unasked",
    expectedRules: ["UnaskedOnlyWhenAttended", "NoChainByItself"],
    mutate: off("AttendedOnly"),
  },
  {
    document,
    name: "Nessa's rule is read before the person's own never",
    expectedRules: ["NeverWins"],
    mutate: off("NeverFirst"),
  },
  {
    document,
    name: "A message that repeats goes through like a single one",
    expectedRules: ["UnaskedOnlyWhenAttended"],
    mutate: off("OnceOnly"),
  },
  {
    document,
    name: "A timer is set without asking in some run",
    expectedRules: ["Witness"],
    mutate: witness('last.how # "Unasked"'),
  },
  {
    document,
    name: "A person allows a call in a turn nobody was there to start",
    expectedRules: ["Witness"],
    mutate: witness('~(last.how = "Allowed" /\\ last.turn = "Unattended")'),
  },
]
