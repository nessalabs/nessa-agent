function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique chat-base-choice action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const control = (name, expectedRules, before, after) => ({
  document: "desktop-workspace-chat-base-choice",
  name,
  expectedRules,
  mutate: (spec) => replaceExactlyOnce(spec, before, after),
})

export const probes = [
  control(
    "Choose again while a message is on its way",
    ["ChatIsWhereShown", "OnePlaceAsked"],
    `/\\ ~known /\\ lock = "open" /\\ waits = {}`,
    `/\\ ~known /\\ lock # "unsure" /\\ asks < 2`,
  ),
  control(
    "Treat no answer as a refusal",
    ["ChatIsWhereShown", "OnePlaceAsked"],
    `    /\\ waits' = waits \\ {id}\n    /\\ lock' = "unsure"`,
    `    /\\ waits' = waits \\ {id}\n    /\\ lock' = "open"`,
  ),
  control(
    "Let a refusal answer for an earlier message",
    ["ChatIsWhereShown", "OnePlaceAsked"],
    `IF lock = "asked" /\\ waits' = {} THEN "open" ELSE lock`,
    `"open"`,
  ),
  control(
    "Open again while another message is on its way",
    ["ChatIsWhereShown", "OnePlaceAsked"],
    `lock = "asked" /\\ waits' = {}`,
    `lock = "asked"`,
  ),
  control(
    "Forget the choice was sent when the app restarts",
    ["ChatIsWhereShown", "OnePlaceAsked"],
    `IF waits = {} THEN lock ELSE "unsure"`,
    `"open"`,
  ),
  control(
    "Stay locked after a refusal",
    ["LockHasReason"],
    `IF lock = "asked" /\\ waits' = {} THEN "open" ELSE lock`,
    `lock`,
  ),
  control(
    "Start in the project's folder while the branches are not read",
    ["StartsInUsualPlace"],
    `start = "unread" -> "unread"`,
    `start = "unread" -> "folder"`,
  ),
  control(
    "Follow the usual place after a message was sent",
    ["ChatIsWhereShown", "OnePlaceAsked"],
    `Shown == IF picked THEN pick ELSE Usual`,
    `Shown == IF picked /\\ asks = 0 THEN pick ELSE Usual`,
  ),
]
