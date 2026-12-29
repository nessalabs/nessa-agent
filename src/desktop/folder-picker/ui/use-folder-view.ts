import { useCallback, useEffect, useRef, useState } from "react"
import type {
  FolderPlace,
  FoundFolders,
  MachineFoldersSource,
} from "../application/ports"
import {
  freshName,
  listedAt,
  listingKey,
  openFrom,
  pickIn,
  shownFolder,
  spotOf,
  trailFrom,
  typedPath,
  visit,
  type FolderEntry,
  type FolderRefusal,
  type FolderTrail,
  type Listed,
} from "../model/folder-view"

export const searchRestMs = 200

export interface NewFolder {
  readonly machineId: string
  readonly parent: string
  readonly first: string
  readonly name: string
  readonly making: boolean
  readonly refused: FolderRefusal | null
}

export interface TypedPath {
  readonly text: string
  readonly going: boolean
  readonly refused: FolderRefusal | null
}

export type Places =
  | { readonly kind: "loading" }
  | { readonly kind: "ready"; readonly items: readonly FolderPlace[] }
  | { readonly kind: "refused"; readonly why: FolderRefusal }

export type Found =
  | { readonly kind: "looking"; readonly last: FoundFolders | null }
  | ({ readonly kind: "found" } & FoundFolders)
  | { readonly kind: "refused"; readonly why: FolderRefusal }

