const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

export const probes = [
  {
    document: "gateway-deployment-leader",
    name: "Read a store before every fence is raised (the new leader decides nothing, follower idle)",
    expectedRules: ["NoCommitAfterReplay"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nRaiseBeforeReplay == TRUE", "\nRaiseBeforeReplay == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "follower" /\\ ~wake /\\ fview = << >> /\\ ~decided["b1"]',
      ),
  },
  {
    document: "gateway-deployment-leader",
    name: "Let the audit store check the record store's fence in a separate step",
    expectedRules: ["NoCommitAfterReplay"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nOwnFence == TRUE", "\nOwnFence == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "follower"',
      ),
  },
  {
    document: "gateway-deployment-leader",
    name: "Check only expected_revision, with no fence (follower idle)",
    expectedRules: ["NoCommitAfterReplay", "NoTornDecision", "EpochMonotonePerStore"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nFenceCheck == TRUE", "\nFenceCheck == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "follower" /\\ fview = << >>',
      ),
  },
  {
    document: "gateway-deployment-leader",
    name: "Serve after replay without rolling torn decisions forward",
    expectedRules: ["NoTornDecision"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nRollForward == TRUE", "\nRollForward == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "follower"',
      ),
  },
  {
    document: "gateway-deployment-leader",
    name: "Commit a records write in two transactions (part, then the rest)",
    expectedRules: ["WholeWritesReplayed"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nOneCommitPerWrite == TRUE", "\nOneCommitPerWrite == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "follower" /\\ fview = << >>',
      ),
  },
  {
    document: "gateway-deployment-leader",
    name: "Write the intent to the registry first, roll forward from the records",
    expectedRules: ["NoTornDecision"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nWriteOrder == RecFirst", "\nWriteOrder == RegFirst"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "follower"',
      ),
  },
  {
    document: "gateway-deployment-leader",
    name: "Send the change in the wake and apply it",
    expectedRules: ["FollowerShowsCommitted"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nWakeThenRead == TRUE", "\nWakeThenRead == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "follower"',
      ),
  },
  {
    document: "gateway-deployment-leader",
    name: "Witness: a zombie's decision is rolled forward by the next leader",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nWitness == TRUE", "\nWitness == NoRollForwardHappens"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "follower"',
      ),
  },
  {
    document: "gateway-deployment-leader",
    name: "Witness: the epoch-1 leader decides and is then refused",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nWitness == TRUE", "\nWitness == NoZombieRefused"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "follower"',
      ),
  },
  {
    document: "gateway-deployment-leader",
    name: "Let a restarted incarnation retake its slot's lease without a new epoch (one retake, b1 idle)",
    expectedRules: ["OneWriterPerEpoch", "NoTornDecision"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nRetakeBumps == TRUE", "\nRetakeBumps == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "retake" /\\ pc["b1"] = "idle" /\\ Len(xlog) <= 1',
      ),
  },
  {
    document: "gateway-deployment-leader",
    name: "Let the runner act on any command",
    expectedRules: ["SandboxOneController"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nSandboxEpochCheck == TRUE", "\nSandboxEpochCheck == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "sandbox"',
      ),
  },
  {
    document: "gateway-deployment-leader",
    name: "Let a late Adopt lower the runner's epoch",
    expectedRules: ["SandboxOneController"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nAdoptMonotone == TRUE", "\nAdoptMonotone == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "sandbox"',
      ),
  },
  {
    document: "gateway-deployment-leader",
    name: "Stamp an output with the runner's epoch, not its command's",
    expectedRules: ["OutputFromOwnEpoch"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nStampCmdEpoch == TRUE", "\nStampCmdEpoch == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "sandbox"',
      ),
  },
  {
    document: "gateway-deployment-leader",
    name: "Accept an output without an epoch check",
    expectedRules: ["OutputFromOwnEpoch"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nAcceptChecksEpoch == TRUE", "\nAcceptChecksEpoch == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "sandbox"',
      ),
  },
  {
    document: "gateway-deployment-leader",
    name: "Witness: an epoch-1 output is pending after the runner adopted epoch 2",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nWitness == TRUE", "\nWitness == NoStaleOutputAfterAdopt"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "sandbox"',
      ),
  },
  {
    document: "gateway-deployment-leader-effects",
    name: "Key an effect per sender, not by its intent",
    expectedRules: ["EffectDuplicatesShareKey"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nIdemKey == TRUE", "\nIdemKey == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "effects"',
      ),
  },
  {
    document: "gateway-deployment-leader-effects",
    name: "Send an effect without re-checking the lease",
    expectedRules: ["NoEffectAfterSuccessor"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nPreEffectCheck == TRUE", "\nPreEffectCheck == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "effects"',
      ),
  },
  {
    document: "gateway-deployment-leader-effects",
    name: "Let a pause between the lease check and the send outlast the lease",
    expectedRules: ["NoEffectAfterSuccessor"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nBoundedPause == TRUE", "\nBoundedPause == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "effects"',
      ),
  },
  {
    document: "gateway-deployment-leader-effects",
    name: "Witness: with an unbounded pause, a zombie's effect lands after the new leader's",
    expectedRules: ["Witness", "NoEffectAfterSuccessor"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(
          replaceOnce(spec, "\nBoundedPause == TRUE", "\nBoundedPause == FALSE"),
          "\nWitness == TRUE",
          "\nWitness == NoZombieEffectAfterNew",
        ),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "effects"',
      ),
  },
]
