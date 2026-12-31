/* eslint-disable */
/* Generated from protocol/product/manifest.json. Do not edit. */
import type {
  DatabasesListParams,
  DatabasesListResult,
  DatabasesListRowsParams,
  DatabasesListRowsResult,
  DatabasesListTablesParams,
  DatabasesListTablesResult,
} from "./types.js"

export interface AreaMethods {
  "databases.list": {
    params: DatabasesListParams
    result: DatabasesListResult
    errors:
      | "session_not_found"
      | "session_works_elsewhere"
      | "database_not_answered"
      | "databases_busy"
  }
  "databases.listTables": {
    params: DatabasesListTablesParams
    result: DatabasesListTablesResult
    errors:
      | "session_not_found"
      | "session_works_elsewhere"
      | "database_gone"
      | "database_is_another"
      | "database_elsewhere"
      | "database_query_refused"
      | "database_too_slow"
      | "database_unreachable"
      | "database_sign_in_refused"
      | "database_not_answered"
      | "database_question_replaced"
      | "databases_busy"
  }
  "databases.listRows": {
    params: DatabasesListRowsParams
    result: DatabasesListRowsResult
    errors:
      | "session_not_found"
      | "session_works_elsewhere"
      | "database_gone"
      | "database_is_another"
      | "database_elsewhere"
      | "database_table_not_found"
      | "database_query_refused"
      | "database_too_slow"
      | "database_unreachable"
      | "database_sign_in_refused"
      | "database_not_answered"
      | "database_question_replaced"
      | "databases_busy"
  }
}

export const areaMethodNames = {
  DatabasesList: "databases.list",
  DatabasesListTables: "databases.listTables",
  DatabasesListRows: "databases.listRows",
} as const
export const areaReadyMethods = [
  "databases.list",
  "databases.listTables",
  "databases.listRows",
] as const
export const areaMethodGrants = {
  "databases.list": "terminals.manage",
  "databases.listTables": "terminals.manage",
  "databases.listRows": "terminals.manage",
} as const
export const areaEventNames = {} as const
