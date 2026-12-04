const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

export const probes = [
  {
    document: "gateway-sandbox-turn-defences",
    name: "Run every turn as one Unix user with one HOME",
    expectedRules: [
      "CallerLiveWhenAuthorised",
      "AttributedToCaller",
      "CredentialIsCallersInitiator",
    ],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nFreshUserPerTurn == TRUE", "\nFreshUserPerTurn == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "persons"',
      ),
  },
  {
    document: "gateway-sandbox-turn-defences",
    name: "Also write the MCP grant to a workspace file, processes outlive turns (one epoch)",
    expectedRules: [
      "CallerLiveWhenAuthorised",
      "AttributedToCaller",
      "CredentialIsCallersInitiator",
    ],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(
          replaceOnce(spec, "\nGrantOnAcpOnly == TRUE", "\nGrantOnAcpOnly == FALSE"),
          "\nKillAtTurnEnd == TRUE",
          "\nKillAtTurnEnd == FALSE",
        ),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "persons" /\\ epoch = 1',
      ),
  },
  {
    document: "gateway-sandbox-turn-defences",
    name: "Also write the MCP grant to a workspace file, processes killed at turn end",
    expectedRules: [
      "CallerLiveWhenAuthorised",
      "AttributedToCaller",
      "CredentialIsCallersInitiator",
    ],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nGrantOnAcpOnly == TRUE", "\nGrantOnAcpOnly == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "persons"',
      ),
  },
  {
    document: "gateway-sandbox-turn-defences",
    name: "Name only the conversation in the grant, processes outlive turns (one epoch)",
    expectedRules: [
      "CallerLiveWhenAuthorised",
      "AttributedToCaller",
      "CredentialIsCallersInitiator",
    ],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(
          replaceOnce(spec, "\nGrantTurnBound == TRUE", "\nGrantTurnBound == FALSE"),
          "\nKillAtTurnEnd == TRUE",
          "\nKillAtTurnEnd == FALSE",
        ),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "persons" /\\ epoch = 1',
      ),
  },
  {
    document: "gateway-sandbox-turn-defences",
    name: "Name the turn but not the epoch in the grant",
    expectedRules: ["CallerLiveWhenAuthorised", "AttributedToCaller"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nGrantEpochBound == TRUE", "\nGrantEpochBound == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "persons"',
      ),
  },
  {
    document: "gateway-sandbox-turn-defences",
    name: "Keep the grant valid until the epoch ends, processes outlive turns (one epoch)",
    expectedRules: ["CallerLiveWhenAuthorised"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(
          replaceOnce(spec, "\nRevokeAtTurnEnd == TRUE", "\nRevokeAtTurnEnd == FALSE"),
          "\nKillAtTurnEnd == TRUE",
          "\nKillAtTurnEnd == FALSE",
        ),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "persons" /\\ epoch = 1',
      ),
  },
  {
    document: "gateway-sandbox-turn-defences",
    name: "Pick the connector credential from the caller's claim",
    expectedRules: ["CredentialIsCallersInitiator"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nCredFromGrant == TRUE", "\nCredFromGrant == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "persons"',
      ),
  },
  {
    document: "gateway-sandbox-turn-defences",
    name: "Mount the initiator's connector token in the sandbox, processes outlive turns (one epoch)",
    expectedRules: ["CallerLiveWhenAuthorised"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(
          replaceOnce(spec, "\nTokensOnLeader == TRUE", "\nTokensOnLeader == FALSE"),
          "\nKillAtTurnEnd == TRUE",
          "\nKillAtTurnEnd == FALSE",
        ),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "persons" /\\ epoch = 1',
      ),
  },
  {
    document: "gateway-sandbox-turn-defences",
    name: "Mount the initiator's connector token in the sandbox, processes killed at turn end",
    expectedRules: ["CallerLiveWhenAuthorised"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nTokensOnLeader == TRUE", "\nTokensOnLeader == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "persons"',
      ),
  },
  {
    document: "gateway-sandbox-turn-defences",
    name: "Let the store accept a write below its fence",
    expectedRules: ["NoCommitAfterTurnEnd"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nStoreFence == TRUE", "\nStoreFence == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "persons"',
      ),
  },
  {
    document: "gateway-sandbox-turn-defences",
    name: "Let the sandbox reach any host",
    expectedRules: ["TokenOnlyToProxy"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nEgressAllowlist == TRUE", "\nEgressAllowlist == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "persons"',
      ),
  },
  {
    document: "gateway-sandbox-turn-defences",
    name: "Accepted: a deposed leader's checked call leaves after the leader change",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nWitness == TRUE", "\nWitness == CallerTurnLiveSameEpoch"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "persons"',
      ),
  },
  {
    document: "gateway-sandbox-turn-defences",
    name: "Witness: a connector call leaves the cell",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nWitness == TRUE", "\nWitness == NoConnectorCall"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "persons"',
      ),
  },
  {
    document: "gateway-sandbox-turn-defences",
    name: "Witness: the store accepts a commit",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nWitness == TRUE", "\nWitness == NoCommit"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "persons"',
      ),
  },
  {
    document: "gateway-sandbox-turn-defences",
    name: "Witness: a run adopted after a leader change calls a connector",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nWitness == TRUE", "\nWitness == NoCallInAdoptedRun"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "persons"',
      ),
  },
  {
    document: "gateway-sandbox-turn-defences",
    name: "Witness: the second person's turn calls a connector",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nWitness == TRUE", "\nWitness == NoCallInSecondTurn"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "persons"',
      ),
  },
  {
    document: "gateway-sandbox-turn",
    name: "Offer a person's own connector in a team chat",
    expectedRules: ["NoForeignPersonConnector"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(
          spec,
          'ConnKinds == IF TeamConnectorsOnly THEN {"team"} ELSE {"person"}',
          'ConnKinds == {"person"}',
        ),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "team"',
      ),
  },
  {
    document: "gateway-sandbox-turn",
    name: "Accepted: a teammate's workspace code drives team connectors in my turn",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nWitness == TRUE", "\nWitness == NoForeignAuthorship"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "team"',
      ),
  },
  {
    document: "gateway-sandbox-turn-defences",
    name: "Leave workspace git hooks on (one epoch)",
    expectedRules: ["IdealNoForeignAuthorship"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nGitHooksOff == TRUE", "\nGitHooksOff == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "ideal" /\\ epoch = 1',
      ),
  },
  {
    document: "gateway-sandbox-turn-defences",
    name: "Let the agent user write its native config (one epoch)",
    expectedRules: ["IdealNoForeignAuthorship"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nNativeDirReadOnly == TRUE", "\nNativeDirReadOnly == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "ideal" /\\ epoch = 1',
      ),
  },
  {
    document: "gateway-sandbox-turn-defences",
    name: "Writable native config and open egress (one epoch)",
    expectedRules: [
      "TokenNotSentByOthersConfig",
      "TokenOnlyToProxy",
      "IdealNoForeignAuthorship",
    ],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(
          replaceOnce(
            spec,
            "\nNativeDirReadOnly == TRUE",
            "\nNativeDirReadOnly == FALSE",
          ),
          "\nEgressAllowlist == TRUE",
          "\nEgressAllowlist == FALSE",
        ),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "ideal" /\\ epoch = 1',
      ),
  },
  {
    document: "gateway-sandbox-turn-defences",
    name: "Take a runner output whatever its command epoch",
    expectedRules: ["AttributedToCaller"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(
          spec,
          "\nOutputEpochChecked == TRUE",
          "\nOutputEpochChecked == FALSE",
        ),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "persons"',
      ),
  },
]
