const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const witness = (claim) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

export const probes = [
  {
    document: "gateway-leader-relay",
    name: "The relay target answers without checking that it leads at the expected epoch",
    expectedRules: ["OnlyLeadersServe", "RelayedAtRouteEpoch"],
    mutate: (spec) =>
      replaceOnce(spec, "\nAcceptCheck == TRUE", "\nAcceptCheck == FALSE"),
  },
  {
    document: "gateway-leader-relay",
    name: "Any replica that believes it leads may publish the route",
    expectedRules: ["RouteMonotone"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nPublishFenced == TRUE", "\nPublishFenced == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == conn["c1"].st = "idle"',
      ),
  },
  {
    document: "gateway-leader-relay",
    name: "A replica that loses the lease tells its clients 4010",
    expectedRules: ["Only4010OnDrain"],
    mutate: (spec) => replaceOnce(spec, "\nHintOnLoss == FALSE", "\nHintOnLoss == TRUE"),
  },
  {
    document: "gateway-leader-relay",
    name: "Witness: a relayed request is answered",
    expectedRules: ["Witness"],
    mutate: witness("NoRelayedServe"),
  },
  {
    document: "gateway-leader-relay",
    name: "Witness: a relay target refuses a socket whose route went stale",
    expectedRules: ["Witness"],
    mutate: witness("NoRefusal"),
  },
  {
    document: "gateway-leader-relay",
    name: "Witness: a leader drains with a socket open",
    expectedRules: ["Witness"],
    mutate: witness("NoDrain"),
  },
]
