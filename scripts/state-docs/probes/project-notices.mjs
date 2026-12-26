export const probes = [
  {
    document: "gateway-project-notices",
    name: "Hand messages over again after a crash without reading the lead's history",
    expectedRules: ["ToldOnce"],
    mutate: (spec) =>
      spec.replace(
        `    /\\ ~busy /\\ ~stopped\n    /\\ \\A m \\in saved : mark[m] \\notin turns\n`,
        `    /\\ ~busy /\\ ~stopped\n`,
      ),
  },
  {
    document: "gateway-project-notices",
    name: "Let messages go before their turn is in the lead's history",
    expectedRules: ["NothingIsLost"],
    mutate: (spec) =>
      spec.replace(
        `    /\\ UNCHANGED <<said, saved, turns, busy, stopped, readable>>\n\n\\* The person's Stop takes`,
        `    /\\ saved' = {}\n    /\\ UNCHANGED <<said, turns, busy, stopped, readable>>\n\n\\* The person's Stop takes`,
      ),
  },
  {
    document: "gateway-project-notices",
    name: "Tell the lead while it works or after a Stop",
    expectedRules: ["ToldWhenFree"],
    mutate: (spec) => spec.replace(`    /\\ ~busy /\\ ~stopped\n`, ``),
  },
]
