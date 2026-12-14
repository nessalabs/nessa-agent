const document = "desktop-workspace-browser-cookie-helper"

function replaceOnce(spec, oldText, newText) {
  const count = spec.split(oldText).length - 1
  if (count !== 1) {
    throw new Error(
      `${document}: expected one match, found ${count} for ${JSON.stringify(oldText)}`,
    )
  }
  return spec.replace(oldText, newText)
}

function drop(flag) {
  return (spec) => replaceOnce(spec, `${flag} == TRUE`, `${flag} == FALSE`)
}

export const probes = [
  {
    document,
    name: "a result from an old run sets the cookie",
    expectedRules: ["StaleDropped"],
    mutate: drop("DropsStale"),
  },
  {
    document,
    name: "a view that left the host is reloaded",
    expectedRules: ["ReloadOnHost"],
    mutate: drop("ReloadsOnHostOnly"),
  },
  {
    document,
    name: "the waiting views are kept and reloaded again",
    expectedRules: ["ReloadOnce"],
    mutate: drop("ClearsWaiting"),
  },
  {
    document,
    name: "a second helper run starts while one is running",
    expectedRules: ["SingleRun"],
    mutate: drop("OneRunAtATime"),
  },
  {
    document,
    name: "a failed run still sets the cookie",
    expectedRules: ["FailureInjectsNothing"],
    mutate: drop("FailLeavesCookieOut"),
  },
  {
    document,
    name: "the page reloads before the cookie is set",
    expectedRules: ["CookieBeforeReload"],
    mutate: drop("SetsBeforeReload"),
  },
]
