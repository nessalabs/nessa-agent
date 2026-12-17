const document = "sdk-private-start"

export const probes = [
  {
    document,
    name: "Log a failed login-folder link and start Kiro anyway",
    expectedRules: ["RunsOnlyLinked"],
    mutate: (spec) =>
      spec.replace("RefuseOnLinkFailure == TRUE", "RefuseOnLinkFailure == FALSE"),
  },
  {
    document,
    name: "Drop the private home when the start is refused",
    expectedRules: ["HomeAlwaysOwned"],
    mutate: (spec) =>
      spec.replace("KeepHomeOnRefusal == TRUE", "KeepHomeOnRefusal == FALSE"),
  },
  {
    document,
    name: "Spawn the command after the build refused",
    expectedRules: ["FailedStartsNothing"],
    mutate: (spec) =>
      spec.replace(
        'Spawn ==\n  /\\ phase = "finished"',
        'Spawn ==\n  /\\ phase \\in {"finished", "refused"}',
      ),
  },
  {
    document,
    name: "Report a refused link as a spawn failure",
    expectedRules: ["RefusalNamesCause"],
    mutate: (spec) =>
      spec.replace('/\\ cause\' = "login_folder"', '/\\ cause\' = "spawn"'),
  },
]
