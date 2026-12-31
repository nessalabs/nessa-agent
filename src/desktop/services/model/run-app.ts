import {
  isOver,
  pageOf,
  refusalWords,
  type Service,
  type ServiceRefusal,
} from "./service"
import type { ServiceList } from "./service-list"

export type AppProblem = ServiceRefusal | "failed" | "no_page"

export interface AppTrouble {
  readonly why: AppProblem
  readonly serviceId?: string
  readonly run?: number
}

export type AppWait =
  | {
      readonly for: "run"
      readonly serviceId: string
      readonly after: number
      readonly beside: string | null
    }
  | { readonly for: "agent" }

export interface AppRun {
  readonly wait: AppWait | null
  readonly trouble: AppTrouble | null
}

export const notRunning: AppRun = { wait: null, trouble: null }

export type AppPress =
  | { readonly does: "open"; readonly page: string }
  | { readonly does: "start"; readonly service: Service }
  | { readonly does: "wait"; readonly service: Service }
  | { readonly does: "ask"; readonly words: string }

export type AppNews =
  | { readonly is: "waiting" }
  | { readonly is: "open"; readonly page: string }
  | { readonly is: "taken"; readonly words: string }
  | { readonly is: "trouble"; readonly trouble: AppTrouble }

type Services = readonly Service[]

const runIt = "Start this project’s app so I can open it."
const runAnother = (port: number | undefined) =>
  port === undefined
    ? runIt
    : `Start this project’s app on another port than ${port} so I can open it.`
const repairIt = "The app didn’t start. Look at its log and get it running."

const newestFirst = (services: Services) =>
  services
    .filter(({ port }) => port !== undefined)
    .sort((one, other) => other.startedAtMs - one.startedAtMs)

const openPage = (services: Services) =>
  newestFirst(services)
    .map(pageOf)
    .find((page) => page !== undefined)

const comesUp = ({ state }: Service) => state === "starting" || state === "running"

export function pressOf(
  services: Services,
  { trouble }: Pick<AppRun, "trouble">,
): AppPress {
  const page = openPage(services)
  if (page !== undefined) return { does: "open", page }
  if (trouble?.why === "failed" || trouble?.why === "no_page")
    return { does: "ask", words: repairIt }
  const apps = newestFirst(services)
  const coming = apps.find(comesUp)
  if (coming) return { does: "wait", service: coming }
  return apps[0] ? { does: "start", service: apps[0] } : { does: "ask", words: runIt }
}

export function newsOf(
  wait: AppWait,
  { services, acts, refused }: Pick<ServiceList, "services" | "acts" | "refused">,
): AppNews {
  if (wait.for === "agent") return { is: "waiting" }
  const { serviceId, after } = wait
  if (Object.hasOwn(acts, serviceId)) return { is: "waiting" }
  const service = services?.find((each) => each.serviceId === serviceId)
  if (service === undefined) return { is: "trouble", trouble: { why: "gone" } }
  const { run } = service
  const page = run > after ? pageOf(service) : undefined
  if (page !== undefined) return { is: "open", page }
  if (run > after && !isOver(service)) return { is: "waiting" }
  const why = Object.hasOwn(refused, serviceId) ? refused[serviceId]?.why : undefined
  if (why === "port_taken") return { is: "taken", words: runAnother(service.port) }
  if (why !== undefined) return { is: "trouble", trouble: { why, serviceId, run } }
  return run > after
    ? { is: "trouble", trouble: { why: "failed", serviceId, run } }
    : { is: "waiting" }
}

export function noAnswer(
  wait: AppWait,
  services: Services | undefined,
): AppTrouble | null {
  if (wait.for === "agent") return null
  const { serviceId } = wait
  const run = services?.find((each) => each.serviceId === serviceId)?.run
  return { why: "no_page", serviceId, ...(run === undefined ? {} : { run }) }
}

export function isStillTrue({ serviceId, run }: AppTrouble, services: Services): boolean {
  if (openPage(services) !== undefined) return false
  const service = services.find((each) => each.serviceId === serviceId)
  return service === undefined || service.run === run
}

export const mayOpenOver = (wait: AppWait, preview: string | null) =>
  wait.for === "run" && (preview === null || preview === wait.beside)

export function troubleWords({ why }: AppTrouble): string {
  switch (why) {
    case "failed":
      return "The app didn’t start."
    case "no_page":
      return "The app hasn’t answered yet."
    default:
      return refusalWords(why, undefined)
  }
}
