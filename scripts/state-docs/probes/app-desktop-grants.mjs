const document = "host-app-desktop-grants"

export const probes = [
  {
    document,
    name: "Keep an app's notices live after notifications are turned off",
    expectedRules: ["NoticesOnlyWhenGranted"],
    mutate: (spec) =>
      spec.replace(
        "/\\ owned' = owned \\ gone /\\ up' = up \\ gone\n              /\\ live' = {}",
        "/\\ owned' = owned \\ gone /\\ up' = up \\ gone\n              /\\ live' = live \\ gone",
      ),
  },
  {
    document,
    name: "Forget a notice the system would not take back on a revoke",
    expectedRules: ["UpIsOwnedWhileRunning"],
    mutate: (spec) =>
      spec.replace(
        "/\\ owned' = owned \\ gone /\\ up' = up \\ gone\n              /\\ live' = {}",
        "/\\ owned' = owned \\ live /\\ up' = up \\ gone\n              /\\ live' = {}",
      ),
  },
  {
    document,
    name: "Keep the tray item after the tray is turned off",
    expectedRules: ["TrayOnlyWhenGranted"],
    mutate: (spec) =>
      spec.replace('tray\' = (tray /\\ "tray" \\in written)', "tray' = tray"),
  },
  {
    document,
    name: "Post a notice the app was never granted",
    expectedRules: ["NoticesOnlyWhenGranted"],
    mutate: (spec) =>
      spec.replace(
        'PostAllowed(t) == "notifications" \\in applied',
        "PostAllowed(t) == TRUE",
      ),
  },
  {
    document,
    name: "Post past the most notices an app may have up",
    expectedRules: ["WithinLimits"],
    mutate: (spec) =>
      spec.replace("IF t \\in owned \\/ Cardinality(owned) < MaxShown", "IF TRUE"),
  },
  {
    document,
    name: "Leave notices a revoke could not take back out of the limit",
    expectedRules: ["WithinLimits"],
    mutate: (spec) =>
      spec.replace(
        "IF t \\in owned \\/ Cardinality(owned) < MaxShown",
        "IF t \\in owned \\/ Cardinality(live) < MaxShown",
      ),
  },
  {
    document,
    name: "Make room in the list but leave the oldest notice up",
    expectedRules: ["UpIsOwnedWhileRunning"],
    mutate: (spec) =>
      spec.replace("/\\ up' = (up \\ {e}) \\cup {t}", "/\\ up' = up \\cup {t}"),
  },
  {
    document,
    name: "Route a late click for a notice that was taken back",
    expectedRules: ["NoMisroute"],
    mutate: (spec) =>
      spec.replace(
        'NoticeLive(t) == t \\in live /\\ "notifications" \\in applied',
        "NoticeLive(t) == TRUE",
      ),
  },
  {
    document,
    name: "Route a click for a notice a revoke left up",
    expectedRules: ["NoMisroute"],
    mutate: (spec) =>
      spec.replace(
        'NoticeLive(t) == t \\in live /\\ "notifications" \\in applied',
        "NoticeLive(t) == t \\in owned",
      ),
  },
  {
    document,
    name: "Route a tray pick after the tray was turned off",
    expectedRules: ["NoMisroute"],
    mutate: (spec) =>
      spec.replace(
        'TrayLive == tray /\\ trayClick = "current" /\\ "tray" \\in applied',
        "TrayLive == TRUE",
      ),
  },
  {
    document,
    name: "Leave without taking the notices back",
    expectedRules: ["NothingAfterLeaving"],
    mutate: (spec) =>
      spec.replace(
        "/\\ up' = kept /\\ keptOnQuit' = (kept # {})",
        "/\\ up' = up /\\ keptOnQuit' = FALSE",
      ),
  },
  {
    document,
    name: "Remove the launcher while the app still runs",
    expectedRules: ["UninstallLeavesNothing"],
    mutate: (spec) =>
      spec.replace(
        '/\\ placed /\\ host \\in {"none", "stopped", "crashed"}\n  /\\ placed\' = FALSE',
        "/\\ placed\n  /\\ placed' = FALSE",
      ),
  },
]
