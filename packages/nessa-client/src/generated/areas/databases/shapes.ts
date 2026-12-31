/* eslint-disable */
/* Generated from protocol/product/v1.json and manifest.json. Do not edit. */
export type AreaShapeName =
  | "Database"
  | "DatabaseCell"
  | "DatabaseColumn"
  | "DatabaseColumnTarget"
  | "DatabaseCopies"
  | "DatabaseCopy"
  | "DatabaseCopyMissing"
  | "DatabaseEngine"
  | "DatabaseTable"
  | "DatabasesListResult"
  | "DatabasesListRowsResult"
  | "DatabasesListTablesResult"
  | "DatabasesSetBackResult"
export const areaShapeSources: Readonly<Record<AreaShapeName, string>> = {
  Database:
    '{"type":["object"],"additionalProperties":false,"properties":{"source":{"type":["string"],"minLength":1,"maxLength":4400},"engine":{"$ref":"DatabaseEngine"},"name":{"type":["string"],"maxLength":1024},"host":{"type":["string"],"maxLength":1024},"port":{"type":["integer"],"minimum":0,"maximum":65535},"isHere":{"type":["boolean"]}},"required":["source","engine","name","isHere"]}',
  DatabaseCell:
    '{"type":["object"],"additionalProperties":false,"properties":{"text":{"type":["string"],"maxLength":2000},"isCut":{"type":["boolean"]}},"required":[]}',
  DatabaseColumn:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"maxLength":1024},"kind":{"type":["string"],"maxLength":1024},"isKey":{"type":["boolean"]},"pointsTo":{"$ref":"DatabaseColumnTarget"}},"required":["name","isKey"]}',
  DatabaseColumnTarget:
    '{"type":["object"],"additionalProperties":false,"properties":{"schema":{"type":["string"],"maxLength":1024},"table":{"type":["string"],"maxLength":1024},"column":{"type":["string"],"maxLength":1024}},"required":["table","column"]}',
  DatabaseCopies:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":50,"items":{"$ref":"DatabaseCopy"}},"hasMore":{"type":["boolean"]}},"required":["items","hasMore"]}',
  DatabaseCopy:
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"type":["string"],"minLength":1,"maxLength":4400},"source":{"type":["string"],"minLength":1,"maxLength":4400},"name":{"type":["string"],"minLength":1,"maxLength":63},"missing":{"$ref":"DatabaseCopyMissing"},"canSetBack":{"type":["boolean"]}},"required":["path","canSetBack"]}',
  DatabaseCopyMissing:
    '{"type":["string"],"enum":["in_use","too_large","too_slow","no_room","not_ignored","not_looked_for","address","failed","server_off","not_allowed","no_program","shared"]}',
  DatabaseEngine: '{"type":["string"],"enum":["postgres","sqlite"]}',
  DatabaseTable:
    '{"type":["object"],"additionalProperties":false,"properties":{"schema":{"type":["string"],"maxLength":1024},"name":{"type":["string"],"minLength":1,"maxLength":1024}},"required":["name"]}',
  DatabasesListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":50,"items":{"$ref":"Database"}},"hasMore":{"type":["boolean"]},"copies":{"$ref":"DatabaseCopies"}},"required":["items","hasMore"]}',
  DatabasesListRowsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"columns":{"type":["array"],"maxItems":250,"items":{"$ref":"DatabaseColumn"}},"items":{"type":["array"],"maxItems":200,"items":{"type":["array"],"maxItems":250,"items":{"$ref":"DatabaseCell"}}},"hasMore":{"type":["boolean"]},"canGoOn":{"type":["boolean"]},"sql":{"type":["string"],"maxLength":16384}},"required":["columns","items","hasMore","canGoOn","sql"]}',
  DatabasesListTablesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":1000,"items":{"$ref":"DatabaseTable"}},"hasMore":{"type":["boolean"]}},"required":["items","hasMore"]}',
  DatabasesSetBackResult:
    '{"type":["object"],"additionalProperties":false,"properties":{},"required":[]}',
}
export const areaEventPayloads: Readonly<Record<string, readonly string[] | null>> = {}
export const areaMethodResults: Readonly<Record<string, readonly string[]>> = {
  "databases.list": ["DatabasesListResult"],
  "databases.listTables": ["DatabasesListTablesResult"],
  "databases.listRows": ["DatabasesListRowsResult"],
  "databases.setBack": ["DatabasesSetBackResult"],
}
export const areaMethodChanges = {} as const
export const areaMethodErrors: Readonly<Record<string, readonly string[]>> = {
  "databases.list": [
    "session_not_found",
    "session_works_elsewhere",
    "database_not_answered",
    "databases_busy",
  ],
  "databases.listTables": [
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
  "databases.listRows": [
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
  "databases.setBack": [
    "session_not_found",
    "session_works_elsewhere",
    "session_is_working",
    "database_copy_not_found",
    "database_there_now",
    "database_not_ignored",
    "database_in_use",
    "database_too_large",
    "database_no_room",
    "database_too_slow",
    "database_unreachable",
  ],
}
