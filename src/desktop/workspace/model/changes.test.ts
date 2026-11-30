import { describe, expect, it } from "vitest"
import {
  earlierGuide,
  filesToAsk,
  noChanges,
  notInTheGuide,
  reviewMark,
  reviewedPaths,
  shownGuide,
  shownText,
  stepChanges,
  type ChangeGuide,
  type ChangeListing,
  type ChangesEvent,
  type ChangesState,
  type ChangedFile,
  type FileAnswer,
  type GuideAnswer,
} from "./changes"

function mulberry32(seed: number) {
  let a = seed >>> 0
  return () => {
    a = (a + 0x6d2b79f5) >>> 0
    let t = a
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

type Step = (state: ChangesState, event: ChangesEvent) => ChangesState
type Root = "A" | "B"

const path = "src/f.ts"

function fileOf(version: string): ChangedFile {
  return {
    path,
    oldPath: null,
    status: "modified",
    additions: 1,
    deletions: 1,
    binary: false,
    oldBlob: "base",
    newBlob: version,
    largeStamp: null,
  }
}

function listingOf(root: Root, version: string): ChangeListing {
  return {
    state: "ready",
    version,
    root,
    repository: { name: root, branch: "work", baseRef: "origin/main", baseCommit: "c0" },
    files: [fileOf(version)],
    totals: { files: 1, additions: 1, deletions: 1 },
    truncated: false,
  }
}

function guideFor(version: string): ChangeGuide {
  return {
    overview: { title: version, summary: "", points: [], flow: { unchanged: "same" } },
    parts: [{ title: "One", body: "", files: [{ path, lines: { start: 1, end: 2 } }] }],
  }
}

interface World {
  root: Root
  moved: boolean
  disk: Record<Root, number>
  written: Record<Root, string | null>
  seq: number
  lists: { seq: number; listing: ChangeListing }[]
  guides: { seq: number; answer: GuideAnswer }[]
  files: { version: string; answer: FileAnswer }[]
  listShown: number
  guideShown: number
}

const versionOf = (w: World, root: Root) => `${root}${w.disk[root]}`

function run(step: Step, seed: number, actions: number): string | null {
  const random = mulberry32(seed)
  const pick = <T>(items: readonly T[]): T => items[Math.floor(random() * items.length)]
  const w: World = {
    root: "A",
    moved: false,
    disk: { A: 0, B: 0 },
    written: { A: null, B: null },
    seq: 0,
    lists: [],
    guides: [],
    files: [],
    listShown: 0,
    guideShown: 0,
  }
  let state = noChanges

  const refresh = () => {
    w.seq += 1
    state = step(state, { kind: "read", seq: w.seq })
    w.lists.push({ seq: w.seq, listing: listingOf(w.root, versionOf(w, w.root)) })
    const written = w.written[w.root]
    w.guides.push({
      seq: w.seq,
      answer: {
        root: w.root,
        guide: written ? guideFor(written) : null,
        version: written,
      },
    })
  }

  const check = (): string | null => {
    const listing = state.listing
    for (const [file, text] of state.texts) {
      if (listing?.state !== "ready") return "DiffIsShownVersion: texts without a listing"
      if (text.state === "ready" && text.newText !== listing.version)
        return "DiffIsShownVersion: a diff of another version is shown"
      if (
        text.state === "loading" &&
        !w.files.some((each) => each.version === listing.version)
      )
        return `NoStuckLoading: ${file} loading with nothing on its way`
      if (text.state === "stale" && !w.lists.some((each) => each.seq === state.issued))
        return `NoStuckLoading: ${file} stale with no listing on its way`
    }
    const shown = shownGuide(state)
    if (shown) {
      if (listing?.state !== "ready" || state.guide?.root !== listing.root)
        return "GuideForShownRoot: a guide for another repository is shown"
      if (shown.current && state.guide.version !== listing.version)
        return "GuideCurrentIsReal: called current for another version"
    }
    return null
  }

  for (let n = 0; n < actions; n += 1) {
    const moves: (() => void)[] = [
      () => {
        const root = pick<Root>(["A", "B"])
        w.disk[root] = 1 - w.disk[root]
      },
      refresh,
      () => {
        w.written[w.root] = versionOf(w, w.root)
      },
    ]
    if (!w.moved)
      moves.push(() => {
        w.moved = true
        w.root = "B"
      })
    if (w.lists.length > 0)
      moves.push(() => {
        const answer = pick(w.lists)
        w.lists = w.lists.filter((each) => each !== answer)
        const before = state.listing
        state = step(state, { kind: "listed", seq: answer.seq, listing: answer.listing })
        if (state.listing !== before && state.listing === answer.listing) {
          if (answer.seq < w.listShown) throw new Error("NeverOlder")
          w.listShown = answer.seq
        }
      })
    if (w.lists.length > 0)
      moves.push(() => {
        const answer = pick(w.lists)
        w.lists = w.lists.filter((each) => each !== answer)
        state = step(state, {
          kind: "listFailed",
          seq: answer.seq,
          message: "git failed",
        })
      })
    if (w.guides.length > 0)
      moves.push(() => {
        const answer = pick(w.guides)
        w.guides = w.guides.filter((each) => each !== answer)
        const before = state.guide
        state = step(state, { kind: "guideRead", seq: answer.seq, answer: answer.answer })
        if (state.guide !== before && state.guide === answer.answer) {
          if (answer.seq < w.guideShown) throw new Error("GuideNeverOlder")
          w.guideShown = answer.seq
        }
      })
    const listing = state.listing
    if (listing?.state === "ready" && filesToAsk(state, [path]).length > 0)
      moves.push(() => {
        state = step(state, {
          kind: "fileAsked",
          version: listing.version,
          paths: [path],
        })
        const disk = versionOf(w, listing.root as Root)
        w.files.push({
          version: listing.version,
          answer:
            disk === listing.version
              ? { state: "ready", oldText: "base", newText: disk }
              : { state: "changed" },
        })
      })
    if (w.files.length > 0)
      moves.push(() => {
        const answer = pick(w.files)
        w.files = w.files.filter((each) => each !== answer)
        state = step(state, {
          kind: "fileRead",
          version: answer.version,
          path,
          answer: answer.answer,
        })
        if (state.texts.get(path)?.state === "stale") refresh()
      })
    try {
      pick(moves)()
    } catch (error) {
      return (error as Error).message
    }
    const broken = check()
    if (broken) return broken
  }
  return null
}

function holds(step: Step): string | null {
  for (let seed = 1; seed <= 400; seed += 1) {
    const broken = run(step, seed, 60)
    if (broken) return `seed ${seed}: ${broken}`
  }
  return null
}

describe("the changes store replays the ChangeVersions and ChangeGuideView models", () => {
  it("holds every rule over answers in any order", () => {
    expect(holds(stepChanges)).toBeNull()
  })

  it("breaks NeverOlder when listings apply in arrival order", () => {
    const step: Step = (state, event) =>
      event.kind === "listed"
        ? stepChanges(state, { ...event, seq: state.issued })
        : stepChanges(state, event)
    expect(holds(step)).toMatch(/NeverOlder/)
  })

  it("breaks DiffIsShownVersion when file sides survive a new version", () => {
    const step: Step = (state, event) => {
      const next = stepChanges(state, event)
      if (event.kind !== "listed" || next === state) return next
      const ready = [...state.texts].filter(([, text]) => text.state === "ready")
      return { ...next, texts: new Map([...next.texts, ...ready]) }
    }
    expect(holds(step)).toMatch(/DiffIsShownVersion/)
  })

  it("breaks DiffIsShownVersion when a file answer for another version applies", () => {
    const step: Step = (state, event) =>
      event.kind === "fileRead" && state.listing?.state === "ready"
        ? stepChanges(state, { ...event, version: state.listing.version })
        : stepChanges(state, event)
    expect(holds(step)).toMatch(/DiffIsShownVersion/)
  })

  it("breaks NoStuckLoading when a stale file survives the same version", () => {
    const step: Step = (state, event) => {
      const next = stepChanges(state, event)
      if (event.kind !== "listed" || next === state) return next
      const texts = new Map(next.texts)
      for (const [file, text] of state.texts)
        if (text.state === "stale") texts.set(file, text)
      return { ...next, texts }
    }
    expect(holds(step)).toMatch(/NoStuckLoading/)
  })

  it("breaks GuideNeverOlder when guides apply in arrival order", () => {
    const step: Step = (state, event) =>
      event.kind === "guideRead"
        ? stepChanges(state, { ...event, seq: state.guideIssued })
        : stepChanges(state, event)
    expect(holds(step)).toMatch(/GuideNeverOlder/)
  })
})

describe("the store's answers", () => {
  const ready = listingOf("A", "A0")
  const listed = (state: ChangesState, seq: number, listing: ChangeListing) =>
    stepChanges(stepChanges(state, { kind: "read", seq }), {
      kind: "listed",
      seq,
      listing,
    })

  it("keeps a guide that arrives before its listing and shows it once the root matches", () => {
    let state = stepChanges(noChanges, { kind: "read", seq: 1 })
    state = stepChanges(state, {
      kind: "guideRead",
      seq: 1,
      answer: { root: "A", guide: guideFor("A0"), version: "A0" },
    })
    expect(shownGuide(state)).toBeNull()
    state = stepChanges(state, { kind: "listed", seq: 1, listing: ready })
    expect(shownGuide(state)?.current).toBe(true)
    state = listed(state, 2, listingOf("B", "B0"))
    expect(shownGuide(state)).toBeNull()
  })

  it("shows the loading state for a stale file and asks for it again after the next listing", () => {
    let state = listed(noChanges, 1, ready)
    state = stepChanges(state, { kind: "fileAsked", version: "A0", paths: [path] })
    state = stepChanges(state, {
      kind: "fileRead",
      version: "A0",
      path,
      answer: { state: "changed" },
    })
    expect(shownText(state.texts.get(path))).toEqual({ state: "loading" })
    expect(filesToAsk(state, [path])).toEqual([])
    state = listed(state, 2, ready)
    expect(filesToAsk(state, [path])).toEqual([path])
  })

  it("keeps a failed listing's last answer and says why", () => {
    let state = listed(noChanges, 1, ready)
    state = stepChanges(state, { kind: "read", seq: 2 })
    state = stepChanges(state, { kind: "listFailed", seq: 2, message: "git failed" })
    expect(state.listing).toBe(ready)
    expect(state.failure).toBe("git failed")
  })
})

describe("a submodule row", () => {
  it("shows as binary and is never read", () => {
    const sub: ChangedFile = { ...fileOf("c1"), path: "vendor/lib", status: "submodule" }
    const ready: ChangeListing = {
      ...(listingOf("A", "A0") as Extract<ChangeListing, { state: "ready" }>),
      files: [sub],
    }
    let state = stepChanges(noChanges, { kind: "read", seq: 1 })
    state = stepChanges(state, { kind: "listed", seq: 1, listing: ready })
    state = stepChanges(state, {
      kind: "fileAsked",
      version: "A0",
      paths: ["vendor/lib"],
    })
    expect(state.texts.get("vendor/lib")).toEqual({ state: "binary" })
  })
})

describe("a read that fails", () => {
  it("turns a stale file into an error that a later listing clears", () => {
    const ready = listingOf("A", "A0")
    let state = stepChanges(noChanges, { kind: "read", seq: 1 })
    state = stepChanges(state, { kind: "listed", seq: 1, listing: ready })
    state = stepChanges(state, { kind: "fileAsked", version: "A0", paths: [path] })
    state = stepChanges(state, {
      kind: "fileRead",
      version: "A0",
      path,
      answer: { state: "changed" },
    })
    state = stepChanges(state, { kind: "read", seq: 2 })
    state = stepChanges(state, { kind: "listFailed", seq: 2, message: "git failed" })
    expect(shownText(state.texts.get(path))).toEqual({
      state: "error",
      message: "git failed",
      retry: true,
    })
    state = stepChanges(state, { kind: "read", seq: 3 })
    state = stepChanges(state, { kind: "listed", seq: 3, listing: ready })
    expect(filesToAsk(state, [path])).toEqual([path])
  })

  it("shows a missing base without asking again for the same version", () => {
    const ready = listingOf("A", "A0")
    let state = stepChanges(noChanges, { kind: "read", seq: 1 })
    state = stepChanges(state, { kind: "listed", seq: 1, listing: ready })
    state = stepChanges(state, { kind: "fileAsked", version: "A0", paths: [path] })
    state = stepChanges(state, {
      kind: "fileRead",
      version: "A0",
      path,
      answer: { state: "missing" },
    })
    expect(shownText(state.texts.get(path))).toMatchObject({
      state: "error",
      retry: false,
    })
    state = stepChanges(state, { kind: "read", seq: 2 })
    state = stepChanges(state, { kind: "listed", seq: 2, listing: ready })
    expect(filesToAsk(state, [path])).toEqual([])
  })
})

describe("a guide written for an earlier version", () => {
  const file = (name: string): ChangedFile => ({ ...fileOf("v"), path: name })

  it("ignores line ranges, drops files no longer changed and lists the rest as not in the guide", () => {
    const guide: ChangeGuide = {
      overview: { title: "t", summary: "", points: [], flow: { unchanged: "same" } },
      parts: [
        {
          title: "One",
          body: "",
          files: [{ path: "a.ts", lines: { start: 1, end: 3 } }, { path: "gone.ts" }],
        },
      ],
      smaller: {
        summary: "tidy",
        groups: [{ label: "Docs", files: [{ path: "gone.md" }] }],
      },
    }
    expect(earlierGuide(guide, [file("a.ts"), file("b.ts")])).toEqual({
      overview: guide.overview,
      parts: [{ title: "One", body: "", files: [{ path: "a.ts" }] }],
      smaller: {
        summary: "tidy",
        groups: [{ label: notInTheGuide, files: [{ path: "b.ts" }] }],
      },
    })
  })
})

describe("reviewed marks replay the ChangeReviewMarks model", () => {
  type Key = (gateway: string, root: string, file: ChangedFile) => string
  const roots = ["/a", "/b"] as const

  function marksHold(key: Key): string | null {
    for (let seed = 1; seed <= 400; seed += 1) {
      const random = mulberry32(seed)
      const old = { "/a": 0, "/b": 0 }
      const now = { "/a": 0, "/b": 0 }
      let root: (typeof roots)[number] = "/a"
      const listingNow = (): ChangeListing => ({
        ...(listingOf("A", "v") as Extract<ChangeListing, { state: "ready" }>),
        root,
        files: [{ ...fileOf(`n${now[root]}`), oldBlob: `o${old[root]}` }],
      })
      let shown = listingNow()
      const marks = new Set<string>()
      const truth = new Set<string>()
      const diff = (listing: ChangeListing) =>
        listing.state === "ready"
          ? `${listing.root} ${listing.files[0].oldBlob} ${listing.files[0].newBlob}`
          : ""
      for (let n = 0; n < 40; n += 1) {
        const r = roots[Math.floor(random() * 2)]
        const move = Math.floor(random() * 6)
        if (move === 0) now[r] = 1 - now[r]
        else if (move === 1) old[r] = 1 - old[r]
        else if (move === 2) root = "/b"
        else if (move === 3) shown = listingNow()
        else if (shown.state === "ready") {
          const k = key("local", shown.root, shown.files[0])
          if (move === 4) {
            marks.add(k)
            truth.add(diff(shown))
          } else if (marks.has(k)) {
            marks.delete(k)
            truth.delete(diff(shown))
          }
        }
        const reviewed = [...marks].some(
          (mark) =>
            shown.state === "ready" && mark === key("local", shown.root, shown.files[0]),
        )
        if (reviewed && !truth.has(diff(shown))) return `seed ${seed}: MarkIsForItsDiff`
      }
    }
    return null
  }

  it("counts a file reviewed only at the diff that was marked", () => {
    expect(marksHold(reviewMark)).toBeNull()
  })

  it("breaks MarkIsForItsDiff when marks are counted by path alone", () => {
    expect(marksHold((_, __, file) => file.path)).toMatch(/MarkIsForItsDiff/)
  })

  it("breaks MarkIsForItsDiff when marks are keyed by the working-tree side alone", () => {
    expect(
      marksHold((g, r, file) => JSON.stringify([g, r, file.path, file.newBlob])),
    ).toMatch(/MarkIsForItsDiff/)
  })

  it("breaks MarkIsForItsDiff when marks are keyed without the repository", () => {
    expect(
      marksHold((g, _, file) =>
        JSON.stringify([g, file.path, file.oldBlob, file.newBlob]),
      ),
    ).toMatch(/MarkIsForItsDiff/)
  })

  it("reads the shown listing's reviewed paths from the marks", () => {
    const listing = listingOf("A", "A0")
    const file = (listing as Extract<ChangeListing, { state: "ready" }>).files[0]
    const marks = new Set([reviewMark("local", "A", file)])
    expect([...reviewedPaths(marks, "local", listing)]).toEqual([path])
    expect([...reviewedPaths(marks, "other", listing)]).toEqual([])
    expect([...reviewedPaths(marks, "local", listingOf("A", "A1"))]).toEqual([])
  })
})
