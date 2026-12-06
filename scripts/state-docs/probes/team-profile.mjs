const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const scoped = (spec, from, to, scope) =>
  replaceOnce(
    replaceOnce(spec, from, to),
    "\nControlScope == TRUE",
    `\nControlScope == ${scope}`,
  )

export const probes = [
  {
    document: "gateway-team-profile",
    name: "Open a team turn with its members' personal MCP servers, admitted once at open",
    expectedRules: ["NoPersonCredential"],
    mutate: (spec) =>
      scoped(
        spec.replace("\nPersonalRechecksChat == TRUE", "\nPersonalRechecksChat == FALSE"),
        "\nTeamStandInsOnly == TRUE",
        "\nTeamStandInsOnly == FALSE",
        'scenario = "connectors"',
      ),
  },
  {
    document: "gateway-team-profile",
    name: "Let a person attach their own sign-in to a team profile",
    expectedRules: ["NoPersonCredential"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nAttachTeamOrOrgOnly == TRUE",
        "\nAttachTeamOrOrgOnly == FALSE",
        'scenario = "connectors" /\\ Cardinality(attached) <= 1 /\\ calls = {}',
      ),
  },
  {
    document: "gateway-team-profile",
    name: "Resolve the connector set once at turn start",
    expectedRules: ["AttachedAtCall"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nResolveAtCall == TRUE",
        "\nResolveAtCall == FALSE",
        'scenario = "connectors"',
      ),
  },
  {
    document: "gateway-team-profile",
    name: "Move a chat to another team and start turns without checking its profile",
    expectedRules: ["CallOwnedByTurnTeamOrOrg"],
    mutate: (spec) =>
      scoped(
        replaceOnce(
          spec,
          "\nTransferChecksProfile == TRUE",
          "\nTransferChecksProfile == FALSE",
        ),
        "\nStartChecksProfile == TRUE",
        "\nStartChecksProfile == FALSE",
        'scenario = "connectors"',
      ),
  },
  {
    document: "gateway-team-profile",
    name: "Read the model from the profile on every request",
    expectedRules: ["ModelFixedPerTurn"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nModelFixedAtStart == TRUE",
        "\nModelFixedAtStart == FALSE",
        'scenario = "model"',
      ),
  },
  {
    document: "gateway-team-profile",
    name: "Witness: a call with an org-owned connector",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nWitness == TRUE",
        "\nWitness == NoOrgConnectorCall",
        'scenario = "connectors"',
      ),
  },
  {
    document: "gateway-team-profile",
    name: "Witness: a call in a turn started after the chat moved to T2",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nWitness == TRUE",
        "\nWitness == NoCallAfterTransfer",
        'scenario = "connectors"',
      ),
  },
  {
    document: "gateway-team-profile",
    name: "Witness: a connector is detached while a turn runs",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nWitness == TRUE",
        "\nWitness == NoDetachInTurn",
        'scenario = "connectors"',
      ),
  },
  {
    document: "gateway-team-profile",
    name: "Write the profile's model into the turn record, not the session's",
    expectedRules: ["ModelFixedPerTurn"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nFactsFromSession == TRUE",
        "\nFactsFromSession == FALSE",
        'scenario = "model"',
      ),
  },
  {
    document: "gateway-team-profile",
    name: "Move the chat to its profile's model while a turn runs",
    expectedRules: ["ModelFixedPerTurn"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nAlignOnlyIdle == TRUE",
        "\nAlignOnlyIdle == FALSE",
        'scenario = "model"',
      ),
  },
  {
    document: "gateway-team-profile",
    name: "Let a person change a team chat's agent or model",
    expectedRules: ["ModelFixedPerTurn"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nPeopleKeepOffSession == TRUE",
        "\nPeopleKeepOffSession == FALSE",
        'scenario = "model"',
      ),
  },
  {
    document: "gateway-team-profile",
    name: "Save the turn's facts with the owner read before the agent opened",
    expectedRules: ["FactsNameOwnerAtSave"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nOwnersHeldToSave == TRUE",
        "\nOwnersHeldToSave == FALSE",
        'scenario = "connectors"',
      ),
  },
]
