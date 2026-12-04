const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

export const probes = [
  {
    document: "gateway-model-egress",
    name: "Mint one token per conversation and epoch",
    expectedRules: ["PayerFixedAtTurnStart"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nTokenTurnBound == TRUE", "\nTokenTurnBound == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "identity"',
      ),
  },
  {
    document: "gateway-model-egress",
    name: "Inject the key per sandbox, not per turn user",
    expectedRules: ["NoForeignToken"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nPerUserToken == TRUE", "\nPerUserToken == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "identity"',
      ),
  },
  {
    document: "gateway-model-egress",
    name: "Accept a token from outside the sandbox (one epoch)",
    expectedRules: ["NoForeignToken"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nWorkloadBound == TRUE", "\nWorkloadBound == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "identity" /\\ epoch = 1',
      ),
  },
  {
    document: "gateway-model-egress",
    name: "Re-read model_use on every request",
    expectedRules: ["PayerFixedAtTurnStart"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nPayerFromToken == TRUE", "\nPayerFromToken == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "identity"',
      ),
  },
  {
    document: "gateway-model-egress",
    name: "Recompute the payer for the successor turn after a leader change (one turn)",
    expectedRules: ["PayerFixedAtTurnStart"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(
          spec,
          "\nSuccessorInheritsFacts == TRUE",
          "\nSuccessorInheritsFacts == FALSE",
        ),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "identity" /\\ init[2] = None',
      ),
  },
  {
    document: "gateway-model-egress",
    name: "Never check the token's epoch at the proxy (one turn)",
    expectedRules: ["DeadTokenOnlyWhileCacheStale"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nProxyEpochFence == TRUE", "\nProxyEpochFence == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "identity" /\\ init[2] = None',
      ),
  },
  {
    document: "gateway-model-egress",
    name: "Finding: a dead-epoch token is forwarded while the cache is stale",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nWitness == TRUE", "\nWitness == NoDeadToken"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "identity"',
      ),
  },
  {
    document: "gateway-model-egress",
    name: "Witness: a forward at epoch 2",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nWitness == TRUE", "\nWitness == NoForwardAfterEpochChange"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "identity"',
      ),
  },
  {
    document: "gateway-model-egress",
    name: "Witness: a forward charged to the team's own key",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nWitness == TRUE", "\nWitness == NoTeamKeyCharge"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "identity"',
      ),
  },
  {
    document: "gateway-model-egress",
    name: "Witness: a forward charged to the org key when the team sets none",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nWitness == TRUE", "\nWitness == NoOrgFallbackCharge"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "identity"',
      ),
  },
  {
    document: "gateway-model-egress",
    name: "Witness: a forward in the second turn",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nWitness == TRUE", "\nWitness == NoForwardInSecondTurn"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "identity"',
      ),
  },
  {
    document: "gateway-model-egress-budget",
    name: "Key the ledger by (conversation, turn), with no request id",
    expectedRules: ["OneRowPerReservedForward"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, '\nLedgerKey == "forward"', '\nLedgerKey == "turn"'),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "ledger"',
      ),
  },
  {
    document: "gateway-model-egress-budget",
    name: "Key the ledger by the agent's own request id",
    expectedRules: ["OneRowPerReservedForward"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(
          replaceOnce(spec, '\nLedgerKey == "forward"', '\nLedgerKey == "client"'),
          "c \\in Cids",
          "c \\in {1, 2}",
        ),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "ledger"',
      ),
  },
  {
    document: "gateway-model-egress-budget",
    name: "Settle the permit with the counted input when the request is sent",
    expectedRules: ["BudgetBound", "OneRowPerReservedForward"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(
          spec,
          '\nAdmission == "reserve"',
          '\nAdmission == "settle_at_forward"',
        ),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "ledger"',
      ),
  },
  {
    document: "gateway-model-egress-budget",
    name: "Admit while settled spend is under the limit, with no reservation",
    expectedRules: ["BudgetBound"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, '\nAdmission == "reserve"', '\nAdmission == "soft"'),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "ledger"',
      ),
  },
  {
    document: "gateway-model-egress-budget",
    name: "Leave the cache-write part out of the ledger",
    expectedRules: ["OneRowPerReservedForward", "BudgetBound"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nCountCacheWrite == TRUE", "\nCountCacheWrite == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "ledger"',
      ),
  },
  {
    document: "gateway-model-egress-budget",
    name: "Drop usage that arrives after the turn ended or the epoch moved",
    expectedRules: ["OneRowPerReservedForward", "BudgetBound"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nKeepLateUsage == TRUE", "\nKeepLateUsage == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "ledger"',
      ),
  },
  {
    document: "gateway-model-egress-budget",
    name: "Free the permit of a forward with no usage and write no row",
    expectedRules: ["OneRowPerReservedForward", "BudgetBound"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nLostKeepsPermit == TRUE", "\nLostKeepsPermit == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "ledger"',
      ),
  },
  {
    document: "gateway-model-egress-budget",
    name: "Witness: usage settles after its turn ended",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nWitness == TRUE", "\nWitness == NoLateSettle"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "ledger"',
      ),
  },
  {
    document: "gateway-model-egress-budget",
    name: "Witness: an account reaches its limit",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nWitness == TRUE", "\nWitness == NoSpendAtLimit"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "ledger"',
      ),
  },
  {
    document: "gateway-model-egress-budget",
    name: "Finding: spend passes the limit when a request costs more than its reservation",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nWitness == TRUE", "\nWitness == BudgetWithinLimit"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "excess"',
      ),
  },
  {
    document: "gateway-model-egress-budget",
    name: "Finding: a lost forward's row of W is not an upper bound",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nWitness == TRUE", "\nWitness == OneRowPerForward"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "excess"',
      ),
  },
  {
    document: "gateway-model-egress-budget",
    name: "Witness: spend reaches the bound with one permit",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nWitness == TRUE", "\nWitness == BudgetBoundNotReached"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "excess"',
      ),
  },
  {
    document: "gateway-model-egress-budget",
    name: "Witness: spend reaches the bound with two permits open",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nWitness == TRUE", "\nWitness == BudgetBoundNotReached"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "twopermits"',
      ),
  },
]
