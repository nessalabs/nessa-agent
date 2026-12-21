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
    name: "Uninstall without waiting for an act in flight",
    expectedRules: ["AppActsOnlyInItsProject"],
    mutate: (spec) =>
      spec.replace(
        "    /\\ live /\\ acting = 0\n    /\\ live' = FALSE",
        "    /\\ live\n    /\\ live' = FALSE",
      ),
  },
  {
    document,
    name: "An app acts on a chat it was not made for",
    expectedRules: ["AppActsOnlyInItsProject"],
    mutate: (spec) =>
      spec
        .replace("MadeForThisInstall(c) == c = inst", "MadeForThisInstall(c) == TRUE")
        .replace(
          "/\\ live' = FALSE /\\ chats' = chats \\ {inst}",
          "/\\ live' = FALSE /\\ chats' = chats",
        ),
  },
]
