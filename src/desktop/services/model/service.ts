export type ServiceState =
  | "starting"
  | "running"
  | "answering"
  | "stopping"
  | "still_running"
  | "stopped"
  | "ended"
  | "failed"

export interface Service {
  readonly serviceId: string
  readonly name: string
  readonly command: string
  readonly port?: number
  readonly run: number
  readonly state: ServiceState
  readonly leftOver: boolean
  readonly startedAtMs: number
}

export interface ServiceLog {
  readonly run: number
  readonly text: string
  readonly cut: boolean
}

export type ServiceAct = "start" | "stop" | "remove"

export type ServiceRefusal =
  | "denied"
  | "not_offered"
  | "port_taken"
  | "stopping"
  | "still_runs"
  | "too_many"
  | "cannot_run_here"
  | "gone"
  | "unanswered"

export type ServiceMark = "on" | "waiting" | "bad" | "off"

export interface ServiceLine {
  readonly words: string
  readonly isCommand: boolean
}

const over: ReadonlySet<ServiceState> = new Set(["stopped", "ended", "failed"])

export const isOver = ({ state }: Pick<Service, "state">) => over.has(state)

export const mayStop = ({ state }: Pick<Service, "state">) =>
  !over.has(state) && state !== "stopping"

export function markOf({ state, port }: Pick<Service, "state" | "port">): ServiceMark {
  switch (state) {
    case "running":
      return port === undefined ? "on" : "waiting"
    case "answering":
      return "on"
    case "starting":
    case "stopping":
      return "waiting"
    case "still_running":
    case "ended":
    case "failed":
      return "bad"
    case "stopped":
      return "off"
  }
}

const mayBeLeft = "Something it started may still run."

function stateWords({ state, leftOver, port }: Service): string | undefined {
  const also = leftOver ? `. ${mayBeLeft}` : ""
  switch (state) {
    case "starting":
      return "Starting"
    case "stopping":
      return "Stopping"
    case "still_running":
      return "It didn’t stop. Try again."
    case "stopped":
      return `Stopped${also}`
    case "ended":
      return `It ended by itself${also}`
    case "failed":
      return "It couldn’t start"
    case "running":
      return port === undefined ? undefined : `Waiting for port ${port}`
    case "answering":
      return undefined
  }
}

export function refusalWords(why: ServiceRefusal, port: number | undefined): string {
  switch (why) {
    case "denied":
      return "You can’t change this."
    case "not_offered":
      return "Services are off on this computer."
    case "port_taken":
      return port === undefined
        ? "Its port is already in use."
        : `Port ${port} is already in use.`
    case "stopping":
      return "It’s still stopping. Try again in a moment."
    case "still_runs":
      return "It didn’t stop. Try again."
    case "too_many":
      return "Too many are running. Stop one first."
    case "cannot_run_here":
      return "It can’t run on this computer."
    case "gone":
      return "It’s no longer here."
    case "unanswered":
      return "That didn’t work. Try again."
  }
}

export const underWay: Readonly<Record<ServiceAct, string>> = {
  start: "Starting",
  stop: "Stopping",
  remove: "Removing",
}

export function lineOf(
  service: Service,
  act: ServiceAct | undefined,
  refused: ServiceRefusal | undefined,
): ServiceLine {
  const words =
    act !== undefined
      ? underWay[act]
      : refused !== undefined
        ? refusalWords(refused, service.port)
        : stateWords(service)
  return words === undefined
    ? { words: service.command, isCommand: true }
    : { words, isCommand: false }
}

export const localPage = (port: number) => `http://localhost:${port}/`

export function pageOf({ state, port }: Service): string | undefined {
  return state === "answering" && port !== undefined ? localPage(port) : undefined
}

export const answeringPorts = (services: readonly Service[]): readonly number[] =>
  services.flatMap(({ state, port }) =>
    state === "answering" && port !== undefined ? [port] : [],
  )

export function summaryOf(services: readonly Service[]): string {
  const up = services.filter((service) => !isOver(service)).length
  return up === 0 ? "Nothing running" : `${up} running`
}
