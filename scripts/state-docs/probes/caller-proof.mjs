const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const document = "enterprise-caller-proof"
const flip = (flag, from, to) => (spec) =>
  replaceOnce(spec, `\n${flag} == ${from}`, `\n${flag} == ${to}`)
const off = (flag) => flip(flag, "TRUE", "FALSE")
const witness = (rule) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${rule}`)

export const probes = [
  {
    document,
    name: "Do not compare the proof's channel with the connection's client certificate",
    expectedRules: ["ChannelBound"],
    mutate: off("CheckChannel"),
  },
  {
    document,
    name: "Do not compare the proof's audience with this authority",
    expectedRules: ["OrganizationBound"],
    mutate: off("CheckAudience"),
  },
  {
    document,
    name: "Look the signer up among every organization's keys",
    expectedRules: ["OrganizationBound"],
    mutate: off("KeyFromClaimedOrg"),
  },
  {
    document,
    name: "Do not compare the ID token's nonce with the change's intent",
    expectedRules: ["AdminIntentBound"],
    mutate: off("CheckIntent"),
  },
  {
    document,
    name: "Accept an admin relayed by an organization they are not a member of",
    expectedRules: ["AdminRelayedByOwnOrg"],
    mutate: off("CheckVia"),
  },
  {
    document,
    name: "Check a join against the keys its acceptance brings",
    expectedRules: ["OrganizationBound"],
    mutate: flip("JoinKeysFromAcceptance", "FALSE", "TRUE"),
  },
  {
    document,
    name: "Let an organization the store does not hold join without an issued invite",
    expectedRules: ["NewcomerInvited"],
    mutate: off("NewcomerNeedsInvite"),
  },
  {
    document,
    name: "Do not compare an unknown organization's signer with the keys it brings",
    expectedRules: ["NewcomerKeysProven"],
    mutate: off("NewcomerSignsAsItself"),
  },
  {
    document,
    name: "Keep no seen set of (organization, nonce)",
    expectedRules: ["OnceWithinTerm"],
    mutate: off("NonceCache"),
  },
  {
    document,
    name: "Do not compare the frame's request, nonce and change with the claim",
    expectedRules: ["OrganizationBound"],
    mutate: off("ClaimMatches"),
  },
  {
    document,
    name: "Witness: an honest call is accepted",
    expectedRules: ["Witness"],
    mutate: witness("WitnessCall"),
  },
  {
    document,
    name: "Witness: an honest join is accepted",
    expectedRules: ["Witness"],
    mutate: witness("WitnessJoin"),
  },
  {
    document,
    name: "Witness: an organization the store does not hold joins with an invite",
    expectedRules: ["Witness"],
    mutate: witness("WitnessNewcomer"),
  },
  {
    document,
    name: "Witness: an admin change is accepted",
    expectedRules: ["Witness"],
    mutate: witness("WitnessAdmin"),
  },
  {
    document,
    name: "Witness: a call accepted in one term is accepted again after a new leader",
    expectedRules: ["Witness"],
    mutate: witness("WitnessReplayNewTerm"),
  },
]
