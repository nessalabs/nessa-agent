import type { RpcRequester } from "../application/session-port.js"
import {
  ProductMethod,
  type AppRecordDeleteParams,
  type AppRecordDeleteResult,
  type AppRecordListParams,
  type AppRecordListResult,
  type AppRecordReadParams,
  type AppRecordReadResult,
  type AppRecordWriteParams,
  type AppRecordWriteResult,
} from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

/**
 * The records an installed app keeps on its gateway, on the app's own session.
 * Each method rejects with a `NessaRpcError`; a write or delete whose key holds
 * another revision than `ifRevision` is refused `app_record_conflict`.
 */
export interface AppRecordsApi {
  /** List records in the order they were last written, a page at a time. */
  list(params?: AppRecordListParams): Promise<AppRecordListResult>
  /** Read one record; `record` is absent when the key holds none. */
  read(params: AppRecordReadParams): Promise<AppRecordReadResult>
  /** Keep a value, as JSON text, at a key. */
  write(params: AppRecordWriteParams): Promise<AppRecordWriteResult>
  /** Delete one record; `deleted` is false when the key held none. */
  delete(params: AppRecordDeleteParams): Promise<AppRecordDeleteResult>
}

export function createAppRecordsApi(port: RpcRequester): AppRecordsApi {
  const session = checkedRequests(port)
  return {
    list: async (params = {}) =>
      (await session.request(ProductMethod.RecordList, params)) as AppRecordListResult,
    read: async (params) =>
      (await session.request(ProductMethod.RecordRead, params)) as AppRecordReadResult,
    write: async (params) =>
      (await session.request(ProductMethod.RecordWrite, params)) as AppRecordWriteResult,
    delete: async (params) =>
      (await session.request(
        ProductMethod.RecordDelete,
        params,
      )) as AppRecordDeleteResult,
  }
}
