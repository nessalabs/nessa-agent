const sources = "auth-membership-sources"

const replaceOnce = (spec, from, to) => {
  if (spec.split(from).length !== 2) throw new Error(`not found once: ${from}`)
  return spec.replace(from, to)
}

export const probes = [
  {
    document: sources,
    name: "A token alone makes a member",
    expectedRules: ["RosterFollowsAdmin"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nInviteRequired == TRUE", "\nInviteRequired == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "roster" /\\ epoch["b"] = 0 /\\ steps = 0',
      ),
  },
  {
    document: sources,
    name: "A binding lands although the invite was withdrawn since it was read",
    expectedRules: ["RosterFollowsAdmin"],
    mutate: (spec) =>
      replaceOnce(spec, "\nWriteIfUnchanged == TRUE", "\nWriteIfUnchanged == FALSE"),
  },
  {
    document: sources,
    name: "Letting a subject in leaves the invite waiting",
    expectedRules: ["OneInviteOneMember"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nInviteUsedUp == TRUE", "\nInviteUsedUp == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "roster" /\\ epoch["b"] = 0',
      ),
  },
  {
    document: sources,
    name: "A new leader serves before it claims the registry",
    expectedRules: ["NoDeposedWrite", "ListingNeverRegresses"],
    mutate: (spec) => replaceOnce(spec, "\nClaimFirst == TRUE", "\nClaimFirst == FALSE"),
  },
  {
    document: sources,
    name: "With no claim a paused leader's stale member list overwrites a newer one",
    expectedRules: ["ListingNeverRegresses"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(
          replaceOnce(spec, "\nClaimFirst == TRUE", "\nClaimFirst == FALSE"),
          "\nNoDeposedWrite == ~deposed",
          "\nNoDeposedWrite == TRUE",
        ),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "listing"',
      ),
  },
  {
    document: sources,
    name: "A sign-in creates a person the member list never showed",
    expectedRules: ["RegistryIsTheList"],
    mutate: (spec) =>
      replaceOnce(spec, "\nAdmitNeverCreates == TRUE", "\nAdmitNeverCreates == FALSE"),
  },
  {
    document: sources,
    name: "An admin removes or demotes the only admin",
    expectedRules: ["RosterKeepsAnAdmin"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nKeepAnAdmin == TRUE", "\nKeepAnAdmin == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "roster" /\\ epoch["b"] = 0',
      ),
  },
]
