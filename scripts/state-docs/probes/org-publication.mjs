const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const document = "enterprise-org-publication"
const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (rule) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${rule}`)

export const probes = [
  {
    document,
    name: "Keep a replayed older publication over a newer one",
    expectedRules: ["PublicationNeverGoesBack"],
    mutate: off("KeepNewest"),
  },
  {
    document,
    name: "Keep a publication from an org that has left",
    expectedRules: ["OnlyJoinedOrgsPublish"],
    mutate: off("CheckJoined"),
  },
  {
    document,
    name: "Send a Hidden org's people to every org",
    expectedRules: ["HiddenPeopleNotSent"],
    mutate: off("HidePeople"),
  },
  {
    document,
    name: "Send a Hidden org's membership rows with any person who is sent",
    expectedRules: ["HiddenMembershipOnlyForNeeds"],
    mutate: off("RowsOnlyForListed"),
  },
  {
    document,
    name: "Hold back a needed person's Hidden membership rows",
    expectedRules: ["NeededMembershipStillSent"],
    mutate: off("RowsForNeeds"),
  },
  {
    document,
    name: "Send a Hidden org's team names",
    expectedRules: ["HiddenTeamsNotSent"],
    mutate: off("TeamsOnlyForListed"),
  },
  {
    document,
    name: "Ignore needs when the view is made",
    expectedRules: ["NeededPeopleStillSent"],
    mutate: off("SendNeeded"),
  },
  {
    document,
    name: "Send only the people a team share names, not the team's members",
    expectedRules: ["NeededPeopleStillSent"],
    mutate: off("SendTeamMembers"),
  },
  {
    document,
    name: "Keep a need after its offer is withdrawn",
    expectedRules: ["NeedsOnlyWithLiveOffer"],
    mutate: off("LapseOnWithdraw"),
  },
  {
    document,
    name: "Accept a need without a live offer",
    expectedRules: ["HiddenNeedsTheirOffer", "NeedsOnlyWithLiveOffer"],
    mutate: off("CheckOffer"),
  },
  {
    document,
    name: "Accept a need only for a person found in the view now",
    expectedRules: ["OfferedNeedsKept"],
    mutate: off("OfferIsEnough"),
  },
  {
    document,
    name: "Witness: a replayed older publication is dropped",
    expectedRules: ["Witness"],
    mutate: witness("NoStaleDropped"),
  },
  {
    document,
    name: "Witness: a publication from an org that left is refused",
    expectedRules: ["Witness"],
    mutate: witness("NoOutsiderRefused"),
  },
  {
    document,
    name: "Witness: a need is trimmed",
    expectedRules: ["Witness"],
    mutate: witness("NoNeedTrimmed"),
  },
  {
    document,
    name: "Witness: a need lapses when its offer is withdrawn",
    expectedRules: ["Witness"],
    mutate: witness("NoNeedLapsed"),
  },
  {
    document,
    name: "Witness: a needed team's member is sent with their Hidden org's row",
    expectedRules: ["Witness"],
    mutate: witness("NoTeamNeedThroughHiding"),
  },
  {
    document,
    name: "Witness: a person of a Hidden org is not sent",
    expectedRules: ["Witness"],
    mutate: witness("NoHiddenPerson"),
  },
  {
    document,
    name: "Witness: a needed person is sent while their only org is Hidden",
    expectedRules: ["Witness"],
    mutate: witness("NoNeedThroughHiding"),
  },
  {
    document,
    name: "Witness: a needed person stops being sent once no Joined org holds them",
    expectedRules: ["Witness"],
    mutate: witness("NoNeedWithoutHome"),
  },
  {
    document,
    name: "Witness: a person is sent without their Hidden org's membership row",
    expectedRules: ["Witness"],
    mutate: witness("NoRowHeldBack"),
  },
  {
    document,
    name: "Witness: a needed person is sent with their Hidden org's membership row",
    expectedRules: ["Witness"],
    mutate: witness("NoNeededHiddenRow"),
  },
  {
    document,
    name: "Witness: a need arrives after the person's org hid and is kept by its offer",
    expectedRules: ["Witness"],
    mutate: witness("NoNeedFromHistory"),
  },
]
