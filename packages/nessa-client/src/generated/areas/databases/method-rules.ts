/* eslint-disable */
/* Generated from protocol/product/method-facts.json. Do not edit. */
import type { ProductMethodRule } from "../shared/method-rules.js"

export const areaMethodRules: { readonly [method: string]: ProductMethodRule } = {
  "databases.list": {
    changes: false,
    repeat: "safe",
    requestId: false,
    answeredWithin: { ms: 40000 },
  },
  "databases.listTables": {
    changes: false,
    repeat: "safe",
    requestId: false,
    answeredWithin: { ms: 40000 },
  },
  "databases.listRows": {
    changes: false,
    repeat: "safe",
    requestId: false,
    answeredWithin: { ms: 40000 },
  },
  "databases.setBack": {
    changes: true,
    repeat: "remembered",
    requestId: true,
    answeredWithin: { ms: 60000 },
  },
}
