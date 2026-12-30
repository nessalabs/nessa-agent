/* eslint-disable */
/* Generated from protocol/product/method-facts.json. Do not edit. */
import type { ProductMethodRule } from "../shared/method-rules.js"

export const areaMethodRules: { readonly [method: string]: ProductMethodRule } = {
  "databases.list": {
    changes: false,
    repeat: "safe",
    requestId: false,
    errors: [
      "session_not_found",
      "session_works_elsewhere",
      "database_not_answered",
      "databases_busy",
    ],
    answeredWithin: { ms: 40000 },
  },
  "databases.listTables": {
    changes: false,
    repeat: "safe",
    requestId: false,
    errors: [
      "session_not_found",
      "session_works_elsewhere",
      "database_gone",
      "database_is_another",
      "database_elsewhere",
      "database_query_refused",
      "database_too_slow",
      "database_unreachable",
      "database_sign_in_refused",
      "database_not_answered",
      "database_question_replaced",
      "databases_busy",
    ],
    answeredWithin: { ms: 40000 },
  },
  "databases.listRows": {
    changes: false,
    repeat: "safe",
    requestId: false,
    errors: [
      "session_not_found",
      "session_works_elsewhere",
      "database_gone",
      "database_is_another",
      "database_elsewhere",
      "database_table_not_found",
      "database_query_refused",
      "database_too_slow",
      "database_unreachable",
      "database_sign_in_refused",
      "database_not_answered",
      "database_question_replaced",
      "databases_busy",
    ],
    answeredWithin: { ms: 40000 },
  },
}
