const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const flip = (spec, flag, from, to) =>
  replaceOnce(spec, `\n${flag} == ${from}`, `\n${flag} == ${to}`)

const document = "gateway-model-change-settle"

export const probes = [
  {
    document,
    name: "Mark M handedOff without atomically inserting its paired switch row",
    expectedRules: ["HandedOffHasItsSwitch"],
    mutate: (spec) => flip(spec, "FallbackAtomic", "TRUE", "FALSE"),
  },
  {
    document,
    name: "Invalidate usage-limit schedules when M is handed off instead of waiting for S to apply",
    expectedRules: ["OneInvalidationPerSelection"],
    mutate: (spec) => flip(spec, "HandedOffSkipsInvalidation", "TRUE", "FALSE"),
  },
  {
    document,
    name: "Replay native control when resuming a pending request whose observation is already refused",
    expectedRules: ["RefusedObservationNeverReplaysControl"],
    mutate: (spec) => flip(spec, "ResumeFromRow", "TRUE", "FALSE"),
  },
  {
    document,
    name: "Open on the old model without retrying fallback preflight after a transient failure",
    expectedRules: ["RefusedObservationSettlesBeforeOpen"],
    mutate: (spec) => flip(spec, "ResolveRefusalBeforeOpen", "TRUE", "FALSE"),
  },
  {
    document,
    name: "Bypass the selection resolver on retry of a settled request",
    expectedRules: ["RetryAnswersAsSettled"],
    mutate: (spec) => flip(spec, "ResolverFirst", "TRUE", "FALSE"),
  },
]
