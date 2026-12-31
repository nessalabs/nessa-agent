import type { Repeat } from "./model/call.js"

export type MethodRules = {
  readonly changes: boolean
  readonly repeat: Repeat
  readonly requestId: boolean
}

export type MethodTable = { readonly [method: string]: MethodRules }

const unlisted: MethodRules = Object.freeze({
  changes: true,
  repeat: "once",
  requestId: false,
})

export type ListsCode = (method: string, code: string) => boolean

export const codesListed =
  (
    errors: { readonly [method: string]: readonly string[] },
    sharedRefusals: readonly string[],
  ): ListsCode =>
  (method, code) =>
    !Object.hasOwn(errors, method) ||
    errors[method].includes(code) ||
    sharedRefusals.includes(code)

export function methodRules(table: MethodTable, method: string): MethodRules {
  return Object.hasOwn(table, method) ? table[method] : unlisted
}
