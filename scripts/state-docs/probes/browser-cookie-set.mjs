const document = "desktop-workspace-browser-cookie-set"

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
    name: "a cookie is set before every audit line is written",
    expectedRules: ["AuditBeforeSet"],
    mutate: drop("AuditsFirst"),
  },
  {
    document,
    name: "a cookie the store dropped without an error is not read back",
    expectedRules: ["ReloadAfterEveryCookie", "AllOrNone"],
    mutate: drop("ReadsBack"),
  },
  {
    document,
    name: "a refusal deletes each cookie by this run's value without overwriting it first",
    expectedRules: ["AllOrNone"],
    mutate: drop("OverwritesBeforeDelete"),
  },
  {
    document,
    name: "a view that navigates during the apply is not reloaded",
    expectedRules: ["NoViewMissed"],
    mutate: drop("WaitsDuringApply"),
  },
]
