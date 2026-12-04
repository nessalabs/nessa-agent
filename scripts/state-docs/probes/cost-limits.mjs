const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const document = "gateway-cost-limits"
const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const scope = (text) => (spec) =>
  replaceOnce(spec, "\nControlScope == TRUE", `\nControlScope == ${text}`)
const witness = (claim) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

export const probes = [
  {
    document,
    name: "Check only the payer (team) account's limit",
    expectedRules: ["HardCapAtEveryAdmission"],
    mutate: off("CheckAllAccounts"),
  },
  {
    document,
    name: "Lock only the team row; the org and person counters come from the pre-transaction snapshot",
    expectedRules: ["HardCapAtEveryAdmission"],
    mutate: off("LockAllAccounts"),
  },
  {
    document,
    name: "Read the limit outside the admission transaction (a limits cache), so a limit set mid-period is missed",
    expectedRules: ["HardCapAtEveryAdmission"],
    mutate: off("LimitReadInLock"),
  },
  {
    document,
    name: "Add late usage to the counters of the period it arrives in",
    expectedRules: ["CountersMatchLedger"],
    mutate: (spec) => scope("lowered = FALSE")(off("SettleInAdmissionPeriod")(spec)),
  },
  {
    document,
    name: "Witness: usage settles after the period rolled",
    expectedRules: ["Witness"],
    mutate: witness("NoLateSettle"),
  },
  {
    document,
    name: "Witness: two requests of two turns in flight at once",
    expectedRules: ["Witness"],
    mutate: witness("NoTwoInFlight"),
  },
  {
    document,
    name: "Witness: a person cap refuses while the team still has room",
    expectedRules: ["Witness"],
    mutate: witness("NoRefusalWithTeamRoom"),
  },
  {
    document,
    name: "Book counters only on accounts that have a limit; a limit set mid-period then sees zero spend",
    expectedRules: ["CountersMatchLedger", "HardCapAtEveryAdmission"],
    mutate: off("BookAllAccounts"),
  },
  {
    document,
    name: "Book counters only on limited accounts, with the counter index check set aside: the new person limit is overrun",
    expectedRules: ["HardCapAtEveryAdmission"],
    mutate: (spec) =>
      replaceOnce(
        off("BookAllAccounts")(spec),
        "\nCountersMatchLedger ==\n",
        "\nCountersMatchLedger == TRUE\nCountersMatchLedgerFull ==\n",
      ),
  },
  {
    document,
    name: "Witness: a request is admitted under a person limit set mid-period",
    expectedRules: ["Witness"],
    mutate: witness("NoAdmitUnderNewPersonLimit"),
  },
]
