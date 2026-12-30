import type { Service, ServiceAct, ServiceRefusal } from "./service"

export interface ServiceList {
  readonly asked: number
  readonly services: readonly Service[] | undefined
  readonly unread: ServiceRefusal | undefined
  readonly acts: Readonly<Record<string, ServiceAct>>
  readonly refused: Readonly<Record<string, ServiceRefusal>>
}

export type ServiceListEvent =
  | { readonly kind: "asked"; readonly ask: number }
  | {
      readonly kind: "listed"
      readonly ask: number
      readonly services: readonly Service[]
    }
  | { readonly kind: "unread"; readonly ask: number; readonly why: ServiceRefusal }
  | { readonly kind: "acted"; readonly serviceId: string; readonly act: ServiceAct }
  | {
      readonly kind: "answered"
      readonly serviceId: string
      readonly why?: ServiceRefusal
    }

export const newServiceList: ServiceList = {
  asked: 0,
  services: undefined,
  unread: undefined,
  acts: {},
  refused: {},
}

function without<Value>(
  all: Readonly<Record<string, Value>>,
  key: string,
): Readonly<Record<string, Value>> {
  return Object.fromEntries(Object.entries(all).filter(([each]) => each !== key))
}

function onlyOf<Value>(
  all: Readonly<Record<string, Value>>,
  services: readonly Service[],
): Readonly<Record<string, Value>> {
  const listed = new Set(services.map(({ serviceId }) => serviceId))
  return Object.fromEntries(Object.entries(all).filter(([key]) => listed.has(key)))
}

export function serviceList(list: ServiceList, event: ServiceListEvent): ServiceList {
  switch (event.kind) {
    case "asked":
      return event.ask > list.asked ? { ...list, asked: event.ask } : list
    case "listed":
      return event.ask === list.asked
        ? {
            ...list,
            services: event.services,
            unread: undefined,
            refused: onlyOf(list.refused, event.services),
          }
        : list
    case "unread":
      return event.ask === list.asked ? { ...list, unread: event.why } : list
    case "acted":
      return Object.hasOwn(list.acts, event.serviceId)
        ? list
        : {
            ...list,
            acts: { ...list.acts, [event.serviceId]: event.act },
            refused: without(list.refused, event.serviceId),
          }
    case "answered":
      return {
        ...list,
        acts: without(list.acts, event.serviceId),
        refused:
          event.why === undefined
            ? list.refused
            : { ...list.refused, [event.serviceId]: event.why },
      }
  }
}
