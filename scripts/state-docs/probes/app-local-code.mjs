const document = "host-app-local-code"

export const probes = [
  {
    document,
    name: "Start the program without asking the grant",
    expectedRules: ["ProgramOnlyWhenGranted"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ host = "page"\n  /\\ grantedFor = ran\n',
        '  /\\ host = "page"\n  /\\ ~revoking\n',
      ),
  },
  {
    document,
    name: "Let new bytes from elsewhere inherit the old grant",
    expectedRules: ["ProgramOnlyWhenGranted"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ digest' = d\n  /\\ UNCHANGED <<grantedFor, revoking,",
        "  /\\ digest' = d\n  /\\ grantedFor' = IF grantedFor = None THEN None ELSE d\n  /\\ UNCHANGED <<revoking,",
      ),
  },
  {
    document,
    name: "Hand a credential for code nobody granted",
    expectedRules: ["CredentialOnlyWhenGranted"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ ~revoking\n  /\\ grantedFor = digest\n  /\\ host = "off"\n  /\\ credFile\' = TRUE',
        '  /\\ ~revoking\n  /\\ host = "off"\n  /\\ credFile\' = TRUE',
      ),
  },
  {
    document,
    name: "Grant new bytes while the old program runs",
    expectedRules: ["ProgramOnlyWhenGranted"],
    mutate: (spec) =>
      spec.replace(
        'Grant ==\n  /\\ installed\n  /\\ ~revoking\n  /\\ host = "off"\n',
        "Grant ==\n  /\\ installed\n  /\\ ~revoking\n",
      ),
  },
  {
    document,
    name: "Uninstall while the app still runs",
    expectedRules: ["UninstallLeavesNothing"],
    mutate: (spec) =>
      spec.replace(
        'Uninstall ==\n  /\\ installed\n  /\\ host = "off"\n',
        "Uninstall ==\n  /\\ installed\n",
      ),
  },
]
