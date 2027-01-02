import type {
  Claim,
  Correction,
  Evidence,
  Investigation,
  Touches,
  Unseen,
  Went,
} from "./investigation"
import type { SessionSummary } from "../workspace-index"

export interface ChainLine {
  readonly claim: Claim
  readonly links: readonly string[]
  readonly leads?: string
  readonly isGuess: boolean
}

export interface Chains {
  readonly chains: readonly (readonly ChainLine[])[]
  readonly apart: readonly Claim[]
}

interface Met {
  readonly claim: Claim
  readonly of?: Claim
}

export function chainsOf(claims: readonly Claim[]): Chains {
  const byId = new Map(claims.map((claim) => [claim.id, claim]))
  const causes = new Set(claims.flatMap((claim) => claim.becauseOf))
  const seen = new Set<string>()
  const chains = claims
    .filter((claim) => !causes.has(claim.id) && claim.becauseOf.length > 0)
    .map((first) => {
      const met: Met[] = []
      const waiting: Met[] = [{ claim: first }]
      for (let next = waiting.pop(); next; next = waiting.pop()) {
        if (seen.has(next.claim.id)) continue
        seen.add(next.claim.id)
        met.push(next)
        for (const id of [...next.claim.becauseOf].reverse()) {
          const cause = byId.get(id)
          if (cause) waiting.push({ claim: cause, of: next.claim })
        }
      }
      return linesOf(met, byId)
    })
  return { chains, apart: claims.filter((claim) => !seen.has(claim.id)) }
}

function linesOf(met: readonly Met[], byId: ReadonlyMap<string, Claim>): ChainLine[] {
  const drawnUnder = new Map(met.map(({ claim, of }) => [claim.id, of]))
  return met.map(({ claim, of }, index) => {
    const after = met[index + 1]
    const elsewhere = claim.becauseOf
      .filter((id) => drawnUnder.get(id) !== claim)
      .flatMap((id) => byId.get(id) ?? [])
    const links = [
      ...(claim.becauseOf.length > 0 ? linkWords(claim) : []),
      ...(elsewhere.length > 0
        ? [`It comes from ${elsewhere.map(({ say }) => `“${say}”`).join(" and ")}`]
        : []),
    ]
    const leads =
      !after || after.of === claim
        ? undefined
        : after.of === of
          ? "Together with:"
          : `Another reason for “${after.of?.say ?? claim.say}”:`
    return {
      claim,
      links,
      isGuess: after?.of?.tie === "guess",
      ...(leads ? { leads } : {}),
    }
  })
}

function linkWords(claim: Claim): readonly string[] {
  const before =
    claim.tie === "guess" ? "A guess" : claim.tie === "tested" ? "Tested" : undefined
  if (claim.tieNote) return [before ? `${before}: ${claim.tieNote}` : claim.tieNote]
  return before ? [before] : []
}

export function stateWords(
  { state, tried, since }: Investigation,
  isRunning: boolean,
): string {
  if (state === "looking") return isRunning ? "Looking" : "Not finished"
  const test = !tried
    ? "not tested"
    : tried.held
      ? "and the test held"
      : "but the test did not hold"
  const said = {
    found: tried?.held ? "Found, and tested" : `Found, ${test}`,
    likely: `Likely, ${test}`,
    several: `More than one cause, ${test}`,
    not_found: "No cause found yet",
  }[state]
  return since ? `${said}. Happening since ${since}` : said
}

const clockSlackMs = 1_000

export function isStillLooking(
  session: Pick<SessionSummary, "running" | "runningSinceOnGateway"> | undefined,
  recordedAt: number | undefined,
): boolean {
  if (!session?.running) return false
  const since = session.runningSinceOnGateway
  if (since === undefined || recordedAt === undefined) return true
  return recordedAt >= since - clockSlackMs
}

export function nowWords({ now }: Investigation, isRunning: boolean): string {
  if (!now) return ""
  return isRunning ? `Now: ${now}` : `Last looked at: ${now}`
}

export function isLookedUp({ evidence }: Claim): boolean {
  return evidence.some((one) => one.lookedUp !== undefined)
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
  if (!secondLook) return "No second agent has checked what it says now."
  const { corrections } = secondLook
  return corrections.length === 0
    ? "The agent says a second agent tried to prove this wrong, and could not"
    : `The agent says a second agent tried to prove this wrong, and corrected ${many(corrections.length, "thing")}`
}

export function notRightWords({ say }: Claim): string {
  return `“${say}” is not right: `
}

export function withAsked(written: string, step: string): string {
  const before = written.trimEnd()
  if (before.split(/\n{2,}/).includes(step.trimEnd())) return written
  return before === "" ? step : `${before}\n\n${step}`
}
