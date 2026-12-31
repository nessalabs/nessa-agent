function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique run-app action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const control = (name, expectedRules, before, after, also) => ({
  document: "desktop-workspace-run-app",
  name,
  expectedRules,
  mutate: (spec) => {
    const changed = replaceExactlyOnce(spec, before, after)
    return also ? replaceExactlyOnce(changed, ...also) : changed
  },
})

export const probes = [
  control(
    "Open the page again and again",
    ["OnePressOneThing"],
    `/\\ Ends /\\ did' = (IF`,
    `/\\ UNCHANGED <<waits, from, other>> /\\ did' = (IF`,
  ),
  control(
    "Ask again while a message is on its way",
    ["AsksOnce"],
    `    /\\ mail = 0
    /\\ Asks /\\ UNCHANGED`,
    `    /\\ Asks /\\ UNCHANGED`,
  ),
  control(
    "Start an app while a message is on its way",
    ["NothingStartsMeanwhile"],
    `    /\\ mail = 0
    /\\ waits' = TRUE /\\ from' = toldRun
`,
    `    /\\ waits' = TRUE /\\ from' = toldRun
`,
  ),
  control(
    "Press while the list acts on the app",
    ["NothingStartsMeanwhile"],
    `/\\ ~waits /\\ ~acted`,
    `/\\ ~waits`,
  ),
  control(
    "Go on waiting after the card went",
    ["WaitsForItsPress"],
    `shown' = FALSE /\\ Ends`,
    `shown' = FALSE /\\ UNCHANGED <<waits, from, other>>`,
  ),
  control(
    "Open the app over a page opened meanwhile",
    ["KeepsOtherPages"],
    `(IF other THEN did ELSE More)`,
    `More`,
  ),
  control(
    "Offer nothing when there is no service",
    ["AlwaysAWayOn"],
    `/\\ told \\in {"none", "stuck"} \\/`,
    `/\\ told \\in {"stuck"} \\/`,
  ),
  control(
    "Offer nothing for an app that didn't stop",
    ["AlwaysAWayOn"],
    `/\\ told \\in {"none", "stuck"} \\/`,
    `/\\ told \\in {"none"} \\/`,
  ),
  control(
    "Offer nothing while the app starts",
    ["AlwaysAWayOn"],
    `/\\ told = "starting" /\\ trouble # "broken"`,
    `/\\ told = "starting" /\\ trouble = "broken"`,
  ),
]
