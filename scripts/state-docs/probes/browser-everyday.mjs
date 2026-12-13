const document = "desktop-workspace-browser-everyday"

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
    name: "restore drops the current history entry",
    expectedRules: ["HistoryRestored"],
    mutate: drop("RestoreKeepsEntries"),
  },
  {
    document,
    name: "restore shares one history across tabs",
    expectedRules: ["HistoryRestored"],
    mutate: drop("RestoreKeepsTabsApart"),
  },
  {
    document,
    name: "a finished download is listed twice",
    expectedRules: ["DownloadListed"],
    mutate: drop("ListOnce"),
  },
  {
    document,
    name: "a failed download is listed as saved",
    expectedRules: ["DownloadListed"],
    mutate: drop("FailedStaysUnlisted"),
  },
  {
    document,
    name: "one site's answer is copied onto the other",
    expectedRules: ["AnswerIsPerSite"],
    mutate: drop("AnswerStaysOnSite"),
  },
  {
    document,
    name: "a denial is forgotten and the prompt returns",
    expectedRules: ["PromptRemembered"],
    mutate: drop("AnswerIsRemembered"),
  },
]
