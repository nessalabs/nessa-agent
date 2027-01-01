export interface DefinitionNumbers {
  readonly version: number
  readonly turns: number
  readonly finished: number
  readonly stopped: number
  readonly failed: number
  readonly turnsLoaded: number
  readonly durationMs: number
  readonly turnsWithTokens: number
  readonly inputTokens: number
  readonly outputTokens: number
  readonly toolCalls: number
  readonly toolFailures: number
}

export const enoughTurns = 30

export const share = (part: number, of: number) => (of === 0 ? 0 : part / of)

export type Verdict = "too_few" | "same" | "better" | "worse"

export function failsComparedWith(
  now: DefinitionNumbers | undefined,
  before: DefinitionNumbers | undefined,
): Verdict {
  if (!now || !before || now.turns < enoughTurns || before.turns < enoughTurns)
    return "too_few"
  const both = share(now.failed + before.failed, now.turns + before.turns)
  const spread = Math.sqrt(both * (1 - both) * (1 / now.turns + 1 / before.turns))
  const apart = share(now.failed, now.turns) - share(before.failed, before.turns)
  if (spread === 0 || Math.abs(apart / spread) < 1.96) return "same"
  return apart < 0 ? "better" : "worse"
}

export const percent = (part: number) =>
  part > 0 && part < 0.01 ? "under 1%" : `${Math.round(part * 100)}%`

export function duration(ms: number): string {
  const seconds = Math.round(ms / 1000)
  return seconds < 60
    ? `${seconds}s`
    : `${Math.floor(seconds / 60)}m ${String(seconds % 60).padStart(2, "0")}s`
}

export function thousands(count: number): string {
  if (count < 1000) return String(Math.round(count))
  return `${(count / 1000).toFixed(count < 9950 ? 1 : 0)}k`
}

export interface ChangedLine {
  readonly sign: "+" | "-"
  readonly line: string
}

const mostCells = 1_000_000

export function changedLines(before: string, after: string): readonly ChangedLine[] {
  const old = before.split("\n")
  const next = after.split("\n")
  let start = 0
  while (start < old.length && start < next.length && old[start] === next[start])
    start += 1
  let end = 0
  while (
    end < Math.min(old.length, next.length) - start &&
    old[old.length - 1 - end] === next[next.length - 1 - end]
  )
    end += 1
  const gone = old.slice(start, old.length - end)
  const come = next.slice(start, next.length - end)
  const lines =
    gone.length * come.length > mostCells
      ? [
          ...gone.map((line): ChangedLine => ({ sign: "-", line })),
          ...come.map((line): ChangedLine => ({ sign: "+", line })),
        ]
      : apart(gone, come)
  return lines.filter(({ line }) => line.trim() !== "")
}

function apart(gone: readonly string[], come: readonly string[]): ChangedLine[] {
  const width = come.length + 1
  const longest = new Uint32Array((gone.length + 1) * width)
  for (let i = gone.length - 1; i >= 0; i -= 1)
    for (let j = come.length - 1; j >= 0; j -= 1)
      longest[i * width + j] =
        gone[i] === come[j]
          ? longest[(i + 1) * width + j + 1] + 1
          : Math.max(longest[(i + 1) * width + j], longest[i * width + j + 1])
  const lines: ChangedLine[] = []
  let i = 0
  let j = 0
  while (i < gone.length || j < come.length) {
    if (i < gone.length && j < come.length && gone[i] === come[j]) {
      i += 1
      j += 1
    } else if (
      i < gone.length &&
      (j >= come.length || longest[(i + 1) * width + j] >= longest[i * width + j + 1])
    ) {
      lines.push({ sign: "-", line: gone[i] })
      i += 1
    } else {
      lines.push({ sign: "+", line: come[j] })
      j += 1
    }
  }
  return lines
}

interface FileMark {
  readonly path: string
  readonly digest: string
}

export function changedFiles(
  before: readonly FileMark[],
  after: readonly FileMark[],
): readonly string[] {
  const old = new Map(before.map(({ path, digest }) => [path, digest]))
  const paths = after.filter(({ path, digest }) => old.get(path) !== digest)
  const kept = new Set(after.map(({ path }) => path))
  return [
    ...paths.map(({ path }) => path),
    ...before.filter(({ path }) => !kept.has(path)).map(({ path }) => path),
  ]
}
