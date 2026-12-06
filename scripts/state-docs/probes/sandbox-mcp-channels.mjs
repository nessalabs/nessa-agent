const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (claim) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

const document = "gateway-sandbox-mcp-channels"

export const probes = [
  {
    document,
    name: "Hold a channel whose opened frame arrives after its run ended",
    expectedRules: ["ServedOnlyInLiveRun"],
    mutate: off("OpenOnlyLiveRun"),
  },
  {
    document,
    name: "Leave a run's channels served when the run ends",
    expectedRules: ["ServedOnlyInLiveRun"],
    mutate: off("CloseWithRun"),
  },
  {
    document,
    name: "Hold every channel a turn opens",
    expectedRules: ["ChannelsBounded"],
    mutate: off("CapChannels"),
  },
  {
    document,
    name: "Keep a stand-in the leader never answered when the runner is adopted again",
    expectedRules: ["NoStrandedStandIn"],
    mutate: off("SettleUnanswered"),
  },
  {
    document,
    name: "Serve a stand-in under any live grant, whatever chat it belongs to",
    expectedRules: ["OnlyOwnChatServed"],
    mutate: off("BoundToChat"),
  },
  {
    document,
    name: "Witness: a stand-in is served",
    expectedRules: ["Witness"],
    mutate: witness('\\A c \\in Chans : lead[c] # "open"'),
  },
  {
    document,
    name: "Witness: a second stand-in is served after the first one left",
    expectedRules: ["Witness"],
    mutate: witness('~(lead["a"] = "closed" /\\ lead["b"] = "open")'),
  },
]
