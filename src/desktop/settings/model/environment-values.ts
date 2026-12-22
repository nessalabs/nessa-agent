import type { Environment } from "./environment-reach"

export type Values = object

export interface EnvironmentRecord<V extends Values> {
  readonly online: boolean
  readonly token: number
  readonly reading: boolean
  readonly value?: V
  readonly flight?: Partial<V>
  readonly waiting?: Partial<V>
  readonly missed?: Partial<V>
}

export type EnvironmentRecords<V extends Values> = ReadonlyMap<
  string,
  EnvironmentRecord<V>
>

export type EnvironmentEvent<V extends Values> =
  | {
      readonly kind: "listed"
      readonly environments: readonly Pick<Environment, "id" | "online">[]
    }
  | {
      readonly kind: "changed"
      readonly ids: readonly string[]
      readonly patch: Partial<V>
    }
  | { readonly kind: "answered"; readonly id: string; readonly token: number; value: V }
  | { readonly kind: "failed"; readonly id: string; readonly token: number }
  | { readonly kind: "read-again" }

export type EnvironmentRequest<V extends Values> =
  | { readonly kind: "read"; readonly id: string; readonly token: number }
  | {
      readonly kind: "change"
      readonly id: string
      readonly token: number
      readonly patch: Partial<V>
    }

export interface EnvironmentStep<V extends Values> {
  readonly records: EnvironmentRecords<V>
  readonly requests: readonly EnvironmentRequest<V>[]
}

export function sameValue(a: unknown, b: unknown): boolean {
  if (Object.is(a, b)) return true
  if (typeof a !== "object" || typeof b !== "object" || a === null || b === null)
    return false
  const left = Object.entries(a)
  const right = new Map(Object.entries(b))
  return (
    left.length === right.size &&
    left.every(([key, value]) => right.has(key) && sameValue(value, right.get(key)))
  )
}

function without<V extends Values>(
  patch: Partial<V> | undefined,
  drops: (key: keyof V, value: unknown) => boolean,
): Partial<V> | undefined {
  if (!patch) return undefined
  const kept = Object.entries(patch).filter(
    ([key, value]) => !drops(key as keyof V, value),
  )
  return kept.length > 0 ? (Object.fromEntries(kept) as Partial<V>) : undefined
}

function merged<V extends Values>(
  ...patches: readonly (Partial<V> | undefined)[]
): Partial<V> | undefined {
  const present = patches.filter((patch) => patch !== undefined)
  return present.length > 0 ? Object.assign({}, ...present) : undefined
}

interface OneStep<V extends Values> {
  readonly record: EnvironmentRecord<V>
  readonly request?: "read" | Partial<V>
}

function toRead<V extends Values>(record: EnvironmentRecord<V>): OneStep<V> {
  return {
    record: { ...record, token: record.token + 1, reading: true },
    request: "read",
  }
}

function toChange<V extends Values>(
  record: EnvironmentRecord<V>,
  patch: Partial<V>,
): OneStep<V> {
  return {
    record: {
      ...record,
      token: record.token + 1,
      reading: false,
      flight: patch,
      waiting: undefined,
    },
    request: patch,
  }
}

function listed<V extends Values>(
  record: EnvironmentRecord<V> | undefined,
  online: boolean,
): OneStep<V> {
  if (!record) {
    const fresh = { online, token: 0, reading: false }
    return online ? toRead(fresh) : { record: fresh }
  }
  if (record.online === online) return { record }
  if (online) return toRead({ ...record, online })
  return {
    record: {
      online,
      token: record.token + 1,
      reading: false,
      missed: merged(record.missed, record.flight, record.waiting),
    },
  }
}

function changed<V extends Values>(
  record: EnvironmentRecord<V>,
  patch: Partial<V>,
): OneStep<V> {
  if (!record.online)
    return { record: { ...record, missed: merged(record.missed, patch) } }
  const next = {
    ...record,
    missed: without(record.missed, (key) => Object.hasOwn(patch, key)),
  }
  return record.flight
    ? { record: { ...next, waiting: merged(record.waiting, patch) } }
    : toChange(next, patch)
}

function answered<V extends Values>(record: EnvironmentRecord<V>, value: V): OneStep<V> {
  const known = {
    ...record,
    reading: false,
    value,
    flight: undefined,
    missed: without(record.missed, (key, wanted) => sameValue(value[key], wanted)),
  }
  return record.waiting ? toChange(known, record.waiting) : { record: known }
}

function failed<V extends Values>(record: EnvironmentRecord<V>): OneStep<V> {
  if (!record.flight) return { record: { ...record, reading: false, value: undefined } }
  const waiting = record.waiting
  const missed = without(
    merged(record.missed, record.flight),
    (key) => waiting !== undefined && Object.hasOwn(waiting, key),
  )
  const next = { ...record, flight: undefined, missed }
  return waiting ? toChange(next, waiting) : toRead(next)
}

