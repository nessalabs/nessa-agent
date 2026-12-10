const document = "desktop-workspace-catalog-follow"

export const probes = [
  {
    document,
    name: "Take a frame from a subscription that has ended",
    expectedRules: ["Converges"],
    mutate: (spec) => spec.replace("Current(f) == f.t = token", "Current(f) == TRUE"),
  },
  {
    document,
    name: "Take a one-time read answered before a pushed listing",
    expectedRules: ["Converges"],
    mutate: (spec) =>
      spec.replace("IF read.fresh /\\ NotOlder(read)", "IF NotOlder(read)"),
  },
  {
    document,
    name: "Take an older snapshot of the same process start",
    expectedRules: ["NeverBackward"],
    mutate: (spec) => spec.replace("  \\/ f.s >= held.s", "  \\/ TRUE"),
  },
  {
    document,
    name: "Order a restarted gateway's listing by snapshot alone",
    expectedRules: ["Converges"],
    mutate: (spec) => spec.replace("  \\/ f.e # held.e", "  \\/ FALSE"),
  },
  {
    document,
    name: "Show another gateway's models in a chat's composer",
    expectedRules: ["PickerFollowsChatGateway"],
    mutate: (spec) => spec.replace("Shown == held", "Shown == Other"),
  },
]
