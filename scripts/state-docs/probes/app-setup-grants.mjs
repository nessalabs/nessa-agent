const document = "gateway-app-setup-grants"

export const probes = [
  {
    document,
    name: "Load a page before setup is live",
    expectedRules: ["SetupNeverHalfMade"],
    mutate: (spec) =>
      spec.replace(
        '/\\ Live /\\ ~ended /\\ running = "none" /\\ disk = approved',
        '/\\ ~ended /\\ running = "none" /\\ disk = approved',
      ),
  },
  {
    document,
    name: "Load whatever bytes are on disk",
    expectedRules: ["ApprovedBytesOnly"],
    mutate: (spec) =>
      spec.replace(
        '/\\ Live /\\ ~ended /\\ running = "none" /\\ disk = approved',
        '/\\ Live /\\ ~ended /\\ running = "none"',
      ),
  },
  {
    document,
    name: "Admit a call sent with an older credential",
    expectedRules: ["AdmittedUnderCurrentGrant"],
    mutate: (spec) =>
      spec.replace(
        '/\\ pc = "sent" /\\ ~holder /\\ ~ended /\\ granted /\\ sentGen = gen',
        '/\\ pc = "sent" /\\ ~holder /\\ ~ended /\\ granted',
      ),
  },
  {
    document,
    name: "Admit a call the current grant does not allow",
    expectedRules: ["AdmittedUnderCurrentGrant"],
    mutate: (spec) =>
      spec.replace(
        '/\\ pc = "sent" /\\ ~holder /\\ ~ended /\\ granted /\\ sentGen = gen',
        '/\\ pc = "sent" /\\ ~holder /\\ ~ended /\\ sentGen = gen',
      ),
  },
  {
    document,
    name: "Change a permission without taking the gate",
    expectedRules: ["AdmittedUnderCurrentGrant"],
    mutate: (spec) =>
      spec.replace(
        "/\\ Live /\\ ~ended /\\ ~holder /\\ gen < MaxGen\n    /\\ granted'",
        "/\\ Live /\\ ~ended /\\ gen < MaxGen\n    /\\ granted'",
      ),
  },
  {
    document,
    name: "A retried setup makes the project again",
    expectedRules: ["OneProject"],
    mutate: (spec) =>
      spec.replace(
        "/\\ projects' = IF step = StepProject /\\ projects = 0 THEN 1 ELSE projects",
        "/\\ projects' = IF step = StepProject /\\ projects < 2 THEN projects + 1 ELSE projects",
      ),
  },
  {
    document,
    name: "Go live without making the project",
    expectedRules: ["LiveHasItsPlace"],
    mutate: (spec) =>
      spec.replace(
        "/\\ projects' = IF step + 1 = StepProject /\\ projects = 0 THEN 1 ELSE projects",
        "/\\ projects' = projects",
      ),
  },
  {
    document,
    name: "Install a version the team never approved on its check",
    expectedRules: ["LocalUpdateAskedPerson"],
    mutate: (spec) =>
      spec.replace(
        '/\\ byPerson \\/ (pendTrust \\in {"nessa", "team"} /\\ ~pendWide)',
        '/\\ byPerson \\/ (trust \\in {"nessa", "team"} /\\ ~pendWide)',
      ),
  },
  {
    document,
    name: "Install a version asking for more permissions on its check",
    expectedRules: ["NoSilentWidening"],
    mutate: (spec) =>
      spec.replace(
        '/\\ byPerson \\/ (pendTrust \\in {"nessa", "team"} /\\ ~pendWide)',
        '/\\ byPerson \\/ pendTrust \\in {"nessa", "team"}',
      ),
  },
  {
    document,
    name: "Uninstall leaves the project",
    expectedRules: ["UninstallLeavesNothing"],
    mutate: (spec) =>
      spec
        .replace(
          "/\\ ended' = TRUE /\\ running' = \"none\" /\\ projects' = 0 /\\ convs' = 0\n    /\\ pending' = \"none\"",
          "/\\ ended' = TRUE /\\ running' = \"none\" /\\ convs' = 0\n    /\\ pending' = \"none\"",
        )
        .replace(
          "/\\ UNCHANGED <<step, gen, granted, trust, approved, disk, pendWide, pendTrust, pc, sentGen, admGen, holder, lastBy, lastWide, lastTrust>>\n\n\\* The team blocks",
          "/\\ UNCHANGED <<step, gen, granted, trust, approved, disk, pendWide, pendTrust, pc, sentGen, admGen, holder, projects, lastBy, lastWide, lastTrust>>\n\n\\* The team blocks",
        ),
  },
  {
    document,
    name: "A team block leaves the app running",
    expectedRules: ["BlockedLeavesNothing"],
    mutate: (spec) =>
      spec
        .replace(
          '/\\ trust\' = "blocked" /\\ ended\' = TRUE /\\ running\' = "none"',
          "/\\ trust' = \"blocked\" /\\ ended' = TRUE",
        )
        .replace(
          "/\\ UNCHANGED <<step, gen, granted, approved, disk, pendWide, pendTrust, pc, sentGen, admGen, holder, lastBy, lastWide, lastTrust>>",
          "/\\ UNCHANGED <<step, gen, granted, approved, disk, pendWide, pendTrust, pc, sentGen, admGen, holder, lastBy, lastWide, lastTrust, running>>",
        ),
  },
]