export function useFolderView(
  source: MachineFoldersSource,
  start: { readonly machineId: string; readonly path?: string },
) {
  const [machineId, setMachineId] = useState(start.machineId)
  const [trail, showTrail] = useState<FolderTrail | null>(
    start.path === undefined ? null : trailFrom(start.machineId, start.path),
  )
  const trailNow = useRef(trail)
  const setTrail = useCallback((next: FolderTrail) => {
    trailNow.current = next
    showTrail(next)
  }, [])
  const [places, setPlaces] = useState<ReadonlyMap<string, Places>>(new Map())
  const [listings, setListings] = useState<ReadonlyMap<string, Listed>>(new Map())
  const [words, setWords] = useState("")
  const [found, setFound] = useState<Found | null>(null)
  const [fresh, showFresh] = useState<NewFolder | null>(null)
  const freshNow = useRef<NewFolder | null>(null)
  const setFresh = (next: NewFolder | null) => {
    freshNow.current = next
    showFresh(next)
  }
  const [typed, showTyped] = useState<TypedPath | null>(null)
  const typedNow = useRef<TypedPath | null>(null)
  const setTyped = (next: TypedPath | null) => {
    typedNow.current = next
    showTyped(next)
  }
  const settling = useRef<Promise<boolean> | null>(null)
  const asked = useRef(new Map<string, number>())
  const live = useRef(true)
  useEffect(() => {
    live.current = true
    return () => {
      live.current = false
    }
  }, [])

  const read = useCallback(
    (on: string, path: string) => {
      const key = listingKey(on, path)
      const turn = (asked.current.get(key) ?? 0) + 1
      asked.current.set(key, turn)
      setListings((all) =>
        all.get(key)?.kind === "ready" ? all : new Map(all).set(key, { kind: "loading" }),
      )
      void source.list(on, path).then((answer) => {
        if (!live.current || asked.current.get(key) !== turn) return
        setListings((all) =>
          new Map(all).set(
            key,
            answer.ok
              ? { kind: "ready", listing: answer.value }
              : { kind: "refused", why: answer.why },
          ),
        )
      })
    },
    [source],
  )

  const readPlaces = useCallback(
    (on: string) => {
      setPlaces((all) => new Map(all).set(on, { kind: "loading" }))
      void source.places(on).then((answer) => {
        if (!live.current) return
        setPlaces((all) =>
          new Map(all).set(
            on,
            answer.ok
              ? { kind: "ready", items: answer.value }
              : { kind: "refused", why: answer.why },
          ),
        )
      })
    },
    [source],
  )

  const here = places.get(machineId)
  const home = here?.kind === "ready" ? here.items[0]?.path : undefined
  const spot = trail === null ? null : spotOf(trail)

  useEffect(() => {
    if (here === undefined) readPlaces(machineId)
  }, [here, machineId, readPlaces])

  useEffect(() => {
    if (home === undefined || spot?.machineId === machineId) return
    const all = trailNow.current
    setTrail(all === null ? trailFrom(machineId, home) : visit(all, machineId, home))
  }, [home, machineId, setTrail, spot?.machineId])

  useEffect(() => {
    if (spot === null) return
    for (const path of spot.pick === null ? spot.columns : [...spot.columns, spot.pick])
      if (!asked.current.has(listingKey(spot.machineId, path))) read(spot.machineId, path)
  }, [spot, read])

  const sought = words.trim()
  const [tries, setTries] = useState(0)
  useEffect(() => {
    if (sought === "" || home === undefined) {
      setFound(null)
      return
    }
    let wanted = true
    setFound((now) => ({
      kind: "looking",
      last:
        now?.kind === "found"
          ? { entries: now.entries, more: now.more }
          : now?.kind === "looking"
            ? now.last
            : null,
    }))
    const rest = setTimeout(() => {
      void source.search(machineId, home, sought).then((answer) => {
        if (!wanted) return
        setFound(
          answer.ok
            ? { kind: "found", ...answer.value }
            : { kind: "refused", why: answer.why },
        )
      })
    }, searchRestMs)
    return () => {
      wanted = false
      clearTimeout(rest)
    }
  }, [sought, home, machineId, source, tries])

  const makeFolder = async (naming: NewFolder, enter: boolean): Promise<boolean> => {
    const { machineId: on, parent } = naming
    setFresh({ ...naming, making: true, refused: null })
    const answer = await source.create(on, parent, naming.name.trim() || naming.first)
    settling.current = null
    if (!live.current) return false
    if (!answer.ok) {
      setFresh({ ...naming, making: false, refused: answer.why })
      return false
    }
    const entry: FolderEntry = answer.value
    const key = listingKey(on, parent)
    setListings((all) => {
      const listed = all.get(key)
      return listed?.kind === "ready"
        ? new Map(all).set(key, {
            kind: "ready",
            listing: {
              ...listed.listing,
              entries: [...listed.listing.entries, entry].sort((left, right) =>
                left.name.toLowerCase() < right.name.toLowerCase() ? -1 : 1,
              ),
            },
          })
        : all
    })
    setFresh(null)
    const now = trailNow.current
    if (now) setTrail(enter ? openFrom(now, parent, entry) : pickIn(now, parent, entry))
    read(on, parent)
    return true
  }

  const settle = (enter = false): Promise<boolean> => {
    const naming = freshNow.current
    if (naming === null) return Promise.resolve(true)
    settling.current ??= makeFolder(naming, enter)
    return settling.current
  }

  const onceNamed = (go: () => void) => {
    if (freshNow.current === null) go()
    else
      void settle().then((named) => {
        if (named && live.current) go()
      })
  }

  const goTyped = async (): Promise<string | null> => {
    const asking = typedNow.current
    if (asking === null || asking.going) return null
    const path = typedPath(asking.text, home)
    if (path === null) {
      setTyped(null)
      return null
    }
    const going = { ...asking, going: true, refused: null }
    setTyped(going)
    const answer = await source.list(machineId, path)
    if (!live.current || typedNow.current !== going) return null
    if (!answer.ok) {
      setTyped({ ...asking, refused: answer.why })
      return null
    }
    const listing = answer.value
    const key = listingKey(machineId, listing.path)
    asked.current.set(key, (asked.current.get(key) ?? 0) + 1)
    setListings((all) => new Map(all).set(key, { kind: "ready", listing }))
    setTyped(null)
    setWords("")
    const now = trailNow.current
    setTrail(
      now === null
        ? trailFrom(machineId, listing.path)
        : visit(now, machineId, listing.path),
    )
    return listing.path
  }

  const move = (next: (now: FolderTrail) => FolderTrail) =>
    onceNamed(() => {
      setTyped(null)
      const now = trailNow.current
      const moved = now && next(now)
      if (moved === null || moved === now) return
      setTrail(moved)
      setMachineId(spotOf(moved).machineId)
    })

  const startFolder = () => {
    if (spot === null || freshNow.current !== null) return
    const parent = shownFolder(spot)
    const listing = listedAt(listings, spot.machineId, parent)
    if (listing === undefined) return
    const first = freshName(listing.entries)
    setTyped(null)
    setWords("")
    setFresh({
      machineId: spot.machineId,
      parent,
      first,
      name: first,
      making: false,
      refused: null,
    })
  }

  const dropFolder = () => {
    if (settling.current === null) setFresh(null)
  }

  return {
    machineId,
    home,
    chooseMachine: (id: string) =>
      onceNamed(() => {
        setTyped(null)
        setWords("")
        setMachineId(id)
      }),
    places: here ?? ({ kind: "loading" } as const),
    placesRoom: Math.max(
      0,
      ...[...places.values()].map((each) =>
        each.kind === "ready" ? each.items.length : 0,
      ),
    ),
    trail,
    spot: spot?.machineId === machineId ? spot : null,
    listings,
    words,
    setWords,
    search: (next: string) =>
      onceNamed(() => {
        setTyped(null)
        setWords(next)
      }),
    typed,
    startPath: (text: string) =>
      onceNamed(() => setTyped({ text, going: false, refused: null })),
    typePath: (text: string) => {
      if (typedNow.current?.going === false)
        setTyped({ text, going: false, refused: null })
    },
    dropPath: () => setTyped(null),
    goTyped,
    found,
    fresh,
    startFolder,
    nameFolder: (name: string) => {
      const naming = freshNow.current
      if (naming && settling.current === null)
        setFresh({ ...naming, name, refused: null })
    },
    settle,
    dropFolder,
    move,
    again: () => {
      if (here?.kind === "refused") readPlaces(machineId)
      if (found?.kind === "refused") setTries((so) => so + 1)
      if (spot?.machineId !== machineId) return
      for (const path of spot.columns) read(machineId, path)
      if (spot.pick !== null) read(machineId, spot.pick)
    },
  }
}

export type FolderViewHeld = ReturnType<typeof useFolderView>
