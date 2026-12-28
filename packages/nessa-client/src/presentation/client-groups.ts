import type { ProductMethods } from "../generated/product-methods.js"
import { productGroups, type pluginGroups } from "../generated/product-groups.js"
import type { OptionsOf, ParamsOf, Requester, ResultOf } from "../ports/requester.js"

type AnyRequester = {
  request(method: string, params: unknown, options?: object): Promise<unknown>
}

type GroupTable = Readonly<
  Record<string, Readonly<Record<string, keyof ProductMethods & string>>>
>

export type GroupCall<M extends keyof ProductMethods> =
  Record<string, never> extends ParamsOf<ProductMethods, M>
    ? (
        params?: ParamsOf<ProductMethods, M>,
        options?: OptionsOf<ProductMethods, M>,
      ) => Promise<ResultOf<ProductMethods, M>>
    : (
        params: ParamsOf<ProductMethods, M>,
        options?: OptionsOf<ProductMethods, M>,
      ) => Promise<ResultOf<ProductMethods, M>>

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

type Table = Readonly<Record<string, object>>

export const together = <Groups extends Table, Follows extends Table>(
  groups: Groups,
  follows: Follows,
) =>
  Object.fromEntries(
    Object.entries(groups).map(([name, calls]) => [
      name,
      Object.hasOwn(follows, name)
        ? Object.freeze({ ...calls, ...follows[name] })
        : calls,
    ]),
  ) as Groups & Follows
