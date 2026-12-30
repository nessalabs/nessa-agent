function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique chat-work-card action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const control = (name, expectedRules, before, after) => ({
  document: "desktop-workspace-chat-work-card",
  name,
  expectedRules,
  mutate: (spec) => replaceExactlyOnce(spec, before, after),
})

export const probes = [
  control(
    "Show an answer that a newer question has replaced",
    ["NeverOlder", "SaysWhatIs"],
    `IF read.ticket = latest`,
    `IF read.ticket > 0`,
  ),
  control(
    "Do not ask again after a change",
    ["SaysWhatIs"],
    `/\\ doing # "none" /\\ nets = "none"
    /\\ doing' = "none"
    /\\ latest' = latest + 1
    /\\ reads' = ReadsNow(latest + 1)`,
    `/\\ doing # "none" /\\ nets = "none"
    /\\ doing' = "none"
    /\\ latest' = latest + 1
    /\\ reads' = reads`,
  ),
  control(
    "Leave the buttons open while a change is on its way",
    ["ShutWhileOnItsWay"],
    `/\\ doing' = change /\\ nets' = change`,
    `/\\ doing' = doing /\\ nets' = change`,
  ),
  control(
    "Say nothing when the newest question fails",
    ["SaysWhatIs"],
    `/\\ unsure' = TRUE`,
    `/\\ unsure' = FALSE`,
  ),
]
