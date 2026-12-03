function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique demo-run action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

export const probes = [
  {
    document: "tooling-demo-run",
    name: "Serve before every chat is seeded",
    expectedRules: ["LinkOnlyWhenWhole", "ServingIsWhole"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        'Serve == phase = "seeding" /\\ seeded = Chats /\\',
        'Serve == phase = "seeding" /\\',
      ),
  },
  {
    document: "tooling-demo-run",
    name: "An interrupt while seeding exits without stopping the gateway",
    expectedRules: ["StoppedLeavesNothing"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        'Interrupt == phase \\in {"starting", "seeding", "serving"} /\\ phase\' = "stopping"',
        'Interrupt == phase \\in {"starting", "seeding", "serving"} /\\ phase\' = "stopped"',
      ),
  },
  {
    document: "tooling-demo-run",
    name: "Stopping keeps the temporary folder",
    expectedRules: ["StoppedLeavesNothing"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "Stop == phase = \"stopping\" /\\ gateway' = FALSE /\\ folder' = FALSE /\\",
        "Stop == phase = \"stopping\" /\\ gateway' = FALSE /\\ folder' = folder /\\",
      ),
  },
]
