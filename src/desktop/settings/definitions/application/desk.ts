import type { DefinitionsGetResult } from "@nessa/client/internal"
import type { Ref } from "../model/definition"
import type { Look } from "../model/look"
import type { ToSave } from "./ports"

export type OneTab = "text" | "skills" | "versions" | "turns"

export type Place =
  | { readonly at: "list" }
  | { readonly at: "one"; readonly ref: Ref; readonly tab: OneTab }
  | { readonly at: "new"; readonly ref: Ref; readonly look: Look }

export interface Draft {
  readonly description: string
  readonly body: string
}

export interface VersionText {
  readonly about: DefinitionsGetResult
  readonly file: string
  readonly header: string
  readonly body: string
}

export interface Asked {
  readonly draft: Draft
  readonly what: ToSave
  readonly useIt: boolean
}

export interface Work {
  readonly draft: Draft
  readonly from?: {
    readonly version: number
    readonly latest: number
    readonly text: VersionText
  }
  readonly unanswered?: Asked
  readonly landed?: number
}

export interface OnDesk {
  readonly place: Place
  readonly work?: Work
  readonly acting: number
}

export interface Desk {
  read(): OnDesk
  subscribe(listener: () => void): () => void
  go(place: Place): void
  keep(work: Work | undefined): void
  during<T>(work: () => Promise<T>): Promise<T>
  shownBy(readAgain: () => Promise<void>): () => void
  readAgain(): Promise<void>
}

export function newDesk(): Desk {
  let now: OnDesk = { place: { at: "list" }, acting: 0 }
  let reader: (() => Promise<void>) | undefined
  const listeners = new Set<() => void>()
  const change = (next: Partial<OnDesk>) => {
    now = { ...now, ...next }
    for (const listener of listeners) listener()
  }
  return {
    read: () => now,
    subscribe(listener) {
      listeners.add(listener)
      return () => void listeners.delete(listener)
    },
    go: (place) => change({ place }),
    keep: (work) => change({ work }),
    async during(work) {
      change({ acting: now.acting + 1 })
      try {
        return await work()
      } finally {
        change({ acting: now.acting - 1 })
      }
    },
    shownBy(readAgain) {
      reader = readAgain
      return () => {
        if (reader === readAgain) reader = undefined
      }
    },
    readAgain: async () => reader?.(),
  }
}
