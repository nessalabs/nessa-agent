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
  "working" | "done" | "failed" | "stopped" | "undoing" | "undone" | "kept" | "notRemoved"

export type AwsOffer = "create" | "update" | undefined

export interface AwsMade {
  readonly logicalId: string
  readonly kind: string
  readonly state: AwsMadeState
  readonly failure?: string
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
  readonly notRemoved: readonly { readonly name: string; readonly reason?: string }[]
}

const verbs = {
  create: { now: "Creating", done: "Created", back: "Removing", gone: "Removed" },
  update: { now: "Updating", done: "Updated", back: "Undoing", gone: "Undone" },
  unknown: { now: "Changing", done: "Done", back: "Undoing", gone: "Undone" },
} as const

export const lowered = (name: string): string =>
  /^[A-Z][a-z]/.test(name) && !name.startsWith("Postgres")
    ? name.charAt(0).toLowerCase() + name.slice(1)
    : name

function groupProgress(
  group: AwsGroup,
  rows: readonly AwsProgressRow[],
  undoing: boolean,
  stopped: boolean,
  offer: AwsOffer,
): AwsProgressGroup {
  const verb = verbs[offer ?? "unknown"]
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
    const says = `${doing} ${lowered(first.name)}${others}`
    return {
      group,
      rows,
      done,
      state: "working",
      says: stopped ? `Last seen ${lowered(says)}` : says,
    }
  }
  if (done === rows.length) return { group, rows, done, state: "done", says: verb.done }
  if (undoing) {
    const left = inState("kept", "notRemoved").length
    const touched = inState("undone", "stopped").length + left > 0
    return touched
      ? {
          group,
          rows,
          done,
          state: "undone",
          says: left > 0 ? `${left} still there` : verb.gone,
        }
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
    readonly offer?: Exclude<AwsOffer, undefined>
    readonly undoing: boolean
    readonly trouble?: object
    readonly changes: readonly AwsPlanned[]
    readonly made: readonly AwsMade[]
  },
  stack: AwsStack | undefined,
): AwsProgress {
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
      state: each?.failure === undefined ? (each?.state ?? "waiting") : "failed",
      ...(each === undefined ? {} : { beganAtMs: each.beganAtMs }),
      ...(each?.endedAtMs === undefined ? {} : { endedAtMs: each.endedAtMs }),
    }
  })
  const { undoing } = view
  const stopped = view.trouble !== undefined
  const failed = view.made.find(({ failure }) => failure !== undefined)
  const began = view.made.map(({ beganAtMs }) => beganAtMs)
  const ended = view.made.flatMap(({ endedAtMs }) => endedAtMs ?? [])
  const groups = awsGroups.flatMap((group) => {
    const own = rows.filter(({ id }) => groupOf(id) === group.id)
    return own.length === 0
      ? []
      : [groupProgress(group, own, undoing, stopped, view.offer)]
  })
  return {
    groups,
    done: rows.filter(({ state }) => state === "done").length,
    total: rows.length,
    undoing,
    kept: [
      ...new Set(
        view.made.flatMap(({ state, kind }) =>
          state === "kept" ? [kindOf(kind).name] : [],
        ),
      ),
    ],
    notRemoved: view.made.flatMap(({ state, kind, reason }) =>
      state === "notRemoved"
        ? [{ name: kindOf(kind).name, ...(reason === undefined ? {} : { reason }) }]
        : [],
    ),
    ...(began.length === 0 ? {} : { beganAtMs: Math.min(...began) }),
    ...(ended.length === 0 ? {} : { endedAtMs: Math.max(...ended) }),
    ...(failed === undefined
      ? {}
      : {
          failed: {
            name: kindOf(failed.kind).name,
            ...(failed.failure ? { reason: failed.failure } : {}),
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
  offer: AwsOffer,
): string {
  const verb = verbs[offer ?? "unknown"]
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
    case "notRemoved":
      return "Not removed"
  }
}
