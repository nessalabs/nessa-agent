import { appName } from "../../installed-apps/model/app-name"

export interface AppActor {
  readonly id: string
  readonly person?: string
}

export function appActorName(
  actor: AppActor,
  nameOf?: (personId: string) => string,
): string {
  const person = actor.person === undefined ? undefined : nameOf?.(actor.person)
  return `${appName(actor.id)} for ${person ?? "you"}`
}
