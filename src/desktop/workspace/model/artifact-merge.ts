export type ArtifactBlocks = readonly string[]

export function artifactBlocks(text: string): ArtifactBlocks {
  const blocks: string[] = []
  let start = 0
  for (const match of text.matchAll(/\n{2,}/g)) {
    const end = (match.index ?? 0) + match[0].length
    blocks.push(text.slice(start, end))
    start = end
  }
  if (start < text.length) blocks.push(text.slice(start))
  return blocks
}

const contentOf = (block: string) => block.replace(/\n+$/, "")

export interface KeptBlocks {
  readonly mine: string
  readonly theirs: string
}

export type ArtifactMergeChunk =
  | { readonly kind: "same"; readonly blocks: ArtifactBlocks }
  | {
      readonly kind: "conflict"
      readonly base: ArtifactBlocks
      readonly mine: ArtifactBlocks
      readonly theirs: ArtifactBlocks
      readonly choice: "mine" | "theirs" | undefined
    }

export interface ArtifactMerge {
  readonly chunks: readonly ArtifactMergeChunk[]
  readonly kept: readonly KeptBlocks[]
}

function matches(
  fromBlocks: ArtifactBlocks,
  toBlocks: ArtifactBlocks,
): readonly (number | undefined)[] {
  const from = fromBlocks.map(contentOf)
  const to = toBlocks.map(contentOf)
  const rows = from.length
  const columns = to.length
  const lengths = new Int32Array((rows + 1) * (columns + 1))
  const length = (i: number, j: number) => lengths[i * (columns + 1) + j] ?? 0
  for (let i = rows - 1; i >= 0; i -= 1)
    for (let j = columns - 1; j >= 0; j -= 1)
      lengths[i * (columns + 1) + j] =
        from[i] === to[j]
          ? length(i + 1, j + 1) + 1
          : Math.max(length(i + 1, j), length(i, j + 1))
  const found: (number | undefined)[] = new Array<number | undefined>(rows).fill(
    undefined,
  )
  let i = 0
  let j = 0
  while (i < rows && j < columns) {
    if (from[i] === to[j]) {
      found[i] = j
      i += 1
      j += 1
    } else if (length(i + 1, j) >= length(i, j + 1)) i += 1
    else j += 1
  }
  return found
}

interface Region {
  readonly base: ArtifactBlocks
  readonly mine: ArtifactBlocks
  readonly theirs: ArtifactBlocks
  readonly stable: boolean
}

function regions(base: ArtifactBlocks, mine: ArtifactBlocks, theirs: ArtifactBlocks) {
  const toMine = matches(base, mine)
  const toTheirs = matches(base, theirs)
  const found: Region[] = []
  let o = 0
  let a = 0
  let b = 0
  while (o < base.length || a < mine.length || b < theirs.length) {
    let run = 0
    while (
      o + run < base.length &&
      toMine[o + run] === a + run &&
      toTheirs[o + run] === b + run
    )
      run += 1
    if (run > 0) {
      found.push({
        base: base.slice(o, o + run),
        mine: mine.slice(a, a + run),
        theirs: theirs.slice(b, b + run),
        stable: true,
      })
      o += run
      a += run
      b += run
      continue
    }
    let next = o
    while (
      next < base.length &&
      (toMine[next] === undefined || toTheirs[next] === undefined)
    )
      next += 1
    const mineEnd = (next < base.length ? toMine[next] : undefined) ?? mine.length
    const theirsEnd = (next < base.length ? toTheirs[next] : undefined) ?? theirs.length
    found.push({
      base: base.slice(o, next),
      mine: mine.slice(a, mineEnd),
      theirs: theirs.slice(b, theirsEnd),
      stable: false,
    })
    o = next
    a = mineEnd
    b = theirsEnd
  }
  return found
}

interface Hunk {
  readonly start: number
  readonly end: number
  readonly blocks: ArtifactBlocks
}

function hunks(base: ArtifactBlocks, side: ArtifactBlocks): readonly Hunk[] {
  const found = matches(base, side)
  const list: Hunk[] = []
  let o = 0
  let t = 0
  const pairs = [
    ...found.flatMap((to, from) => (to === undefined ? [] : [[from, to] as const])),
    [base.length, side.length] as const,
  ]
  for (const [from, to] of pairs) {
    const blocks = side.slice(t, to)
    if (from - o === blocks.length)
      blocks.forEach((block, at) =>
        list.push({ start: o + at, end: o + at + 1, blocks: [block] }),
      )
    else if (from > o || to > t) list.push({ start: o, end: from, blocks })
    o = from + 1
    t = to + 1
  }
  return list
}

const sameHunk = (a: Hunk, b: Hunk) =>
  a.start === b.start && a.end === b.end && keyOf(a.blocks) === keyOf(b.blocks)

function clash(a: Hunk, b: Hunk): boolean {
  if (a.start === a.end && b.start === b.end) return a.start === b.start
  if (a.start === a.end) return a.start > b.start && a.start < b.end
  if (b.start === b.end) return b.start > a.start && b.start < a.end
  return a.start < b.end && b.start < a.end
}

function applied(base: ArtifactBlocks, from: number, to: number, list: readonly Hunk[]) {
  const out: string[] = []
  let at = from
  for (const hunk of [...list].sort((a, b) => a.start - b.start || a.end - b.end)) {
    out.push(...base.slice(at, hunk.start), ...hunk.blocks)
    at = hunk.end
  }
  out.push(...base.slice(at, to))
  return out
}

