/* eslint-disable */
/* Generated from protocol/product/v1.json and manifest.json. Do not edit. */
/** Why nothing was done with a service. session_not_found: the caller has no such session. service_not_found: this session has no such service. service_port_taken: something answers on its port already. service_is_stopping: it is being stopped. service_runs_already: it runs with another command. service_still_runs: it did not end in time, or it can't be removed while it runs. services_too_many: 8 of this session run already. service_cannot_run_here: this computer can't keep a program running. session_works_elsewhere: it has no folder on this computer. services_not_looked_for: the look for servers that something else started gave no answer. */
export const ServiceErrorCode = {
  SessionNotFound: "session_not_found",
  ServiceNotFound: "service_not_found",
  ServicePortTaken: "service_port_taken",
  ServiceIsStopping: "service_is_stopping",
  ServiceRunsAlready: "service_runs_already",
  ServiceStillRuns: "service_still_runs",
  ServicesTooMany: "services_too_many",
  ServiceCannotRunHere: "service_cannot_run_here",
  SessionWorksElsewhere: "session_works_elsewhere",
  ServicesNotLookedFor: "services_not_looked_for",
} as const
export type ServiceErrorCode = (typeof ServiceErrorCode)[keyof typeof ServiceErrorCode]
/** Where a service stands. running: its program runs. answering: its port answers too. still_running: it was asked to stop and did not end in time. stopped: it was asked to stop, and ended. ended: it ended by itself. failed: it could not start. */
export const ServiceState = {
  Starting: "starting",
  Running: "running",
  Answering: "answering",
  Stopping: "stopping",
  StillRunning: "still_running",
  Stopped: "stopped",
  Ended: "ended",
  Failed: "failed",
} as const
export type ServiceState = (typeof ServiceState)[keyof typeof ServiceState]
/** A program an agent started for a session, which Nessa keeps running after the turn. */
export interface Service {
  /** Names it for as long as it is listed, also when it is started again. */
  serviceId: string
  /** What the agent calls it. A session has one of each name. */
  name: string
  /** The shell command that runs it. */
  command: string
  /** The port it is said to answer on. Left out when the agent named none. */
  port?: number
  /** How often it was started. Each run has its own log. */
  run: number
  /** Where it stands. */
  state: ServiceState
  /** It is over, and something it started may still run. */
  leftOver: boolean
  /** When its last run was asked for. 0 when nothing says so. */
  startedAtMs: number
}
/** List the services of a session (services.list). Admitted as opening a terminal in its project is. */
export interface ServicesListParams {
  /** The session whose agent started it. */
  sessionId: string
}
/** The services of a session, by name. The session's view says when they change. */
export interface ServicesListResult {
  /** Its services. */
  items: Service[]
}
/** Start a service again that is over (services.start), with the command and folder it had. One that runs is answered as it is. */
export interface ServicesStartParams {
  /** Names this request in the record of what was done. */
  requestId: string
  /** The session whose agent started it. */
  sessionId: string
  /** The service, as services.list names it. */
  serviceId: string
}
/** The service, which is starting or runs. */
export interface ServicesStartResult {
  /** As it is now. */
  service: Service
}
/** Stop a service (services.stop) and wait until its program is gone, at most 20 seconds. One that is over stays as it is. */
export interface ServicesStopParams {
  /** Names this request in the record of what was done. */
  requestId: string
  /** The session whose agent started it. */
  sessionId: string
  /** The service, as services.list names it. */
  serviceId: string
}
/** The service, which is over. */
export interface ServicesStopResult {
  /** As it is now. */
  service: Service
}
/** Take a service that is over off the list, with its log (services.remove). */
export interface ServicesRemoveParams {
  /** Names this request in the record of what was done. */
  requestId: string
  /** The session whose agent started it. */
  sessionId: string
  /** The service, as services.list names it. */
  serviceId: string
}
/** Read the end of a service's log (services.getLog), of its latest run. */
export interface ServicesGetLogParams {
  /** The session whose agent started it. */
  sessionId: string
  /** The service, as services.list names it. */
  serviceId: string
}
/** The end of the log of the latest run, as plain text. */
export interface ServicesGetLogResult {
  /** The run it is of. */
  run: number
  /** The last lines it printed, without colours and cursor moves. */
  text: string
  /** Whether there is more before them. */
  cut: boolean
}
/** A program that listens on a port and works in the session's folder, which Nessa did not start. Nothing was asked of it. */
export interface FoundServer {
  /** The port it listens on. Each is listed once. */
  port: number
  /** The name of the program, such as node, at most 64 characters. */
  program: string
  /** Where below the session's folder it works, at most 200 characters, cut at the front. Left out when it works in the folder itself. */
  folder?: string
  /** Whether localhost reaches it. Otherwise it listens only on another address of this computer. */
  onLocalhost: boolean
}
/** Look once for servers in a session's folder that Nessa did not start (services.listFound). Admitted as opening a terminal in its project is. */
export interface ServicesListFoundParams {
  /** The session whose folder is looked in. */
  sessionId: string
}
/** The servers that were found, by port. None is told for what Nessa runs itself. */
export interface ServicesListFoundResult {
  /** The servers. */
  items: FoundServer[]
  /** There are more than these. */
  hasMore: boolean
}
