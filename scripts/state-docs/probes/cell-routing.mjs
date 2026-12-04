const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const document = "cells-cell-routing"
const scoped = (spec, from, to, scope) =>
  replaceOnce(
    replaceOnce(spec, from, to),
    "\nControlScope == TRUE",
    `\nControlScope == ${scope}`,
  )

export const probes = [
  {
    document,
    name: "The cell admits and serves on the router's word (no tenancy row check)",
    expectedRules: ["NoServeForRetiredDeployment"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nCellChecksTenancy == TRUE",
        "\nCellChecksTenancy == FALSE",
        'scenario = "tenancy"',
      ),
  },
  {
    document,
    name: "The host's deployment serves any verified credential (no audience check)",
    expectedRules: ["NoCrossTenantServe"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nCheckAudience == TRUE",
        "\nCheckAudience == FALSE",
        'scenario = "tenancy"',
      ),
  },
  {
    document,
    name: "A draining replica takes a free lease for a socket a stale router sent it",
    expectedRules: ["NoLeaseHeldByStopped"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nDrainingNeverLeads == TRUE",
        "\nDrainingNeverLeads == FALSE",
        'scenario = "drain"',
      ),
  },
  {
    document,
    name: "The router applies any feed message, not only a newer epoch",
    expectedRules: ["RouterConverges"],
    mutate: (spec) =>
      scoped(spec, "\nNewerOnly == TRUE", "\nNewerOnly == FALSE", 'scenario = "drain"'),
  },
  {
    document,
    name: "Witness: a stale router sends a socket to a draining replica, which relays it",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      replaceOnce(spec, "\nWitness == TRUE", "\nWitness == NoServeOnDrainingRelay"),
  },
  {
    document,
    name: "Witness: a newly placed org is served",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      replaceOnce(spec, "\nWitness == TRUE", "\nWitness == NoNewOrgServed"),
  },
  {
    document,
    name: "Witness: the router's cache lags placement",
    expectedRules: ["Witness"],
    mutate: (spec) => replaceOnce(spec, "\nWitness == TRUE", "\nWitness == NoStaleRoute"),
  },
]
