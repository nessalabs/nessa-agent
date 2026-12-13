const page = "desktop-workspace-chat-image-view"

export const probes = [
  {
    document: page,
    name: "The view does not name its URL",
    expectedRules: ["ViewedLive"],
    mutate: (spec) =>
      spec.replace(
        "ViewNames(v) == IF v \\in Urls THEN {v} ELSE {}",
        "ViewNames(v) == {}",
      ),
  },
  {
    document: page,
    name: "Open a URL from a stale tile without checking it is named",
    expectedRules: ["ViewedLive", "NamedLive"],
    mutate: (spec) =>
      spec.replace(
        "/\\ IF u \\in Named(composer, outbox, view)",
        "/\\ IF TRUE",
      ),
  },
  {
    document: page,
    name: "Revoke nothing when the view closes",
    expectedRules: ["NothingKept"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ view # None\n  /\\ Change(composer, outbox, None)",
        "  /\\ view # None\n  /\\ composer' = composer /\\ outbox' = outbox /\\ view' = None\n  /\\ UNCHANGED revoked",
      ),
  },
]
