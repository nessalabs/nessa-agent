const document = "gateway-app-project-chats"

export const probes = [
  {
    document,
    name: "Uninstall keeps the chats the app started",
    expectedRules: ["NoOrphanChats", "UninstallLeavesNoChats"],
    mutate: (spec) =>
      spec.replace(
        "/\\ live' = FALSE /\\ chats' = chats \\ {inst}",
        "/\\ live' = FALSE /\\ chats' = chats",
      ),
  },
  {
    document,
    name: "Uninstall removes every chat, not only the app's project",
    expectedRules: ["OtherProjectsKept"],
    mutate: (spec) =>
      spec.replace(
        "/\\ live' = FALSE /\\ chats' = chats \\ {inst}",
        "/\\ live' = FALSE /\\ chats' = {}",
      ),
  },
  {
    document,
    name: "Uninstall without waiting for an act in flight",
    expectedRules: ["AppActsOnlyInItsProject"],
    mutate: (spec) =>
      spec.replace(
        "    /\\ live /\\ acting = NotActing\n    /\\ live' = FALSE",
        "    /\\ live\n    /\\ live' = FALSE",
      ),
  },
  {
    document,
    name: "An app acts on a chat its project was not made for",
    expectedRules: ["AppActsOnlyInItsProject"],
    mutate: (spec) =>
      spec.replace("MadeForThisInstall(c) == c = inst", "MadeForThisInstall(c) == TRUE"),
  },
  {
    document,
    name: "Setup revives an uninstalled install",
    expectedRules: ["RetiredNeverLive"],
    mutate: (spec) =>
      spec.replace("/\\ ~live /\\ inst \\notin retired\n", "/\\ ~live\n"),
  },
]
