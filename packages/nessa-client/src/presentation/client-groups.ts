import type { ProductMethods } from "../generated/product-methods.js"
import { productGroups, type pluginGroups } from "../generated/product-groups.js"
import type { OptionsOf, ParamsOf, Requester, ResultOf } from "../ports/requester.js"
import type { HealthResult } from "../protocol/types.js"

type AnyRequester = {
  request(method: string, params: unknown, options?: object): Promise<unknown>
}

type GroupTable = Readonly<
  Record<string, Readonly<Record<string, keyof ProductMethods & string>>>
>

type AnswerOf<M extends keyof ProductMethods> = M extends "server.health"
  ? HealthResult
  : ResultOf<ProductMethods, M>

export type GroupCall<M extends keyof ProductMethods> =
  Record<string, never> extends ParamsOf<ProductMethods, M>
    ? (
        params?: ParamsOf<ProductMethods, M>,
        options?: OptionsOf<ProductMethods, M>,
      ) => Promise<AnswerOf<M>>
    : (
        params: ParamsOf<ProductMethods, M>,
        options?: OptionsOf<ProductMethods, M>,
      ) => Promise<AnswerOf<M>>

export type GroupsOf<Table extends GroupTable> = {
  readonly [Group in keyof Table]: {
    readonly [Action in keyof Table[Group]]: GroupCall<Table[Group][Action]>
  }
}

export type ClientGroups = GroupsOf<typeof productGroups>

export type PluginGroups = GroupsOf<typeof pluginGroups>

const mapped = <From, To>(
  entries: Readonly<Record<string, From>>,
  to: (value: From) => To,
) =>
  Object.freeze(
    Object.fromEntries(Object.entries(entries).map(([key, value]) => [key, to(value)])),
  )

export function groupsOf<Table extends GroupTable>(
  table: Table,
  requester: Requester<ProductMethods>,
): GroupsOf<Table> {
  const calls = requester as unknown as AnyRequester
  const call =
    (method: string) =>
    (params: unknown = {}, options?: object) =>
      calls.request(method, params, options)
  return mapped(table, (actions) => mapped(actions, call)) as GroupsOf<Table>
}

export const clientGroups = (requester: Requester<ProductMethods>): ClientGroups =>
  groupsOf(productGroups, requester)
