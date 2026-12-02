const keys = "desktop-outside-app-keys"
const link = "client-outside-app-link"

export const probes = [
  {
    document: keys,
    name: "Show an issue answer from a dialog closed since",
    expectedRules: ["ShowingIsThisRequest"],
    mutate: (spec) =>
      spec.replace(
        'IF dialog.phase = "issuing" /\\ dialog.version = a.version',
        'IF dialog.phase = "issuing"',
      ),
  },
  {
    document: keys,
    name: "Send the secret again on a retried issue",
    expectedRules: ["SecretLeavesOnce"],
    mutate: (spec) =>
      spec.replace(
        "     ELSE /\\ answers' = answers \\cup\n               {[version |-> dialog.version, key |-> madeBy[r], secret |-> FALSE]}\n          /\\ UNCHANGED <<key, madeBy, secretOut>>",
        "     ELSE /\\ answers' = answers \\cup\n               {[version |-> dialog.version, key |-> madeBy[r], secret |-> TRUE]}\n          /\\ secretOut' = [secretOut EXCEPT ![madeBy[r]] = 2]\n          /\\ UNCHANGED <<key, madeBy>>",
      ),
  },
  {
    document: link,
    name: "Keep a session open after its key is revoked",
    expectedRules: ["RevokedHasNoSession"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ key' = \"revoked\"\n  /\\ session' = FALSE",
        '  /\\ key\' = "revoked"\n  /\\ UNCHANGED session',
      ),
  },
  {
    document: link,
    name: "Take a connect answer meant for an older connect",
    expectedRules: ["ConnectedIsCurrent"],
    mutate: (spec) =>
      spec.replace(
        'IF key = "active" /\\ app.phase = "connecting" /\\ app.version = h',
        'IF key = "active" /\\ app.phase = "connecting"',
      ),
  },
  {
    document: link,
    name: "Keep the program running on a revoked key",
    expectedRules: ["ConnectedIsCurrent"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ app\' = IF app.phase \\in {"connecting", "connected"}\n            THEN [app EXCEPT !.phase = "stopped", !.handle = 0]\n            ELSE app\n',
        "  /\\ UNCHANGED app\n",
      ),
  },
  {
    document: link,
    name: "Connect again after a revoke stopped the program",
    expectedRules: ["StoppedStays"],
    mutate: (spec) =>
      spec.replace(
        'Connect ==\n  /\\ app.phase = "standalone"',
        'Connect ==\n  /\\ app.phase \\in {"standalone", "stopped"}',
      ),
  },
  {
    document: link,
    name: "Read through a session the program no longer holds",
    expectedRules: ["NoStaleRead"],
    mutate: (spec) =>
      spec.replace(
        'Read ==\n  /\\ app.phase = "connected"',
        'Read ==\n  /\\ app.phase # "standalone"',
      ),
  },
]
