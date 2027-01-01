import { titleOf, type DefinitionKind, type Saved } from "./definition"

export type Show = "all" | DefinitionKind
export type Sort = "changed" | "used" | "name"

export interface Asked {
  readonly words: string
  readonly show: Show
  readonly sort: Sort
  readonly putAway: boolean
}

export const everything: Asked = {
  words: "",
  show: "all",
  sort: "changed",
  putAway: false,
}

const byName = (a: Saved, b: Saved) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0)

const orders: Readonly<Record<Sort, (a: Saved, b: Saved) => number>> = {
  changed: (a, b) => b.changedAtMs - a.changedAtMs || byName(a, b),
  used: (a, b) => b.turns - a.turns || byName(a, b),
  name: byName,
}

export function matches(
  words: string,
  item: Pick<Saved, "name" | "description">,
): boolean {
  const wanted = words.trim().toLowerCase()
  return (
    wanted === "" ||
    `${titleOf(item.name)}\n${item.name}\n${item.description}`
      .toLowerCase()
      .includes(wanted)
  )
}

export function listed(all: readonly Saved[], asked: Asked): readonly Saved[] {
  return all
    .filter(
      (item) =>
        item.archived === asked.putAway &&
        (asked.show === "all" || asked.show === item.kind) &&
        matches(asked.words, item),
    )
    .sort(orders[asked.sort])
}

const cardsAtFirst = 6
const cardsAtMost = 12

export interface Part {
  readonly kind: DefinitionKind
  readonly count: number
  readonly looks: "cards" | "rows"
  readonly items: readonly Saved[]
}

export function partOf(
  rows: readonly Saved[],
  kind: DefinitionKind,
  asked: Asked,
): Part | undefined {
  const own = rows.filter((item) => item.kind === kind)
  if (own.length === 0) return undefined
  const whole = asked.show === kind || asked.words.trim() !== ""
  const looks = whole && own.length > cardsAtMost ? "rows" : "cards"
  return {
    kind,
    count: own.length,
    looks,
    items: whole ? own : own.slice(0, cardsAtFirst),
  }
}
