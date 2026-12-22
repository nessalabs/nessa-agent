import type { CopiesSource } from "../../application/ports"
import { artifactRefKey, sameArtifactRef } from "../../model/artifact-ref"
import type {
  CopiesChange,
  CopiesStanding,
  CopyComputer,
  CopyingState,
  CopyRow,
  CopyState,
  CopyStates,
} from "../../model/copies"
import { CloudRefused } from "../../model/refusal"
import { pageOf, standIn, type StandInPorts } from "./stand-in"

export interface CopySeed {
  readonly row: Omit<CopyRow, "size">
  readonly text: string
  readonly state?: Exclude<CopyState, "off">
}

export interface CopiesSeed {
  readonly keeping: boolean
  readonly locked: boolean
  readonly computers: readonly Omit<CopyComputer, "copies" | "copiedAt">[]
  readonly artifacts: readonly CopySeed[]
}

const rowsAtOnce = 50
const encoder = new TextEncoder()

export interface InMemoryCopies extends CopiesSource {
  readonly isKeeping: () => boolean
}

export function inMemoryCopies(seed: CopiesSeed, ports: StandInPorts): InMemoryCopies {
  let keeping = seed.keeping
  const states = new Map<string, Exclude<CopyState, "off">>(
    seed.artifacts.map(({ row, state }) => [
      artifactRefKey(row.artifact),
      state ?? "copied",
    ]),
  )
  const stateOf = (key: string): CopyState =>
    keeping ? (states.get(key) ?? "only_here") : "off"
  const seedStateOf = (each: CopySeed) => stateOf(artifactRefKey(each.row.artifact))
  const rowOf = ({ row, text }: CopySeed): CopyRow => ({
    ...row,
    size: encoder.encode(text).byteLength,
  })
  const copiedOn = (computerId: string) =>
    seed.artifacts.filter(
      (each) => each.row.computerId === computerId && seedStateOf(each) === "copied",
    )
  const standing = (): CopiesStanding => {
    const count = (state: CopyState) =>
      seed.artifacts.filter((each) => seedStateOf(each) === state).length
    const waiting = count("waiting")
    const copied = seed.artifacts.filter((each) => seedStateOf(each) === "copied")
    return {
      state: copyingState(keeping, waiting),
      waiting,
      copied: copied.length,
      onlyHere: count("only_here"),
      failed: count("failed"),
      ...newestCopy(copied),
      computers: seed.computers.map((computer) => {
        const own = copiedOn(computer.computerId)
        return { ...computer, copies: own.length, ...newestCopy(own) }
      }),
    }
  }
  const part = standIn<CopiesChange>(ports, (change) => {
    if (seed.locked) throw new CloudRefused({ kind: "locked" })
    if (change.kind === "keep_all") {
      keeping = change.on
      return
    }
    const key = artifactRefKey(change.artifact)
    if (!states.has(key)) throw new CloudRefused({ kind: "gone" })
    if (states.get(key) === "not_copyable" || !keeping)
      throw new CloudRefused({ kind: "not_allowed" })
    states.set(key, change.on ? "copied" : "only_here")
  })
  return {
    isKeeping: () => keeping,
    standing: () => part.answer(standing),
    statesOf: (artifacts) =>
      part.answer(
        (): CopyStates =>
          new Map(
            artifacts.map((artifact) => {
              const key = artifactRefKey(artifact)
              return [key, stateOf(key)]
            }),
          ),
      ),
    rows: (computerId, after) =>
      part.answer(() => {
        const { items, next } = pageOf(copiedOn(computerId), rowsAtOnce, after)
        return { rows: items.map(rowOf), ...(next ? { next } : {}) }
      }),
    open: (artifact) =>
      part.answer(() => {
        if (seed.locked) throw new CloudRefused({ kind: "locked" })
        const found = seed.artifacts.find((each) =>
          sameArtifactRef(each.row.artifact, artifact),
        )
        if (!found || seedStateOf(found) !== "copied")
          throw new CloudRefused({ kind: "gone" })
        return { row: rowOf(found), bytes: encoder.encode(found.text) }
      }),
    change: part.change,
    follow: part.follow,
  }
}

function copyingState(keeping: boolean, waiting: number): CopyingState {
  if (!keeping) return "off"
  return waiting > 0 ? "copying" : "up_to_date"
}

function newestCopy(copies: readonly CopySeed[]): { readonly copiedAt?: number } {
  return copies.length === 0
    ? {}
    : { copiedAt: Math.max(...copies.map((each) => each.row.copiedAt)) }
}
