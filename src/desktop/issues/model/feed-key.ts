import { parseQualifiedId, qualifyEntityId } from "../../workspace/model/gateway-id"

const every = "issues:every"

export function everyProject(gatewayId: string): string {
  return qualifyEntityId(gatewayId, every)
}

export function isEveryProject(key: string): boolean {
  return parseQualifiedId(key).rawId === every
}
