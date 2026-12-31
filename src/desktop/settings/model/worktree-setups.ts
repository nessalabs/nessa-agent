import { LONGEST_COMMAND_BYTES, MOST_COMMANDS } from "./generated/setup-limits"

export interface RepositorySetup {
  readonly folder: string
  readonly commands: readonly string[]
  readonly isOn: boolean
}

export interface RepositorySetups {
  readonly setups: readonly RepositorySetup[]
  readonly areMore: boolean
}

const partsOf = (folder: string) => folder.split(/[\\/]/).filter((part) => part !== "")

export function setupNames(
  setups: readonly Pick<RepositorySetup, "folder">[],
): readonly string[] {
  const last = setups.map(({ folder }) => partsOf(folder).at(-1) ?? folder)
  return setups.map(({ folder }, at) => {
    const isAlone = last.filter((each) => each === last[at]).length === 1
    return isAlone ? (last[at] ?? folder) : partsOf(folder).slice(-2).join("/")
  })
}

export type WrittenCommands =
  | { readonly kind: "commands"; readonly commands: readonly string[] }
  | { readonly kind: "none" }
  | { readonly kind: "too-many" }
  | { readonly kind: "too-long" }

export function writtenCommands(text: string): WrittenCommands {
  const commands = text
    .split(/\r\n|\r|\n/)
    .map((line) => line.trim())
    .filter((line) => line !== "")
  if (commands.length === 0) return { kind: "none" }
  if (commands.length > MOST_COMMANDS) return { kind: "too-many" }
  const encoder = new TextEncoder()
  if (commands.some((each) => encoder.encode(each).length > LONGEST_COMMAND_BYTES))
    return { kind: "too-long" }
  return { kind: "commands", commands }
}
