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
      replaceOnce(spec, "\nInviteRequired == TRUE", "\nInviteRequired == FALSE"),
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
    name: "Removing a person leaves their invite waiting",
    expectedRules: ["RosterFollowsAdmin"],
    mutate: (spec) =>
      replaceOnce(spec, "\nRemovalClearsInvite == TRUE", "\nRemovalClearsInvite == FALSE"),
  },
  {
    document: sources,
    name: "With no fence a paused leader's stale member list overwrites a newer one",
    expectedRules: ["ListingNeverRegresses"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(
          replaceOnce(spec, "\nFenceCheck == TRUE", "\nFenceCheck == FALSE"),
          "\nNoDeposedWrite == ~deposed",
          "\nNoDeposedWrite == TRUE",
        ),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "listing"',
      ),
  },
]
