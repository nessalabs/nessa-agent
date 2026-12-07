const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const document = "enterprise-visitor-connection"
const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (rule) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${rule}`)

export const probes = [
  {
    document,
    name: "Open a dial that arrives after the offer was withdrawn",
    expectedRules: ["SessionNeedsLiveOffer"],
    mutate: off("CheckLiveOffer"),
  },
  {
    document,
    name: "Open a connection for a person B made no offer to",
    expectedRules: ["SessionNeedsLiveOffer"],
    mutate: off("CheckOfferForPerson"),
  },
  {
    document,
    name: "Keep connections open when B withdraws the offer",
    expectedRules: ["SessionNeedsLiveOffer"],
    mutate: off("CheckCloseOnWithdraw"),
  },
  {
    document,
    name: "Open a connection on a statement that names another window's key",
    expectedRules: ["KeyBoundToPerson"],
    mutate: off("CheckKeyMatch"),
  },
  {
    document,
    name: "The home org binds a window's key to a person not signed in to it",
    expectedRules: ["KeyBoundToPerson"],
    mutate: off("CheckBindCaller"),
  },
  {
    document,
    name: "Open a dial that names an older offer revision",
    expectedRules: ["StaleDialDropped"],
    mutate: off("CheckDialRevision"),
  },
  {
    document,
    name: "Open a dial whose statement expired on the way",
    expectedRules: ["NoConnectionPastStatement"],
    mutate: off("CheckExpiry"),
  },
  {
    document,
    name: "Keep a connection open after its statement expires",
    expectedRules: ["NoConnectionPastStatement"],
    mutate: off("CheckExpiryCloses"),
  },
  {
    document,
    name: "A refresh reopens a connection B closed",
    expectedRules: ["ClosedStaysClosed"],
    mutate: off("CheckRefreshOnlyOpen"),
  },
  {
    document,
    name: "Witness: a visitor's window connects",
    expectedRules: ["Witness"],
    mutate: witness("NeverOpen"),
  },
  {
    document,
    name: "Witness: two windows of the same person are connected",
    expectedRules: ["Witness"],
    mutate: witness("NeverTwoWindows"),
  },
  {
    document,
    name: "Witness: an open connection is refreshed with a fresh statement",
    expectedRules: ["Witness"],
    mutate: witness("NeverRefreshed"),
  },
  {
    document,
    name: "Witness: a window reconnects after its statement expired",
    expectedRules: ["Witness"],
    mutate: witness("NeverReconnected"),
  },
  {
    document,
    name: "Witness: the offer is withdrawn while a window is dialing",
    expectedRules: ["Witness"],
    mutate: witness("NeverWithdrawnWhileDialing"),
  },
  {
    document,
    name: "Witness: a dial for an older offer revision is in flight after the offer was made again",
    expectedRules: ["Witness"],
    mutate: witness("NeverStaleDialPending"),
  },
  {
    document,
    name: "Witness: a withdrawal closes an open connection",
    expectedRules: ["Witness"],
    mutate: witness("NeverClosedByWithdrawal"),
  },
]
