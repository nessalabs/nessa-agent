import type { Provider } from "../../settings/model/rented-machines"

export interface AskedFolder {
  readonly machine: string
  readonly path: string
}

export interface PickedFolder extends AskedFolder {
  readonly machineName: string
}

export interface PickedModel extends AskedModel {
  readonly name: string
  readonly agent: string
}

export interface AskedModel {
  readonly provider: string
  readonly modelId: string
  readonly level?: string
}

type AccountService = Provider["id"]

const accountServices: Readonly<Record<AccountService, AccountService>> = {
  boat: "boat",
  modal: "modal",
  lambda: "lambda",
}

export interface PickedAccess {
  readonly to: AskedAccess
}

export interface PickedAccount {
  readonly service: AccountService
}

export type AppPick =
  | {
      readonly kind: "folder"
      readonly asks?: string
      readonly start?: AskedFolder
      readonly here?: boolean
    }
  | { readonly kind: "model"; readonly value?: AskedModel }
  | { readonly kind: "account"; readonly service: AccountService }
  | { readonly kind: "access"; readonly to: AskedAccess }

export type AskedAccess = "messages"

export const longestAsk = 200
const longestPart = 4_096

const fields = (value: unknown): Record<string, unknown> | undefined =>
  typeof value === "object" && value !== null && !Array.isArray(value)
    ? (value as Record<string, unknown>)
    : undefined

const onlyHas = (given: Record<string, unknown>, names: readonly string[]): boolean =>
  Object.entries(given).every(
    ([name, value]) => value === undefined || names.includes(name),
  )

const isText = (value: unknown, longest = longestPart): value is string =>
  typeof value === "string" && value.trim().length > 0 && value.length <= longest

function folderOf(value: unknown): AskedFolder | undefined {
  const given = fields(value)
  return given &&
    onlyHas(given, ["machine", "path"]) &&
    isText(given.machine) &&
    isText(given.path)
    ? { machine: given.machine, path: given.path }
    : undefined
}

function modelOf(value: unknown): AskedModel | undefined {
  const given = fields(value)
  if (
    !given ||
    !onlyHas(given, ["provider", "modelId", "level"]) ||
    !isText(given.provider) ||
    !isText(given.modelId)
  )
    return undefined
  const { provider, modelId, level } = given
  if (level === undefined) return { provider, modelId }
  return isText(level) ? { provider, modelId, level } : undefined
}

export function pickAskOf(params: unknown): AppPick | undefined {
  const given = fields(params)
  if (given?.kind === "folder" && onlyHas(given, ["kind", "asks", "start", "here"])) {
    const start = given.start === undefined ? undefined : folderOf(given.start)
    if (given.start !== undefined && start === undefined) return undefined
    const { asks, here } = given
    if (here !== undefined && typeof here !== "boolean") return undefined
    if (asks !== undefined && !isText(asks, longestAsk)) return undefined
    return {
      kind: "folder",
      ...(asks === undefined ? {} : { asks: asks.trim() }),
      ...(start === undefined ? {} : { start }),
      ...(here === undefined ? {} : { here }),
    }
  }
  if (given?.kind === "model" && onlyHas(given, ["kind", "value"])) {
    const value = given.value === undefined ? undefined : modelOf(given.value)
    if (given.value !== undefined && value === undefined) return undefined
    return { kind: "model", ...(value === undefined ? {} : { value }) }
  }
  if (given?.kind === "account" && onlyHas(given, ["kind", "service"])) {
    const service = Object.values(accountServices).find((each) => each === given.service)
    return service === undefined ? undefined : { kind: "account", service }
  }
  if (given?.kind === "access" && onlyHas(given, ["kind", "to"]))
    return given.to === "messages" ? { kind: "access", to: given.to } : undefined
  return undefined
}
