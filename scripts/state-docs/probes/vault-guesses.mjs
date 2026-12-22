const document = "vault-guesses"

export const probes = [
  {
    document,
    name: "Count a try only once it is judged",
    expectedRules: ["EveryWrongTryIsCounted"],
    mutate: (spec) =>
      spec
        .replace(
          "  /\\ saved' = Up1(saved)\n  /\\ trying' = guess",
          "  /\\ trying' = guess",
        )
        .replace("<<waiting, up, wrongs, owed>>", "<<saved, waiting, up, wrongs, owed>>")
        .replace(
          "  /\\ waiting' = Due(saved)\n  /\\ owed' = Due(Up1(wrongs))",
          "  /\\ saved' = Up1(saved)\n  /\\ waiting' = Due(Up1(saved))\n  /\\ owed' = Due(Up1(wrongs))",
        )
        .replace(
          "  /\\ UNCHANGED <<asking, saved, before, up>>\n\nRight ==",
          "  /\\ UNCHANGED <<asking, before, up>>\n\nRight ==",
        ),
  },
  {
    document,
    name: "Start again without the wait",
    expectedRules: ["NoTryBeforeTheWaitEnds"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ up' = TRUE\n  /\\ waiting' = Due(saved)",
        "  /\\ up' = TRUE\n  /\\ waiting' = FALSE",
      ),
  },
  {
    document,
    name: "Take a password while waiting",
    expectedRules: ["NoTryBeforeTheWaitEnds"],
    mutate: (spec) => spec.replace('trying = "none" /\\ ~waiting', 'trying = "none"'),
  },
  {
    document,
    name: "Make the recovery code wait too",
    expectedRules: ["RecoveryNeverWaits"],
    mutate: (spec) =>
      spec.replace(
        'RecoveryCode ==\n  /\\ up /\\ trying = "none"',
        'RecoveryCode ==\n  /\\ up /\\ trying = "none" /\\ ~waiting',
      ),
  },
  {
    document,
    name: "Hold the recovery code up while the key store is asked",
    expectedRules: ["RecoveryNeverWaits"],
    mutate: (spec) =>
      spec.replace(
        'RecoveryCode ==\n  /\\ up /\\ trying = "none"',
        'RecoveryCode ==\n  /\\ up /\\ trying = "none" /\\ ~asking',
      ),
  },
  {
    document,
    name: "Forget wrong tries for a recovery code nobody checked",
    expectedRules: ["EveryWrongTryIsCounted"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ UNCHANGED vars\n",
        "  /\\ saved' = 0\n  /\\ UNCHANGED <<asking, before, trying, waiting, up, wrongs, owed>>\n",
      ),
  },
]
