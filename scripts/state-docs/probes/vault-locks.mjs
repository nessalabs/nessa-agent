const document = "vault-locks"

export const probes = [
  {
    document,
    name: "Write a short password without the computer key",
    expectedRules: ["ShortNeedsTheComputer"],
    mutate: (spec) => spec.replace("/\\ bound' = held /\\", "/\\ bound' = None /\\"),
  },
  {
    document,
    name: "Take a short password before a code is confirmed",
    expectedRules: ["ShortHasARecoveryCode"],
    mutate: (spec) => spec.replace('  /\\ l = "short" => HasCode\n', ""),
  },
  {
    document,
    name: "Lock the vault with a code nobody typed back",
    expectedRules: ["OnlyASeenCodeOpens"],
    mutate: (spec) =>
      spec.replace('IF lock = "nofile" /\\ Confirmed\n', 'IF lock = "nofile"\n'),
  },
  {
    document,
    name: "Trust the key store's save without reading it back",
    expectedRules: ["ComputerKeyIsKept"],
    mutate: (spec) =>
      spec.replace('/\\ step = "saved" /\\ stored = held', '/\\ step = "saved"'),
  },
  {
    document,
    name: "Replace a saved computer key",
    expectedRules: ["ComputerKeyIsKept"],
    mutate: (spec) =>
      spec.replace('/\\ step = "read" /\\ stored = None', '/\\ step = "read"'),
  },
  {
    document,
    name: "Keep the data key when a new code is confirmed",
    expectedRules: ["OldCopiesStayOld"],
    mutate: (spec) =>
      spec.replace(
        "/\\ sealedTo' = code /\\ Rewrite(TRUE)",
        "/\\ sealedTo' = code /\\ Rewrite(FALSE)",
      ),
  },
  {
    document,
    name: "Keep the data key when the password is changed",
    expectedRules: ["OldCopiesStayOld"],
    mutate: (spec) =>
      spec.replace("bound' = held /\\ Rewrite(TRUE)", "bound' = held /\\ Rewrite(FALSE)"),
  },
]
