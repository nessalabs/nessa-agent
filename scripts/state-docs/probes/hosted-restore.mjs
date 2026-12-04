const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const flip = (spec, flags, scope) =>
  replaceOnce(
    flags.reduce(
      (text, flag) => replaceOnce(text, `\n${flag} == TRUE`, `\n${flag} == FALSE`),
      spec,
    ),
    "\nControlScope == TRUE",
    `\nControlScope == ${scope}`,
  )

export const probes = [
  {
    document: "gateway-hosted-restore",
    name: "Restore without destroying the sandboxes, whose runners check the incarnation",
    expectedRules: ["RestoredLeaderServed"],
    mutate: (spec) => flip(spec, ["DestroyHolders"], 'scenario = "epoch"'),
  },
  {
    document: "gateway-hosted-restore",
    name: "Keep the sandboxes, whose runners check only the epoch, and write T's epoch + 1 as the restored epoch (no store writes or model requests in scope)",
    expectedRules: ["OneControllerPerEpoch"],
    mutate: (spec) =>
      flip(
        spec,
        ["DestroyHolders", "RunnerChecksIncarnation", "RestoredEpochAboveLive"],
        'scenario = "epoch" /\\ egLog = {} /\\ stLog = {}',
      ),
  },
  {
    document: "gateway-hosted-restore",
    name: "Turn tokens carry the epoch but not the incarnation, the restored epoch is T's + 1, and the destroy follows the copy (the egress reads the live lease row, so only the token check is left)",
    expectedRules: ["NoZombieEgress"],
    mutate: (spec) =>
      flip(
        replaceOnce(
          spec,
          "\n  /\\ te >= eEp\n",
          "\n  /\\ <<eInc, eEp>> = <<lease.inc, lease.epoch>> /\\ te >= eEp\n",
        ),
        ["IncarnationInToken", "RestoredEpochAboveLive", "DestroyBeforeCopy"],
        'scenario = "egress"',
      ),
  },
  {
    document: "gateway-hosted-restore",
    name: "Destroy after the copy, with the egress term cached",
    expectedRules: ["NoZombieEgress"],
    mutate: (spec) => flip(spec, ["DestroyBeforeCopy"], 'scenario = "egress"'),
  },
  {
    document: "gateway-hosted-restore",
    name: "Witness: the egress forwards the restored leader's request after it refreshed its term",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nWitness == TRUE", "\nWitness == NoNewForward"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "egress"',
      ),
  },
  {
    document: "gateway-hosted-restore",
    name: "Ledger in the restored database",
    expectedRules: ["LedgerKeepsSpend"],
    mutate: (spec) => flip(spec, ["LedgerOwnScope"], 'scenario = "data"'),
  },
  {
    document: "gateway-hosted-restore",
    name: "Keep browser sessions across the restore",
    expectedRules: ["NoRevokedSession"],
    mutate: (spec) => flip(spec, ["RevokeSessionsOnRestore"], 'scenario = "data"'),
  },
  {
    document: "gateway-hosted-restore",
    name: "Admit before the directory feed caught up",
    expectedRules: ["NoRemovedMember"],
    mutate: (spec) => flip(spec, ["AdmitAfterCatchUp"], 'scenario = "data"'),
  },
  {
    document: "gateway-hosted-restore",
    name: "Collect blobs before the restore window closes",
    expectedRules: ["BlobsResolve"],
    mutate: (spec) => flip(spec, ["GcGraceCoversWindow"], 'scenario = "data"'),
  },
  {
    document: "gateway-hosted-restore",
    name: "Finding: a zombie commands the old sandbox, then the restored leader commands the new one",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nWitness == TRUE", "\nWitness == NoZombieThenNew"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "epoch"',
      ),
  },
  {
    document: "gateway-hosted-restore",
    name: "Name sandbox keys by generation only: the restored record's counter asks for a destroyed key",
    expectedRules: ["NoRetiredKeyAsked"],
    mutate: (spec) => flip(spec, ["KeyHasIncarnation"], 'scenario = "keys"'),
  },
  {
    document: "gateway-hosted-restore",
    name: "Witness: a sandbox wakes after the restore",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nWitness == TRUE", "\nWitness == NoWakeAfterRestore"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "keys"',
      ),
  },
  {
    document: "gateway-hosted-restore",
    name: "Write T's epoch + 1 as the restored epoch: a zombie above it passes the copied fences",
    expectedRules: ["NoZombieAfterCutover", "OneControllerPerEpoch"],
    mutate: (spec) => flip(spec, ["RestoredEpochAboveLive"], 'scenario = "epoch"'),
  },
  {
    document: "gateway-hosted-restore",
    name: "Key u_<D> rows by ids the restore issues again, with no incarnation",
    expectedRules: ["NoStaleRowApplies"],
    mutate: (spec) => flip(spec, ["LedgerKeyHasIncarnation"], 'scenario = "ledger"'),
  },
  {
    document: "gateway-hosted-restore",
    name: "Key revocations by (turn, run epoch) only, after a restore that writes T's epoch + 1 (a local BackupRestore)",
    expectedRules: ["NoStaleRowApplies"],
    mutate: (spec) =>
      flip(
        spec,
        ["LedgerKeyHasIncarnation", "RestoredEpochAboveLive"],
        'scenario = "ledger" /\\ \\A r \\in rows : r.key[1] = "revocation"',
      ),
  },
  {
    document: "gateway-hosted-restore",
    name: "Witness: a revocation written after the restore refuses the successor",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nWitness == TRUE", "\nWitness == NoRefusalAfterRestore"),
        "\nControlScope == TRUE",
        '\nControlScope == scenario = "ledger"',
      ),
  },
]
