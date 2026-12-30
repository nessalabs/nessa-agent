import type { PermissionAsk } from "./permission-ask"
import { askChoices } from "./permission-choices"

interface Waiting {
  readonly permissions: readonly PermissionAsk[]
  readonly capabilities: { readonly permissions?: boolean; readonly steer?: boolean }
}

export interface SendEffect {
  readonly turnDown: readonly {
    readonly ask: PermissionAsk
    readonly optionId?: string
  }[]
  readonly steering: boolean
}

export function sendEffect(
  waiting: Waiting | undefined,
  send: {
    readonly answersAsk?: string | undefined
    readonly steering?: boolean | undefined
    readonly press?: unknown
    readonly leavesAsks?: boolean | undefined
  },
): SendEffect {
  if (send.press !== undefined) return { turnDown: [], steering: false }
  const steering = send.steering === true
  if (
    send.leavesAsks ||
    send.answersAsk !== undefined ||
    waiting?.capabilities.permissions !== true
  )
    return { turnDown: [], steering }
  const turnDown = waiting.permissions.map((ask) => {
    const deny = askChoices(ask).deny
    return deny ? { ask, optionId: deny.id } : { ask }
  })
  return turnDown.length === 0
    ? { turnDown, steering }
    : { turnDown, steering: waiting.capabilities.steer === true }
}
