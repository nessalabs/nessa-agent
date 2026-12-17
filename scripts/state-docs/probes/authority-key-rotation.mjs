const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const document = "enterprise-authority-key-rotation"
const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (rule) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${rule}`)

export const probes = [
  {
    document,
    name: "Write the keyring without checking it moved",
    expectedRules: ["OneKeyPerGeneration"],
    mutate: off("KeyringCas"),
  },
  {
    document,
    name: "Let a deposed replica write the keyring",
    expectedRules: ["DeposedNeverRotates"],
    mutate: off("FenceChecked"),
  },
  {
    document,
    name: "Follow a rotation whoever signed it",
    expectedRules: ["PinnedOnlyHonest"],
    mutate: off("CheckSigner"),
  },
  {
    document,
    name: "Forget the dropped keys when judging behind",
    expectedRules: ["OldViewNeverBehind"],
    mutate: off("RememberDropped"),
  },
  {
    document,
    name: "Read a view past the kept chain as an unknown key",
    expectedRules: ["CurrentViewNeverUnknown"],
    mutate: off("GapReported"),
  },
  {
    document,
    name: "Witness: the organization follows the chain to the newest key",
    expectedRules: ["Witness"],
    mutate: witness("WitnessFollows"),
  },
  {
    document,
    name: "Witness: an organization past the kept chain is told so",
    expectedRules: ["Witness"],
    mutate: witness("WitnessGap"),
  },
  {
    document,
    name: "Witness: a forged view is dropped after a rotation",
    expectedRules: ["Witness"],
    mutate: witness("WitnessForgedDropped"),
  },
  {
    document,
    name: "Witness: a chain of the attacker's own keys reads as behind and pins nothing",
    expectedRules: ["Witness"],
    mutate: witness("WitnessForgedGap"),
  },
  {
    document,
    name: "Witness: an older honest view arriving late is dropped",
    expectedRules: ["Witness"],
    mutate: witness("WitnessOldDropped"),
  },
]
