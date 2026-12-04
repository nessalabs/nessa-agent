export interface BoardOwner {
  readonly kind: "person" | "group"
  readonly id: string
}

const prefix = "shared:"

export function sharedBoard(owner: BoardOwner, gatewayId: string): string {
  return `${prefix}${owner.kind}:${encodeURIComponent(owner.id)}@${gatewayId}`
}

export function sharedBoardOf(
  board: string,
): { readonly owner: BoardOwner; readonly gatewayId: string } | undefined {
  if (!board.startsWith(prefix)) return undefined
  const rest = board.slice(prefix.length)
  const at = rest.indexOf("@")
  const colon = rest.indexOf(":")
  if (at < 0 || colon < 0 || colon > at) return undefined
  const kind = rest.slice(0, colon)
  if (kind !== "person" && kind !== "group") return undefined
  return {
    owner: { kind, id: decodeURIComponent(rest.slice(colon + 1, at)) },
    gatewayId: rest.slice(at + 1),
  }
}
