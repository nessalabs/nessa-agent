const document = "desktop-outside-app-keys"

export const probes = [
  {
    document,
    name: "Show an issue answer from a dialog closed since",
    expectedRules: ["ShowingIsThisRequest"],
    mutate: (spec) =>
      spec.replace(
        'IF dialog.phase = "issuing" /\\ dialog.version = a.version',
        'IF dialog.phase = "issuing"',
      ),
  },
  {
    document,
    name: "Send the secret again on a retried issue",
    expectedRules: ["SecretLeavesOnce"],
    mutate: (spec) =>
      spec.replace(
        "     ELSE /\\ k = madeBy[r]\n          /\\ answers' = answers \\cup\n               {[version |-> dialog.version, key |-> k, secret |-> FALSE]}\n          /\\ UNCHANGED <<key, madeBy, secretOut>>",
        "     ELSE /\\ k = madeBy[r]\n          /\\ answers' = answers \\cup\n               {[version |-> dialog.version, key |-> k, secret |-> TRUE]}\n          /\\ secretOut' = [secretOut EXCEPT ![k] = @ + 1]\n          /\\ UNCHANGED <<key, madeBy>>",
      ),
  },
  {
    document,
    name: "Keep a session open after its key is revoked",
    expectedRules: ["RevokedHasNoSession"],
    mutate: (spec) =>
      spec.replace("/\\ sessions' = sessions \\ {k}", "/\\ sessions' = sessions"),
  },
  {
    document,
    name: "Take a connect answer meant for an older connect",
    expectedRules: ["ConnectedIsCurrent"],
    mutate: (spec) =>
      spec.replace(
        '/\\ app.phase = "connecting" /\\ app.version = h.version\n',
        '/\\ app.phase = "connecting"\n',
      ),
  },
  {
    document,
    name: "Keep the program running on a revoked key",
    expectedRules: ["ConnectedIsCurrent"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ app\' = IF app.key = k /\\ app.phase \\in {"connecting", "connected"}\n            THEN [app EXCEPT !.phase = "stopped", !.handle = 0]\n            ELSE app\n',
        "  /\\ UNCHANGED app\n",
      ),
  },
  {
    document,
    name: "Connect again after a revoke stopped the program",
    expectedRules: ["StoppedStays"],
    mutate: (spec) =>
      spec.replace(
        '/\\ app.phase = "standalone" /\\ app.version < MaxVersion',
        '/\\ app.phase \\in {"standalone", "stopped"} /\\ app.version < MaxVersion',
      ),
  },
  {
    document,
    name: "Read through a session the program no longer holds",
    expectedRules: ["NoStaleRead"],
    mutate: (spec) =>
      spec.replace(
        'Read ==\n  /\\ app.phase = "connected"',
        'Read ==\n  /\\ app.phase # "standalone"',
      ),
  },
]