export function stepEnvironments<V extends Values>(
  records: EnvironmentRecords<V>,
  event: EnvironmentEvent<V>,
): EnvironmentStep<V> {
  const next = new Map(records)
  const requests: EnvironmentRequest<V>[] = []
  const put = (id: string, { record, request }: OneStep<V>) => {
    next.set(id, record)
    if (request === "read") requests.push({ kind: "read", id, token: record.token })
    else if (request)
      requests.push({ kind: "change", id, token: record.token, patch: request })
  }
  switch (event.kind) {
    case "listed": {
      next.clear()
      for (const { id, online } of event.environments)
        put(id, listed(records.get(id), online))
      break
    }
    case "changed":
      for (const id of event.ids) {
        const record = records.get(id)
        if (record) put(id, changed(record, event.patch))
      }
      break
    case "answered":
    case "failed": {
      const record = records.get(event.id)
      if (!record || record.token !== event.token) return { records, requests }
      put(
        event.id,
        event.kind === "answered" ? answered(record, event.value) : failed(record),
      )
      break
    }
    case "read-again":
      for (const [id, record] of records)
        if (record.online && !record.value && !record.reading && !record.flight)
          put(id, toRead(record))
      break
  }
  return { records: next, requests }
}

export function shownValue<V extends Values>(
  record: EnvironmentRecord<V>,
): V | undefined {
  return record.value && { ...record.value, ...record.flight, ...record.waiting }
}

export type FieldReading<T> =
  | { readonly kind: "loading" }
  | { readonly kind: "offline" }
  | { readonly kind: "unread" }
  | { readonly kind: "same"; readonly value: T; readonly onlyHere: boolean }
  | { readonly kind: "different"; readonly ids: readonly string[] }

export function readField<V extends Values, K extends keyof V>(
  records: EnvironmentRecords<V>,
  target: string | undefined,
  field: K,
  reference: string,
): FieldReading<V[K]> {
  const online = [...records].filter(([, record]) => record.online)
  const chosen = target === undefined ? online : online.filter(([id]) => id === target)
  if (chosen.length === 0) return { kind: "offline" }
  const heldBy = (from: typeof online) =>
    from.flatMap(([id, record]) => {
      const value = shownValue(record)
      return value ? [{ id, value: value[field] }] : []
    })
  const held = heldBy(chosen)
  if (held.length === 0)
    return {
      kind: chosen.some(([, record]) => record.reading || record.flight)
        ? "loading"
        : "unread",
    }
  const base = held.find((each) => each.id === reference) ?? held[0]
  const ids = held
    .filter((each) => !sameValue(each.value, base.value))
    .map((each) => each.id)
  if (ids.length > 0) return { kind: "different", ids }
  const others =
    target === undefined ? [] : heldBy(online.filter(([id]) => id !== target))
  return {
    kind: "same",
    value: base.value,
    onlyHere:
      others.length > 0 && others.every((each) => !sameValue(each.value, base.value)),
  }
}

export function missedBy<V extends Values>(
  records: EnvironmentRecords<V>,
  target: string | undefined,
  field: keyof V,
): readonly string[] {
  return [...records]
    .filter(
      ([id, record]) =>
        (target === undefined || id === target) &&
        record.missed !== undefined &&
        Object.hasOwn(record.missed, field),
    )
    .map(([id]) => id)
}

export function unreadIn<V extends Values>(
  records: EnvironmentRecords<V>,
  target: string | undefined,
): readonly string[] {
  return [...records]
    .filter(
      ([id, record]) =>
        (target === undefined || id === target) &&
        record.online &&
        !record.value &&
        !record.reading &&
        !record.flight,
    )
    .map(([id]) => id)
}

function nameList(names: readonly string[]): string {
  if (names.length > 3) return `${names.length} environments`
  return names.length < 2
    ? names.join("")
    : `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`
}

export function environmentNote(
  reading: FieldReading<unknown>,
  missed: readonly string[],
  target: string | undefined,
  nameOf: (id: string) => string,
): string | undefined {
  const names = (ids: readonly string[]) => nameList(ids.map(nameOf))
  const notes: string[] = []
  if (reading.kind === "different") {
    const others = reading.ids.filter((id) => !missed.includes(id))
    if (others.length > 0) notes.push(`Different on ${names(others)}.`)
  } else if (reading.kind === "same" && reading.onlyHere && target !== undefined)
    notes.push(`Only on ${nameOf(target)}.`)
  else if (reading.kind === "offline" && target !== undefined && missed.length === 0)
    notes.push(`${nameOf(target)} is offline.`)
  if (missed.length > 0) notes.push(`${names(missed)} missed this change.`)
  return notes.length > 0 ? notes.join(" ") : undefined
}
