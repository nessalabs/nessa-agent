import type { Repeat } from "./model/call.js"

export type MethodRules = {
  readonly changes: boolean
  readonly repeat: Repeat
  readonly requestId: boolean
  readonly errors?: readonly string[]
}

export type MethodTable = { readonly [method: string]: MethodRules }

const unlisted: MethodRules = Object.freeze({
  changes: true,
  repeat: "once",
  requestId: false,
})

export function methodRules(table: MethodTable, method: string): MethodRules {
  return Object.hasOwn(table, method) ? table[method] : unlisted
}
