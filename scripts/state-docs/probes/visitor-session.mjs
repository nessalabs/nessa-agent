const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const document = "enterprise-visitor-session"
const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (rule) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${rule}`)

export const probes = [
  {
    document,
    name: "Admit a statement whose signer B's view does not list as Joined",
    expectedRules: ["SignerIsJoinedSibling"],
    mutate: off("CheckSignerJoined"),
  },
  {
    document,
    name: "Admit a sibling's statement for a person who is not its member",
    expectedRules: ["VouchedPersonIsMemberOfSigner"],
    mutate: off("CheckMemberOfSigner"),
  },
  {
    document,
    name: "Qualify the principal by the org the statement claims",
    expectedRules: ["NoSpeakingForOthers"],
    mutate: off("CheckQualifyBySigner"),
  },
  {
    document,
    name: "Admit an expired statement",
    expectedRules: ["NoSessionPastExpiry"],
    mutate: off("CheckExpiry"),
  },
  {
    document,
    name: "Keep a session open after its statement expires",
    expectedRules: ["NoSessionPastExpiry"],
    mutate: off("CheckExpiryCloses"),
  },
  {
    document,
    name: "Admit a statement signed toward another org",
    expectedRules: ["StatementOnlyForItsTarget"],
    mutate: off("CheckTarget"),
  },
  {
    document,
    name: "Keep a session after a view says the signer left or the person is gone",
    expectedRules: ["SessionEndsWithItsCause"],
    mutate: off("CheckEndOnView"),
  },
  {
    document,
    name: "Keep a session after B turns its sharing_out Off",
    expectedRules: ["SessionEndsWithItsCause"],
    mutate: off("CheckEndOnSharingOff"),
  },
  {
    document,
    name: "The home org signs while its sharing_in is Off",
    expectedRules: ["HomeOrgRuleHolds"],
    mutate: off("CheckHomeSharing"),
  },
  {
    document,
    name: "The home org signs toward an org its view does not list as Joined",
    expectedRules: ["HomeOrgRuleHolds"],
    mutate: off("CheckHomeView"),
  },
  {
    document,
    name: "Admit a visitor on a view past its maximum age",
    expectedRules: ["StaleViewAdmitsNoVisitor"],
    mutate: off("CheckViewFresh"),
  },
  {
    document,
    name: "Keep a session when B's view passes its maximum age",
    expectedRules: ["StaleViewAdmitsNoVisitor", "SessionEndsWithItsCause"],
    mutate: off("CheckStaleCloses"),
  },
  {
    document,
    name: "Admit while B's sharing_out is Off",
    expectedRules: ["ResourceOrgRuleHolds"],
    mutate: off("CheckSharingOut"),
  },
  {
    document,
    name: "Admit while B's view shows the signer's sharing_in Off",
    expectedRules: ["ResourceOrgSeesHomeRule"],
    mutate: off("CheckSignerSharingIn"),
  },
  {
    document,
    name: "Keep a session after a view shows the signer's sharing_in Off",
    expectedRules: ["ResourceOrgSeesHomeRule", "SessionEndsWithItsCause"],
    mutate: off("CheckEndOnHomeSharingOff"),
  },
  {
    document,
    name: "Admit a replayed statement older than the newest B accepted for that person",
    expectedRules: ["NewestStatementWins"],
    mutate: off("CheckNewest"),
  },
  {
    document,
    name: "The home org signs while its own view is past its maximum age",
    expectedRules: ["VouchNeedsFreshView"],
    mutate: off("CheckHomeFresh"),
  },
  {
    document,
    name: "Witness: B admits a visitor",
    expectedRules: ["Witness"],
    mutate: witness("NeverAdmitted"),
  },
  {
    document,
    name: "Witness: a person in both orgs visits B as the home org's person",
    expectedRules: ["Witness"],
    mutate: witness("NeverDualMemberVisits"),
  },
  {
    document,
    name: "Witness: a session is live after the signer left, before B's view shows it",
    expectedRules: ["Witness"],
    mutate: witness("NeverLiveAfterSignerLeft"),
  },
  {
    document,
    name: "Witness: a session is live after the person is gone, before B's view shows it",
    expectedRules: ["Witness"],
    mutate: witness("NeverLiveAfterPersonGone"),
  },
  {
    document,
    name: "Witness: a session is live after the home org turns sharing_in Off",
    expectedRules: ["Witness"],
    mutate: witness("NeverLiveAfterHomeTurnsOff"),
  },
  {
    document,
    name: "Witness: a live statement is refused because the signer left",
    expectedRules: ["Witness"],
    mutate: witness("NeverLiveStatementRefused"),
  },
  {
    document,
    name: "Witness: an expired statement stays in hand",
    expectedRules: ["Witness"],
    mutate: witness("NeverExpiredInHand"),
  },
  {
    document,
    name: "Witness: B's view passes its maximum age",
    expectedRules: ["Witness"],
    mutate: witness("NeverStale"),
  },
  {
    document,
    name: "Witness: B admits a visitor on a statement after the home org's registry dropped the team",
    expectedRules: ["Witness"],
    mutate: witness("NeverTeamDropped"),
  },
  {
    document,
    name: "Witness: B accepts a newer registry revision for the person",
    expectedRules: ["Witness"],
    mutate: witness("NeverNewerAccepted"),
  },
  {
    document,
    name: "Witness: the home org's view passes its maximum age",
    expectedRules: ["Witness"],
    mutate: witness("NeverHomeStale"),
  },
]