function keptOver(
  base: ArtifactBlocks,
  pieces: readonly {
    readonly start: number
    readonly end: number
    readonly blocks: ArtifactBlocks
  }[],
  kept: readonly KeptBlocks[],
): readonly KeptBlocks[] {
  return kept.filter((entry) =>
    pieces.some(
      (piece) =>
        keyOf(base.slice(piece.start, piece.end)) === entry.theirs &&
        (entry.theirs !== "" || keyOf(piece.blocks) === entry.mine),
    ),
  )
}

function sideBySide(
  region: Region,
  kept: readonly KeptBlocks[],
  stillKept: KeptBlocks[],
): ArtifactMergeChunk[] {
  const mine = hunks(region.base, region.mine)
  const theirs = hunks(region.base, region.theirs).filter(
    (b) => !mine.some((a) => sameHunk(a, b)),
  )
  const all = [
    ...mine.map((hunk) => ({ hunk, side: "mine" as const })),
    ...theirs.map((hunk) => ({ hunk, side: "theirs" as const })),
  ].sort((a, b) => a.hunk.start - b.hunk.start || a.hunk.end - b.hunk.end)
  const groups: { start: number; end: number; members: typeof all }[] = []
  for (const entry of all) {
    const last = groups.at(-1)
    if (last && last.members.some((member) => clash(member.hunk, entry.hunk))) {
      last.members.push(entry)
      last.end = Math.max(last.end, entry.hunk.end)
    } else groups.push({ start: entry.hunk.start, end: entry.hunk.end, members: [entry] })
  }
  const chunks: ArtifactMergeChunk[] = []
  let at = 0
  const push = (blocks: ArtifactBlocks) => {
    if (blocks.length > 0) chunks.push({ kind: "same", blocks })
  }
  for (const group of groups) {
    push(region.base.slice(at, group.start))
    const sides = new Set(group.members.map((member) => member.side))
    const hunksOf = (side: "mine" | "theirs") =>
      group.members.filter((member) => member.side === side).map((member) => member.hunk)
    if (sides.size === 1) {
      const side = sides.has("mine") ? "mine" : "theirs"
      const blocks = applied(region.base, group.start, group.end, hunksOf(side))
      push(blocks)
      if (side === "mine")
        stillKept.push(
          ...keptOver(
            region.base,
            [...hunksOf("mine"), { start: group.start, end: group.end, blocks }],
            kept,
          ),
        )
    } else
      chunks.push({
        kind: "conflict",
        base: region.base.slice(group.start, group.end),
        mine: applied(region.base, group.start, group.end, hunksOf("mine")),
        theirs: applied(region.base, group.start, group.end, hunksOf("theirs")),
        choice: undefined,
      })
    at = group.end
  }
  push(region.base.slice(at))
  return chunks
}

const keyOf = (blocks: ArtifactBlocks) => blocks.map(contentOf).join("\n\n")

export function mergeArtifact(
  base: string,
  mine: string,
  theirs: string,
  kept: readonly KeptBlocks[],
): ArtifactMerge {
  const chunks: ArtifactMergeChunk[] = []
  const stillKept: KeptBlocks[] = []
  const same = (blocks: ArtifactBlocks) => {
    if (blocks.length === 0) return
    const last = chunks.at(-1)
    if (last?.kind === "same")
      chunks[chunks.length - 1] = { kind: "same", blocks: [...last.blocks, ...blocks] }
    else chunks.push({ kind: "same", blocks })
  }
  for (const region of regions(
    artifactBlocks(base),
    artifactBlocks(mine),
    artifactBlocks(theirs),
  )) {
    const o = keyOf(region.base)
    const a = keyOf(region.mine)
    const b = keyOf(region.theirs)
    if (region.stable || a === o) same(region.theirs)
    else if (b === o) {
      same(region.mine)
      stillKept.push(
        ...keptOver(
          region.base,
          [
            ...hunks(region.base, region.mine),
            { start: 0, end: region.base.length, blocks: region.mine },
          ],
          kept,
        ),
      )
    } else if (a === b) same(region.mine)
    else
      for (const chunk of sideBySide(region, kept, stillKept)) {
        if (chunk.kind === "same") same(chunk.blocks)
        else chunks.push(chunk)
      }
  }
  return { chunks, kept: [...new Set(stillKept)] }
}

export function mergeConflicts(merge: ArtifactMerge): number {
  return merge.chunks.filter((chunk) => chunk.kind === "conflict" && !chunk.choice).length
}

export function settleConflict(
  merge: ArtifactMerge,
  index: number,
  choice: "mine" | "theirs",
): ArtifactMerge {
  const chunk = merge.chunks[index]
  if (chunk?.kind !== "conflict" || chunk.choice) return merge
  const chunks = merge.chunks.map((entry, at) =>
    at === index ? { ...chunk, choice } : entry,
  )
  const kept =
    choice === "mine"
      ? [...merge.kept, { mine: keyOf(chunk.mine), theirs: keyOf(chunk.theirs) }]
      : merge.kept
  return { chunks, kept }
}

export function joinBlocks(blocks: ArtifactBlocks): string {
  return blocks
    .map((block, at) =>
      at < blocks.length - 1 && !block.endsWith("\n\n")
        ? `${block.replace(/\n*$/, "")}\n\n`
        : block,
    )
    .join("")
}

export function chunkBlocks(chunk: ArtifactMergeChunk): ArtifactBlocks {
  if (chunk.kind === "same") return chunk.blocks
  return chunk.choice === "theirs" ? chunk.theirs : chunk.mine
}

export function mergedText(merge: ArtifactMerge): string {
  return joinBlocks(merge.chunks.flatMap(chunkBlocks))
}
