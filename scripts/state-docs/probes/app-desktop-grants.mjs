const document = "host-app-desktop-grants"

export const probes = [
  {
    document,
    name: "Keep an app's notices up after notifications are turned off",
    expectedRules: ["NoticesOnlyWhenGranted"],
    mutate: (spec) =>
      spec.replace(
        "ELSE /\\ shown' = {} /\\ up' = up \\ shown",
        "ELSE UNCHANGED <<shown, up>>",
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
        'PostAllowed(t) ==\n  /\\ "notifications" \\in applied\n',
        "PostAllowed(t) ==\n",
      ),
  },
  {
    document,
    name: "Post past the most notices an app may have up",
    expectedRules: ["WithinLimits"],
    mutate: (spec) => spec.replace("\\/ Cardinality(shown) < MaxShown", "\\/ TRUE"),
  },
  {
    document,
    name: "Route a late click for a notice that was taken back",
    expectedRules: ["NoMisroute"],
    mutate: (spec) =>
      spec.replace(
        'NoticeLive(t) == t \\in shown /\\ "notifications" \\in applied',
        "NoticeLive(t) == TRUE",
      ),
  },
  {
    document,
    name: "Route a tray pick after the tray was turned off",
    expectedRules: ["NoMisroute"],
    mutate: (spec) =>
      spec.replace(
        'TrayLive(g) == tray /\\ g = trayGen /\\ "tray" \\in applied',
        "TrayLive(g) == TRUE",
      ),
  },
  {
    document,
    name: "Leave without taking the notices back",
    expectedRules: ["NothingAfterLeaving"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ host' = \"leaving\"\n  /\\ shown' = {} /\\ up' = up \\ shown /\\ tray' = FALSE",
        "  /\\ host' = \"leaving\"\n  /\\ shown' = {} /\\ up' = up /\\ tray' = FALSE",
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
