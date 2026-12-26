import {
  awsGroups,
  factsOf,
  groupOf,
  kindOf,
  shortId,
  type AwsGroup,
  type AwsStack,
} from "./aws-stack"

export type AwsMadeState =
  "working" | "done" | "failed" | "stopped" | "undoing" | "undone" | "kept"

export interface AwsMade {
  readonly logicalId: string
  readonly kind: string
  readonly state: AwsMadeState
  readonly beganAtMs: number
  readonly endedAtMs?: number
  readonly reason?: string
}

export interface AwsPlanned {
  readonly logicalId: string
  readonly kind: string
}

export interface AwsProgressRow {
  readonly id: string
  readonly name: string
  readonly kind: string
  readonly detail: string
  readonly state: AwsMadeState | "waiting"
  readonly beganAtMs?: number
  readonly endedAtMs?: number
}

export type AwsGroupState = "waiting" | "working" | "done" | "failed" | "undone"

export interface AwsProgressGroup {
  readonly group: AwsGroup
  readonly rows: readonly AwsProgressRow[]
  readonly done: number
  readonly state: AwsGroupState
  readonly says: string
}

export interface AwsProgress {
  readonly groups: readonly AwsProgressGroup[]
  readonly done: number
  readonly total: number
  readonly beganAtMs?: number
  readonly endedAtMs?: number
  readonly undoing: boolean
  readonly failed?: { readonly name: string; readonly reason?: string }
  readonly kept: readonly string[]
}

const verbs = {
  create: { now: "Creating", done: "Created", back: "Removing", gone: "Removed" },
  update: { now: "Updating", done: "Updated", back: "Undoing", gone: "Undone" },
} as const

export const lowered = (name: string): string =>
  /^[A-Z][a-z]/.test(name) && !name.startsWith("Postgres")
    ? name.charAt(0).toLowerCase() + name.slice(1)
    : name

function groupProgress(
  group: AwsGroup,
  rows: readonly AwsProgressRow[],
  undoing: boolean,
  offer: "create" | "update",
): AwsProgressGroup {
  const verb = verbs[offer]
  const inState = (...states: AwsProgressRow["state"][]) =>
    rows.filter(({ state }) => states.includes(state))
  const done = inState("done").length
  const failed = inState("failed")[0]
  const busy = inState("working", "undoing").sort(
    (a, b) => (a.beganAtMs ?? 0) - (b.beganAtMs ?? 0),
  )
  const first = busy[0]
  if (failed) return { group, rows, done, state: "failed", says: `${failed.name} failed` }
  if (first) {
    const others = busy.length === 1 ? "" : ` and ${busy.length - 1} more`
    const doing = first.state === "undoing" ? verb.back : verb.now
    return {
      group,
      rows,
      done,
      state: "working",
      says: `${doing} ${lowered(first.name)}${others}`,
    }
  }
  if (done === rows.length) return { group, rows, done, state: "done", says: verb.done }
  if (undoing) {
    const touched = inState("undone", "kept", "stopped").length > 0
    return touched
      ? { group, rows, done, state: "undone", says: verb.gone }
      : { group, rows, done, state: "waiting", says: "Not started" }
  }
  return {
    group,
    rows,
    done,
    state: "waiting",
    says: done > 0 ? "Waiting for other parts" : "Waiting",
  }
}

export function awsProgress(
  view: {
    readonly step: string
    readonly offer?: "create" | "update"
    readonly changes: readonly AwsPlanned[]
    readonly made: readonly AwsMade[]
  },
  stack: AwsStack | undefined,
): AwsProgress {
  const offer = view.offer ?? "create"
  const made = new Map(view.made.map((each) => [each.logicalId, each]))
  const planned = new Map(
    [...view.changes, ...view.made].map((each) => [each.logicalId, each.kind]),
  )
  const facts = new Map(stack?.resources.map((each) => [each.id, each]))
  const rows = [...planned].map(([id, type]): AwsProgressRow => {
    const each = made.get(id)
    const resource = facts.get(id)
    return {
      id,
      name: kindOf(type).name,
      kind: type,
      detail:
        stack && resource ? factsOf(stack, resource) : (kindOf(type).says ?? shortId(id)),
      state: each?.state ?? "waiting",
      ...(each === undefined ? {} : { beganAtMs: each.beganAtMs }),
      ...(each?.endedAtMs === undefined ? {} : { endedAtMs: each.endedAtMs }),
    }
  })
  const undoing =
    view.step === "undone" ||
    view.made.some(({ state }) => ["failed", "undoing", "undone", "kept"].includes(state))
  const failed = view.made.find(({ state }) => state === "failed")
  const began = view.made.map(({ beganAtMs }) => beganAtMs)
  const ended = view.made.flatMap(({ endedAtMs }) => endedAtMs ?? [])
  const groups = awsGroups.flatMap((group) => {
    const own = rows.filter(({ id }) => groupOf(id) === group.id)
    return own.length === 0 ? [] : [groupProgress(group, own, undoing, offer)]
  })
  return {
    groups,
    done: rows.filter(({ state }) => state === "done").length,
    total: rows.length,
    undoing,
    kept: [
      ...new Set(rows.flatMap(({ state, name }) => (state === "kept" ? [name] : []))),
    ],
    ...(began.length === 0 ? {} : { beganAtMs: Math.min(...began) }),
    ...(ended.length === 0 ? {} : { endedAtMs: Math.max(...ended) }),
    ...(failed === undefined
      ? {}
      : {
          failed: {
            name: kindOf(failed.kind).name,
            ...(failed.reason === undefined ? {} : { reason: failed.reason }),
          },
        }),
  }
}

export function clock(fromMs: number, toMs: number): string {
  const seconds = Math.max(0, Math.floor((toMs - fromMs) / 1_000))
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`
}

export function rowWords(
  row: AwsProgressRow,
  nowMs: number,
  undoing: boolean,
  offer: "create" | "update",
): string {
  const verb = verbs[offer]
  switch (row.state) {
    case "waiting":
      return undoing ? "Not started" : "Waiting"
    case "working":
      return row.beganAtMs === undefined ? verb.now : clock(row.beganAtMs, nowMs)
    case "done":
      return row.beganAtMs === undefined || row.endedAtMs === undefined
        ? verb.done
        : clock(row.beganAtMs, row.endedAtMs)
    case "failed":
      return "Failed"
    case "stopped":
      return "Stopped"
    case "undoing":
      return verb.back
    case "undone":
      return verb.gone
    case "kept":
      return "Kept"
  }
}
