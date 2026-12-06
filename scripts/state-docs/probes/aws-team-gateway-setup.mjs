const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (claim) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

const scoped = (scope, mutate) => (spec) =>
  replaceOnce(mutate(spec), "\nControlScope == TRUE", `\nControlScope == ${scope}`)

const document = "gateway-aws-team-gateway-setup"

export const probes = [
  {
    document,
    name: "An app that takes any stack named Nessa for its own",
    expectedRules: ["ForeignUntouched"],
    mutate: off("OwnershipChecked"),
  },
  {
    document,
    name: "An app that applies by sending the template again",
    expectedRules: ["AppliedIsShown", "OneExecute"],
    mutate: off("ExecutesTheShownSet"),
  },
  {
    document,
    name: "An app that shows a plan answer from an earlier run",
    expectedRules: ["ShownMatchesForm"],
    mutate: off("StaleDropped"),
  },
  {
    document,
    name: "An app that offers to delete a stack after any failure",
    expectedRules: ["NeverDeleteHeld"],
    mutate: scoped("rival /\\ run = 1", off("DeleteOnlyNeverCreated")),
  },
  {
    document,
    name: "An app that answers ready without turning on termination protection",
    expectedRules: ["ReadyIsReal"],
    mutate: off("ProtectBeforeReady"),
  },
  {
    document,
    name: "An app that leaves a found stack without termination protection",
    expectedRules: ["ReadyIsReal"],
    mutate: off("RepairOnLook"),
  },
  {
    document,
    name: "An app that answers ready when CloudFormation finishes",
    expectedRules: ["ReadyIsReal"],
    mutate: off("VerifyServed"),
  },
  {
    document,
    name: "Witness: a setup reaches ready",
    expectedRules: ["Witness"],
    mutate: witness("NoReady"),
  },
  {
    document,
    name: "Witness: the app's own change reaches ready",
    expectedRules: ["Witness"],
    mutate: witness("NoReadyAfterCreate"),
  },
  {
    document,
    name: "Witness: a change fails or the gateway does not take the release",
    expectedRules: ["Witness"],
    mutate: witness("NoFailed"),
  },
  {
    document,
    name: "Witness: a foreign stack is refused",
    expectedRules: ["Witness"],
    mutate: witness("NoRefused"),
  },
  {
    document,
    name: "Witness: someone else's change makes the waiting change set obsolete",
    expectedRules: ["Witness"],
    mutate: witness("NoObsolete"),
  },
  {
    document,
    name: "Witness: an execute is asked again after its answer was lost",
    expectedRules: ["Witness"],
    mutate: witness("NoRetry"),
  },
  {
    document,
    name: "Witness: a failed first creation is removed",
    expectedRules: ["Witness"],
    mutate: witness("NoRemoved"),
  },
]
