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
    "Go on waiting after the page was opened",
    ["OnePressOneThing", "WaitsForItsPress"],
    `/\\ wait' = "none" /\\ did' = (IF`,
    `/\\ wait' = "run" /\\ did' = (IF`,
  ),
  control(
    "Let the button be pressed again while the agent is asked",
    ["AsksOnce"],
    `unread' = unread + 1 /\\ wait' = "agent"`,
    `unread' = unread + 1 /\\ wait' = "none"`,
  ),
  control(
    "Go on waiting after the card went",
    ["WaitsForItsPress"],
    `/\\ shown' = FALSE /\\ wait' = "none" /\\`,
    `/\\ shown' = FALSE /\\ wait' = wait /\\`,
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
    `/\\ told = "none" \\/ (told`,
    `/\\ (told`,
  ),
  control(
    "Offer nothing while the app starts",
    ["AlwaysAWayOn"],
    `/\\ told = "starting" /\\ ~trouble`,
    `/\\ told = "starting" /\\ trouble`,
  ),
]
