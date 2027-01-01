import type { ServiceRefusal } from "./service"

export type Answered<Value> =
  | { readonly ok: true; readonly value: Value }
  | { readonly ok: false; readonly why: ServiceRefusal }
