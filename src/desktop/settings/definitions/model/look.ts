import type { DefinitionKind, DefinitionLook, Ref } from "./definition"

export const hues = {
  coral: 28,
  amber: 72,
  lime: 122,
  green: 158,
  teal: 196,
  sky: 240,
  violet: 292,
  pink: 352,
} as const
export type Hue = keyof typeof hues
export const hueNames = Object.keys(hues) as readonly Hue[]

export const shapes = [
  "round",
  "ghost",
  "cat",
  "box",
  "flower",
  "star",
  "cloud",
  "heart",
  "drop",
  "pill",
  "gem",
  "spark",
] as const
export type Shape = (typeof shapes)[number]

export const icons = [
  "review",
  "news",
  "test",
  "words",
  "look",
  "logs",
  "data",
  "write",
  "list",
  "build",
  "picture",
  "table",
  "find",
  "book",
] as const
export type Icon = (typeof icons)[number]

export interface Look {
  readonly hue: Hue
  readonly shape: Shape
  readonly icon: Icon
}

const iconWords: readonly (readonly [Icon, RegExp])[] = [
  ["review", /review|check|audit|verify/],
  ["test", /test|tdd|experiment/],
  ["news", /release|changelog|announce|news/],
  ["table", /table|sheet|xlsx|csv/],
  ["data", /data|sql|migrat|storage/],
  ["logs", /log|debug|terminal|shell/],
  ["picture", /image|picture|screenshot|photo|svg/],
  ["look", /design|ui|style|look|anim/],
  ["find", /find|search|explor|research/],
  ["list", /triage|issue|plan|list|task/],
  ["build", /build|deploy|package|install/],
  ["write", /write|draft|edit|doc/],
  ["words", /talk|word|explain|grill|chat/],
]

function numberOf(name: string): number {
  let sum = 0
  for (const each of name) sum = (sum * 31 + (each.codePointAt(0) ?? 0)) >>> 0
  return sum
}

const known = <T extends string>(all: readonly T[], word: string | undefined) =>
  all.find((each) => each === word)

export function lookOf({ kind, name }: Ref, own?: DefinitionLook): Look {
  const at = numberOf(name)
  const usual: Look = {
    hue: hueNames[at % hueNames.length],
    shape: shapes[at % shapes.length],
    icon: iconWords.find(([, words]) => words.test(name))?.[0] ?? "book",
  }
  return {
    hue: known(hueNames, own?.color) ?? usual.hue,
    shape: (kind === "agent" && known(shapes, own?.picture)) || usual.shape,
    icon: (kind === "skill" && known(icons, own?.picture)) || usual.icon,
  }
}

export const lookToKeep = (kind: DefinitionKind, look: Look): DefinitionLook => ({
  color: look.hue,
  picture: kind === "agent" ? look.shape : look.icon,
})
