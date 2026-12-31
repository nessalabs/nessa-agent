import {
  isOver,
  pageOf,
  refusalWords,
  type Service,
  type ServiceAct,
  type ServiceRefusal,
  type ServiceState,
} from "./service"
import type { ServiceList } from "./service-list"

export type AppProblem = ServiceRefusal | "failed" | "no_page"

export interface AppTrouble {
  readonly why: AppProblem
  readonly serviceId?: string
  readonly run?: number
  readonly state?: ServiceState
}

export interface AppWait {
  readonly serviceId: string
  readonly after: number
  readonly beside: string | null
}

export interface AppRun {
  readonly wait: AppWait | null
  readonly asks: boolean
  readonly trouble: AppTrouble | null
}

export const notRunning: AppRun = { wait: null, asks: false, trouble: null }

export type AppPress =
  | { readonly does: "open"; readonly page: string }
  | { readonly does: "start"; readonly service: Service }
  | { readonly does: "wait"; readonly service: Service }
  | { readonly does: "ask"; readonly words: string; readonly repairs?: true }

export type AppNews =
  | { readonly is: "waiting" }
  | { readonly is: "open"; readonly page: string }
  | { readonly is: "trouble"; readonly trouble: AppTrouble }

type Services = readonly Service[]

const runIt = "Start this project’s app so I can open it."
const runAnother = (port: number | undefined) =>
  port === undefined
    ? runIt
    : `Start this project’s app on another port than ${port} so I can open it.`
const repairIt = "The app didn’t start. Look at its log and get it running."
const endIt = "The app didn’t stop. End it, then start it again so I can open it."

const newestFirst = (services: Services) =>
  services
    .filter(({ port }) => port !== undefined)
    .sort((one, other) => other.startedAtMs - one.startedAtMs)

const theOpenOne = (services: Services) =>
  newestFirst(services).find((service) => pageOf(service) !== undefined)

const openPage = (services: Services) => {
  const service = theOpenOne(services)
  return service && pageOf(service)
}

export function actOnApp(
  services: Services,
  acts: ServiceList["acts"],
): ServiceAct | null {
  const open = theOpenOne(services)
  const [act] = (open ? [open] : newestFirst(services)).flatMap(({ serviceId }) =>
    Object.hasOwn(acts, serviceId) ? (acts[serviceId] ?? []) : [],
  )
  return act ?? null
}

const comesUp = ({ state }: Service) => state === "starting" || state === "running"

export function pressOf(
  services: Services,
  { trouble }: Pick<AppRun, "trouble">,
): AppPress {
  const page = openPage(services)
  if (page !== undefined) return { does: "open", page }
  if (trouble?.why === "failed" || trouble?.why === "no_page")
    return { does: "ask", words: repairIt, repairs: true }
  const apps = newestFirst(services)
  if (trouble?.why === "port_taken") {
    const app = apps.find(({ serviceId }) => serviceId === trouble.serviceId)
    return { does: "ask", words: runAnother(app?.port) }
  }
  const coming = apps.find(comesUp)
  if (coming) return { does: "wait", service: coming }
  const [last] = apps
  if (last === undefined) return { does: "ask", words: runIt }
  return last.state === "still_running"
    ? { does: "ask", words: endIt }
    : { does: "start", service: last }
}

export function newsOf(
  wait: AppWait,
  { services, acts, refused }: Pick<ServiceList, "services" | "acts" | "refused">,
): AppNews {
  const { serviceId, after } = wait
  if (services === undefined) return { is: "waiting" }
  if (Object.hasOwn(acts, serviceId)) return { is: "waiting" }
  const service = services.find((each) => each.serviceId === serviceId)
  if (service === undefined) return { is: "trouble", trouble: { why: "gone" } }
  const { run, state } = service
  const page = run > after ? pageOf(service) : undefined
  if (page !== undefined) return { is: "open", page }
  if (run > after && !isOver(service)) return { is: "waiting" }
  const why = Object.hasOwn(refused, serviceId) ? refused[serviceId]?.why : undefined
  if (why !== undefined) return { is: "trouble", trouble: { why, serviceId, run, state } }
  return run > after
    ? { is: "trouble", trouble: { why: "failed", serviceId, run } }
    : { is: "waiting" }
}

export function noAnswer(
  { serviceId }: AppWait,
  services: Services | undefined,
): AppTrouble {
  const run = services?.find((each) => each.serviceId === serviceId)?.run
  return { why: "no_page", serviceId, ...(run === undefined ? {} : { run }) }
}

export function isStillTrue(
  { serviceId, run, state }: AppTrouble,
  services: Services,
): boolean {
  if (openPage(services) !== undefined) return false
  const service = services.find((each) => each.serviceId === serviceId)
  return (
    service === undefined ||
    (service.run === run && (state === undefined || service.state === state))
  )
}

export const mayOpenOver = (wait: AppWait, preview: string | null) =>
  preview === null || preview === wait.beside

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

export function pressWords(press: AppPress): string {
  if (press.does === "open") return "Open app"
  return press.does === "ask" && press.repairs ? "Fix app" : "Run app"
}
