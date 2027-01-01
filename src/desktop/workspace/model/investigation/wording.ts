import type {
  Claim,
  Correction,
  Evidence,
  Investigation,
  Touches,
  Unseen,
  Went,
} from "./investigation"

export interface ChainLine {
  readonly claim: Claim
  readonly link?: string
  readonly isGuess: boolean
}

export interface Chain {
  readonly lines: readonly ChainLine[]
  readonly apart: readonly Claim[]
}

export function chainOf(claims: readonly Claim[]): Chain {
  const byId = new Map(claims.map((claim) => [claim.id, claim]))
  const causes = new Set(claims.flatMap((claim) => claim.becauseOf))
  const first = claims.find(
    (claim) => !causes.has(claim.id) && claim.becauseOf.length > 0,
  )
  if (!first) return { lines: [], apart: claims }
  const met: { readonly claim: Claim; readonly of?: Claim }[] = []
  const seen = new Set<string>()
  const waiting: { readonly claim: Claim; readonly of?: Claim }[] = [{ claim: first }]
  while (waiting.length > 0) {
    const next = waiting.pop()
    if (!next || seen.has(next.claim.id)) continue
    seen.add(next.claim.id)
    met.push(next)
    for (const id of [...next.claim.becauseOf].reverse()) {
      const cause = byId.get(id)
      if (cause) waiting.push({ claim: cause, of: next.claim })
    }
  }
  return {
    lines: met.map(({ claim, of }, index) => {
      const after = met[index + 1]
      if (!after) return { claim, isGuess: false }
      if (after.of === claim)
        return { claim, ...linkWords(claim), isGuess: claim.tie === "guess" }
      const link =
        after.of === of
          ? "Together with:"
          : `Another reason for “${after.of?.say ?? claim.say}”:`
      return { claim, link, isGuess: after.of?.tie === "guess" }
    }),
    apart: claims.filter((claim) => !seen.has(claim.id)),
  }
}

function linkWords(claim: Claim): { readonly link?: string } {
  const before =
    claim.tie === "guess" ? "A guess" : claim.tie === "tested" ? "Tested" : undefined
  if (claim.tieNote)
    return { link: before ? `${before}: ${claim.tieNote}` : claim.tieNote }
  return before ? { link: before } : {}
}

export function stateWords({ state, tried, since }: Investigation): string {
  const tested = tried?.held === true
  const said = {
    looking: "Looking",
    found: tested ? "Found, and tested" : "Found",
    likely: tested
      ? "Likely, and the test held"
      : tried
        ? "Likely, but the test did not hold"
        : "Likely, but not tested",
    several: tested ? "More than one cause, and tested" : "More than one cause",
    not_found: "No cause found yet",
  }[state]
  return since ? `${said}. Since ${since}` : said
}

export function headline(investigation: Investigation): string {
  if (investigation.answer) return investigation.answer
  return investigation.state === "not_found"
    ? "Nobody knows why yet"
    : investigation.question
}

export function evidenceWords(evidence: Evidence): string {
  const found = evidence.lookedUp?.found
  if (evidence.kind === "said") return "The agent’s own count or working"
  if (evidence.kind === "absent" && evidence.lookedUp)
    return `Nessa searched all ${many(evidence.lookedUp.lines, "line")} and did not find it`
  if (!found) return "Copied by the agent, not looked up"
  return found.times > 1
    ? `Line ${found.line}, the first of ${found.times} like it`
    : `Line ${found.line}`
}

export function many(count: number, one: string): string {
  return `${count.toLocaleString("en-US")} ${count === 1 ? one : `${one}s`}`
}

export const touchesWords: Readonly<Record<Touches, string>> = {
  nothing: "This only reads. It changes nothing.",
  tests: "This changes tests only.",
  app: "This changes the app’s code.",
  production: "This changes production, so it needs your word.",
}

export const unseenWords: Readonly<Record<Unseen, string>> = {
  no_access: "No access.",
  not_kept: "Nobody keeps this.",
  not_looked_at: "Not looked at.",
}

export const wentWords: Readonly<Record<Went, string>> = {
  ok: "Passed",
  bad: "Failed",
  none: "No result",
}

export function wentIn({ history }: Investigation): readonly Went[] {
  const met = new Set(
    history?.rows.flatMap((row) => row.cells.map((cell) => cell.went)) ?? [],
  )
  return (["ok", "bad", "none"] as const).filter((went) => met.has(went))
}

export function correctionOf(
  { secondLook }: Investigation,
  claim: string | undefined,
): Correction | undefined {
  return secondLook?.corrections.find((fix) => fix.claim === claim)
}

export function secondLookWords({ secondLook }: Investigation): string {
  if (!secondLook) return "No second agent has tried to prove this wrong."
  const { corrections } = secondLook
  return corrections.length === 0
    ? "A second agent tried to prove this wrong, and could not"
    : `A second agent tried to prove this wrong, and corrected ${many(corrections.length, "thing")}`
}

export function withAsked(written: string, step: string): string {
  const before = written.trimEnd()
  if (before.includes(step)) return written
  return before === "" ? step : `${before}\n\n${step}`
}
