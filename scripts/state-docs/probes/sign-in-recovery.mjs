const document = "sdk-sign-in-recovery"

export const probes = [
  {
    document,
    name: "Read Claude's expired login as a generic provider failure",
    expectedRules: ["ClassIsTruth"],
    mutate: (spec) =>
      spec.replace(
        `  ELSE IF w = "claude" /\\ f.code = "internal" /\\ f.field = "claudeAuth" THEN "auth"\n`,
        ``,
      ),
  },
  {
    document,
    name: "Resume a turn refused for sign-in",
    expectedRules: ["SignInShownOnce"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ phase = "failed" /\\ class = "owed" /\\ attempts <= MaxResumes /\\ ~sent`,
        `  /\\ phase = "failed" /\\ attempts <= MaxResumes /\\ ~sent`,
      ),
  },
  {
    document,
    name: "Treat Codex's retrying unauthorized as final",
    expectedRules: ["ClassIsTruth"],
    mutate: (spec) =>
      spec.replace(
        `  ELSE IF w = "codex" /\\ f.code = "internal" /\\ f.field = "codexUnauthorized" THEN "auth"`,
        `  ELSE IF w = "codex" /\\ f.code = "internal" /\\ f.field \\in {"codexUnauthorized", "codexUnauthorizedRetrying"} THEN "auth"`,
      ),
  },
  {
    document,
    name: "Let a profile without a wire read Claude's field",
    expectedRules: ["ClassIsTruth"],
    mutate: (spec) =>
      spec.replace(
        `  ELSE IF w = "claude" /\\ f.code = "internal" /\\ f.field = "claudeAuth" THEN "auth"`,
        `  ELSE IF w \\in {"claude", "none"} /\\ f.code = "internal" /\\ f.field = "claudeAuth" THEN "auth"`,
      ),
  },
  {
    document,
    name: "Retire the card when sign-in opens",
    expectedRules: ["SignInKeepsCard"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ signedIn' = TRUE\n  /\\ UNCHANGED <<wire, attempts, phase, frame, class, authShown, sent, retired>>`,
        `  /\\ signedIn' = TRUE /\\ retired' = TRUE\n  /\\ UNCHANGED <<wire, attempts, phase, frame, class, authShown, sent>>`,
      ),
  },
]
