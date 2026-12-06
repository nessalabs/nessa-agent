const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const document = "cells-tenancy-row"
const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (rule) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${rule}`)

export const probes = [
  {
    document,
    name: "A put replaces a row its writer never read (no revision check)",
    expectedRules: ["NoLostUpdate"],
    mutate: off("CheckRevision"),
  },
  {
    document,
    name: "An older control plane overwrites a newer row (epoch may go down)",
    expectedRules: ["EpochNeverLowered"],
    mutate: off("NeverLowerEpoch"),
  },
  {
    document,
    name: "A retired deployment is put back in service (Gone is not terminal)",
    expectedRules: ["GoneIsTerminal"],
    mutate: off("GoneTerminal"),
  },
  {
    document,
    name: "A deployment's row is handed to another organization",
    expectedRules: ["OneOrganization"],
    mutate: off("OrganizationFixed"),
  },
  {
    document,
    name: "Witness: a deployment is retired",
    expectedRules: ["Witness"],
    mutate: witness("NoRetire"),
  },
  {
    document,
    name: "Witness: a suspended deployment serves again",
    expectedRules: ["Witness"],
    mutate: witness("NoResume"),
  },
  {
    document,
    name: "Witness: a put is refused as a conflict",
    expectedRules: ["Witness"],
    mutate: witness("NoConflict"),
  },
  {
    document,
    name: "Witness: a put is refused for a stale placement epoch",
    expectedRules: ["Witness"],
    mutate: witness("NoStaleRefusal"),
  },
  {
    document,
    name: "Witness: a put on a Gone row is refused",
    expectedRules: ["Witness"],
    mutate: witness("NoTerminalRefusal"),
  },
  {
    document,
    name: "Witness: a put for another organization is refused",
    expectedRules: ["Witness"],
    mutate: witness("NoOrganizationRefusal"),
  },
]
