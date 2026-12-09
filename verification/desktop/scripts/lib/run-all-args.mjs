import { dirname, join } from "node:path"
import { fileURLToPath } from "node:url"

import { readLegacyLists, runAllChecks } from "../../../eval/legacy/lists.ts"

const evalRoot = join(dirname(fileURLToPath(import.meta.url)), "../../../eval")

/** The checks run-all runs, in order, and the ones that share its page. */
export function runAllRegistry() {
  const all = runAllChecks(readLegacyLists(evalRoot))
  return { all, functional: all.filter((check) => check !== "perf-budget") }
}

const urlChecks = new Set(["perf-budget"])

/** Checks whose fixture inputs require a separate production build. */
export function ownsPreview(check) {
  return check === "perf-budget"
}

/** Build child arguments once, so explicit URL routing is testable without a browser. */
export function argsForCheck(check, options, { base = [], out, page, sharesPage }) {
  const args = [...base, "--out", out]
  if (!sharesPage) {
    if (urlChecks.has(check) && options.url) args.push("--url", options.url)
    if (check === "perf-budget" && options.runs) args.push("--runs", options.runs)
    return args
  }

  args.push("--url", page.url)
  if (page.mode === "dev" || page.mode === "prod") args.push("--mode", page.mode)
  return args
}
