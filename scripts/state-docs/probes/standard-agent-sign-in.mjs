export const probes = [
  {
    document: "gateway-standard-agent-sign-in",
    name: "Read a kept signed-in answer for whatever launch it ran",
    expectedRules: ["ReadyMeansProbedSignedIn"],
    mutate: (spec) =>
      spec.replace(
        `Ready == kept.has /\\ kept.launch = launch /\\ kept.answer = "in"`,
        `Ready == kept.has /\\ kept.answer = "in"`,
      ),
  },
  {
    document: "gateway-standard-agent-sign-in",
    name: "Let an ask join the probe already running",
    expectedRules: ["RecheckSettlesFresh"],
    mutate: (spec) =>
      spec.replace("      THEN /\\ owed' = TRUE", "      THEN /\\ owed' = owed"),
  },
  {
    document: "gateway-standard-agent-sign-in",
    name: "Let the route start a probe when none is running",
    expectedRules: ["RouteNeverProbes"],
    mutate: (spec) =>
      spec.replace(
        `RouteRead ==
    /\\ UNCHANGED vars`,
        `RouteRead ==
    /\\ ~run.on
    /\\ routeStarts = 0 /\\ asks = 0 /\\ worldAt = 0 /\\ launch = 0 /\\ ~kept.has
    /\\ run' = Starting
    /\\ routeStarts' = 1
    /\\ UNCHANGED <<launch, signedIn, worldAt, owed, kept, askedAt, seenIn, asks, readsAt>>`,
      ),
  },
  {
    document: "gateway-standard-agent-sign-in",
    name: "Start a second probe beside the running one",
    expectedRules: ["AtMostOneProbe"],
    mutate: (spec) =>
      spec.replace(
        `      ELSE /\\ run' = NoRun
           /\\ UNCHANGED owed`,
        `      ELSE /\\ run' = NoRun
           /\\ owed' = run.on`,
      ),
  },
  {
    document: "gateway-standard-agent-sign-in",
    name: "Let a status read ask again after an answer for the launch",
    expectedRules: ["ReadsAskOncePerLaunch"],
    mutate: (spec) =>
      spec.replace(
        `    /\\ ~run.on
    /\\ ~AnsweredForLaunch`,
        `    /\\ ~run.on`,
      ),
  },
]
