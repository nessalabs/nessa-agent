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
    name: "A second Ctrl-C while stopping exits at once",
    expectedRules: ["StoppedLeavesNothing"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        'RepeatInterrupt == phase = "stopping" /\\ asked\' = TRUE /\\ phase\' = "stopping"',
        'RepeatInterrupt == phase = "stopping" /\\ asked\' = TRUE /\\ phase\' = "stopped"',
      ),
  },
  {
    document: "tooling-demo-run",
    name: "A Ctrl-C while starting is forgotten once the gateway is up",
    expectedRules: ["AskedNeverRuns"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        'phase\' = (IF asked THEN "stopping" ELSE "seeding")',
        'phase\' = "seeding"',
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
