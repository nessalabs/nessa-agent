/* eslint-disable */
/* Generated from protocol/product/manifest.json. Do not edit. */
import type {
  DatabasesListParams,
  DatabasesListResult,
  DatabasesListRowsParams,
  DatabasesListRowsResult,
  DatabasesListTablesParams,
  DatabasesListTablesResult,
  DatabasesSetBackParams,
  DatabasesSetBackResult,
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
  "databases.setBack": {
    params: Omit<DatabasesSetBackParams, "requestId">
    result: DatabasesSetBackResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_works_elsewhere"
      | "session_is_working"
      | "database_copy_not_found"
      | "database_there_now"
      | "database_not_ignored"
      | "database_in_use"
      | "database_too_large"
      | "database_no_room"
      | "database_too_slow"
      | "database_unreachable"
  }
}

export const areaMethodNames = {
  DatabasesList: "databases.list",
  DatabasesListTables: "databases.listTables",
  DatabasesListRows: "databases.listRows",
  DatabasesSetBack: "databases.setBack",
} as const
export const areaReadyMethods = [
  "databases.list",
  "databases.listTables",
  "databases.listRows",
  "databases.setBack",
] as const
export const areaMethodGrants = {
  "databases.list": "terminals.manage",
  "databases.listTables": "terminals.manage",
  "databases.listRows": "terminals.manage",
  "databases.setBack": "terminals.manage",
} as const
export const areaEventNames = {} as const
