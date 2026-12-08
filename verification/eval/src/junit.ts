import type { CheckResult, LegacyCase, ReceiptCase, RuleId, TaggedCase } from "./api.ts"

export const RULE_ID_SOURCE = "[A-Z][A-Z0-9]*-\\d+"
export const SCENARIO_SOURCE = "[a-z][a-z0-9]*(?:-[a-z0-9]+)*"

export const SPEC_TEST_TAG = new RegExp(
  `\\[(${RULE_ID_SOURCE})\\|(test|property)(?:\\|(${SCENARIO_SOURCE}))?\\]`,
  "g",
)
export const RULE_ID = new RegExp(`^${RULE_ID_SOURCE}$`)
export const SCENARIO = new RegExp(`^${SCENARIO_SOURCE}$`)

export function checkRule(rule: string): RuleId {
  if (!RULE_ID.test(rule)) throw new Error(`${rule} is not a rule ID (${RULE_ID_SOURCE})`)
  return rule as RuleId
}

export function checkScenario(scenario: string): string {
  if (!SCENARIO.test(scenario))
    throw new Error(`${scenario} is not a scenario name (kebab-case)`)
  return scenario
}

export type RetriedPass = { readonly status: "passed"; readonly retried: true }

export function passedOnRetry(): CheckResult {
  const result: RetriedPass = { status: "passed", retried: true }
  return result
}

export function isRetriedPass(result: CheckResult): boolean {
  return result.status === "passed" && Object.hasOwn(result, "retried")
}

export const LEGACY_SUITES = [
  "LEGACY-stress",
  "LEGACY-pair",
  "LEGACY-chaos",
  "LEGACY-checks",
] as const

const isLegacy = (entry: ReceiptCase): entry is LegacyCase =>
  !Object.hasOwn(entry, "rule")

function tagsIn(text: string): number {
  return [...text.matchAll(SPEC_TEST_TAG)].length
}

export function caseName(entry: ReceiptCase): string {
  if (isLegacy(entry)) {
    if (tagsIn(entry.title) > 0)
      throw new Error(`a legacy case carries no rule tag: ${entry.title}`)
    return entry.title
  }
  const tagged: TaggedCase = entry
  if (tagsIn(tagged.title) > 0)
    throw new Error(`a case title holds a rule tag of its own: ${tagged.title}`)
  return `[${checkRule(tagged.rule)}|${tagged.kind}|${checkScenario(tagged.scenario)}] ${tagged.title}`
}

export function escapeXml(text: string): string {
  return text
    .replace(/[^\t\n\r -퟿-�\u{10000}-\u{10FFFF}]/gu, "�")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&apos;")
}

function body(result: CheckResult): string {
  switch (result.status) {
    case "passed":
      return isRetriedPass(result) ? `<flakyFailure message="passed on retry"/>` : ""
    case "failed": {
      const detail = result.detail ? escapeXml(result.detail) : ""
      return `<failure message="${escapeXml(result.message)}">${detail}</failure>`
    }
    case "notReached":
      return `<skipped message="${escapeXml(`not reached: ${result.missing.join(", ")}`)}"/>`
    case "unknown":
      return `<skipped message="${escapeXml(`unknown: ${result.reason}`)}"/>`
  }
}

function counts(cases: readonly ReceiptCase[]) {
  return {
    tests: cases.length,
    failures: cases.filter((entry) => entry.result.status === "failed").length,
    skipped: cases.filter(
      (entry) =>
        entry.result.status === "notReached" || entry.result.status === "unknown",
    ).length,
    seconds: cases.reduce((sum, entry) => sum + entry.seconds, 0),
  }
}

function attributes(cases: readonly ReceiptCase[]): string {
  const total = counts(cases)
  return `tests="${total.tests}" failures="${total.failures}" errors="0" skipped="${total.skipped}" time="${total.seconds.toFixed(3)}"`
}

export function junit(cases: readonly ReceiptCase[], name = "nessa-eval"): string {
  const suites = new Map<string, ReceiptCase[]>()
  for (const entry of cases) {
    const suite = suites.get(entry.suite) ?? []
    suite.push(entry)
    suites.set(entry.suite, suite)
  }
  const lines = [
    '<?xml version="1.0" encoding="UTF-8"?>',
    `<testsuites name="${escapeXml(name)}" ${attributes(cases)}>`,
  ]
  for (const [suite, members] of suites) {
    lines.push(`  <testsuite name="${escapeXml(suite)}" ${attributes(members)}>`)
    for (const entry of members) {
      const inner = body(entry.result)
      const open = `    <testcase classname="${escapeXml(entry.classname)}" name="${escapeXml(caseName(entry))}" time="${entry.seconds.toFixed(3)}"`
      lines.push(inner === "" ? `${open}/>` : `${open}>${inner}</testcase>`)
    }
    lines.push("  </testsuite>")
  }
  lines.push("</testsuites>", "")
  return lines.join("\n")
}
