export const probes = [
  {
    document: "gateway-agent-readiness-cache",
    name: "Let the route start a probe when none is running",
    expectedRules: ["RouteNeverProbes"],
    mutate: (spec) =>
      spec.replace(
        `    /\\ route' = [state |-> "waiting", want |-> refreshAt, ans |-> 0]
    /\\ UNCHANGED <<machine, cached, probe, owed, refreshAt, ownerAt, routeStarts, refreshes>>`,
        `    /\\ route' = [state |-> "waiting", want |-> refreshAt, ans |-> 0]
    /\\ probe' = IF probe.on THEN probe ELSE Started
    /\\ routeStarts' = IF probe.on THEN routeStarts ELSE 1
    /\\ UNCHANGED <<machine, cached, owed, refreshAt, ownerAt, refreshes>>`,
      ),
  },
  {
    document: "gateway-agent-readiness-cache",
    name: "Let a refresh join the probe already running",
    expectedRules: ["RefreshSettlesFresh"],
    mutate: (spec) =>
      spec.replace("         THEN /\\ owed' = TRUE", "         THEN /\\ owed' = owed"),
  },
  {
    document: "gateway-agent-readiness-cache",
    name: "Let the route answer while a probe is running",
    expectedRules: ["RouteAnswersFresh"],
    mutate: (spec) =>
      spec.replace(
        `    /\\ route.state = "waiting"
    /\\ Settled`,
        `    /\\ route.state = "waiting"
    /\\ TRUE`,
      ),
  },
  {
    document: "gateway-agent-readiness-cache",
    name: "Keep the old answer when a probe comes apart",
    expectedRules: ["RefreshSettlesFresh"],
    mutate: (spec) =>
      spec
        .replace("    /\\ cached' = [has |-> FALSE, saw |-> 0]\n", "")
        .replace(
          "    /\\ UNCHANGED <<machine, refreshAt, ownerAt, route, routeStarts, refreshes, routes>>\n\nRouteAsk",
          "    /\\ UNCHANGED <<machine, cached, refreshAt, ownerAt, route, routeStarts, refreshes, routes>>\n\nRouteAsk",
        ),
  },
  {
    document: "gateway-agent-readiness-cache",
    name: "Let sign-in evidence change without refreshing what is kept",
    expectedRules: ["OwnerChangesFollowed"],
    mutate: (spec) =>
      spec.replace(
        `    /\\ ownerAt' = machine + 1
    /\\ StartOrOwe
    /\\ UNCHANGED <<cached, refreshAt, route, routeStarts, refreshes, routes>>`,
        `    /\\ ownerAt' = machine + 1
    /\\ UNCHANGED <<cached, probe, owed, refreshAt, route, routeStarts, refreshes, routes>>`,
      ),
  },
]
