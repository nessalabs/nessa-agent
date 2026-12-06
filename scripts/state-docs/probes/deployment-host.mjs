const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const document = "cells-deployment-host"
const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (rule) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${rule}`)

export const probes = [
  {
    document,
    name: "Admit hands out a running runtime without reading the row",
    expectedRules: ["HandedOnlyWhenServing"],
    mutate: off("AdmitReadsRow"),
  },
  {
    document,
    name: "The host sees the row leave Serving and leaves the runtime open",
    expectedRules: ["ClosedOnceKnown"],
    mutate: off("TripOnLeave"),
  },
  {
    document,
    name: "The slot is free as soon as the runtime is told to stop",
    expectedRules: ["OneRuntime"],
    mutate: off("WaitForStop"),
  },
  {
    document,
    name: "The slot is free while an unwanted start is still in flight",
    expectedRules: ["OneRuntime"],
    mutate: off("CancelWaitsForStart"),
  },
  {
    document,
    name: "A request works on a runtime that was told to stop",
    expectedRules: ["NoWorkOnClosing"],
    mutate: off("RequestChecksClosing"),
  },
  {
    document,
    name: "The slot is free as soon as the running runtime is found lost",
    expectedRules: ["OneRuntime"],
    mutate: off("LostWaitsForStop"),
  },
  {
    document,
    name: "Witness: a second runtime runs after the first was stopped",
    expectedRules: ["Witness"],
    mutate: witness("NoResume"),
  },
  {
    document,
    name: "Witness: a start comes back unwanted and its runtime is stopped at once",
    expectedRules: ["Witness"],
    mutate: witness("NoCutStart"),
  },
  {
    document,
    name: "Witness: a start fails",
    expectedRules: ["Witness"],
    mutate: witness("NoFailedStart"),
  },
  {
    document,
    name: "Witness: a running runtime ends by itself",
    expectedRules: ["Witness"],
    mutate: witness("NoLost"),
  },
  {
    document,
    name: "Witness: a request is handed a runtime",
    expectedRules: ["Witness"],
    mutate: witness("NoHandout"),
  },
]
