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

export interface AppRecordsApi {
  list(params?: AppRecordListParams): Promise<AppRecordListResult>
  read(params: AppRecordReadParams): Promise<AppRecordReadResult>
  write(params: AppRecordWriteParams): Promise<AppRecordWriteResult>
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
