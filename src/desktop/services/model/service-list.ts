import type { Service, ServiceAct, ServiceRefusal } from "./service"

export interface Refused {
  readonly why: ServiceRefusal
  readonly of: Service | undefined
}

export interface ServiceList {
  readonly asked: number
  readonly isAsking: boolean
  readonly services: readonly Service[] | undefined
  readonly unread: ServiceRefusal | undefined
  readonly acts: Readonly<Record<string, ServiceAct>>
  readonly refused: Readonly<Record<string, Refused>>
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
  | { readonly kind: "left" }

export const newServiceList: ServiceList = {
  asked: 0,
  isAsking: false,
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

const named = (services: readonly Service[] | undefined, id: string) =>
  services?.find(({ serviceId }) => serviceId === id)

function stillHolds(
  refused: Readonly<Record<string, Refused>>,
  services: readonly Service[],
): Readonly<Record<string, Refused>> {
  return Object.fromEntries(
    Object.entries(refused).filter(([id, { of }]) => {
      const now = named(services, id)
      return now !== undefined && now.run === of?.run && now.state === of.state
    }),
  )
}

export const looksAgain = ({ isAsking, unread }: ServiceList) =>
  !isAsking && unread === "unanswered"

export function serviceList(list: ServiceList, event: ServiceListEvent): ServiceList {
  switch (event.kind) {
    case "asked":
      return event.ask > list.asked ? { ...list, asked: event.ask, isAsking: true } : list
    case "listed":
      return event.ask === list.asked
        ? {
            ...list,
            isAsking: false,
            services: event.services,
            unread: undefined,
            refused: stillHolds(list.refused, event.services),
          }
        : list
    case "unread":
      return event.ask === list.asked
        ? { ...list, isAsking: false, unread: event.why }
        : list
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
            : {
                ...list.refused,
                [event.serviceId]: {
                  why: event.why,
                  of: named(list.services, event.serviceId),
                },
              },
      }
    case "left":
      return { ...newServiceList, asked: list.asked + 1, acts: list.acts }
  }
}
