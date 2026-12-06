import { parseQualifiedId } from "../../workspace/model/gateway-id"

export interface BoardOwner {
  readonly kind: "person" | "group"
  readonly id: string
}

const prefix = "shared:"

export function sharedBoard(
  owner: BoardOwner,
  gatewayId: string,
  project?: string,
): string {
  const key = `${prefix}${owner.kind}:${encodeURIComponent(owner.id)}@${encodeURIComponent(gatewayId)}`
  return project === undefined ? key : `${key}#${encodeURIComponent(project)}`
}

export function sharedBoardOf(board: string):
  | {
      readonly owner: BoardOwner
      readonly gatewayId: string
      readonly project?: string
    }
  | undefined {
  if (!board.startsWith(prefix)) return undefined
  const hash = board.indexOf("#")
  const rest = board.slice(prefix.length, hash < 0 ? undefined : hash)
  const at = rest.indexOf("@")
  const colon = rest.indexOf(":")
  if (at < 0 || colon < 0 || colon > at) return undefined
  const kind = rest.slice(0, colon)
  if (kind !== "person" && kind !== "group") return undefined
  return {
    owner: { kind, id: decodeURIComponent(rest.slice(colon + 1, at)) },
    gatewayId: decodeURIComponent(rest.slice(at + 1)),
    ...(hash < 0 ? {} : { project: decodeURIComponent(board.slice(hash + 1)) }),
  }
}

export function boardGateway(board: string): string {
  return sharedBoardOf(board)?.gatewayId ?? parseQualifiedId(board).gatewayId
}
