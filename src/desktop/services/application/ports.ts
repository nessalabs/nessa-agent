import type { Answered } from "../model/answered"
import type { FoundServers } from "../model/found-server"
import type { Service, ServiceAct, ServiceLog } from "../model/service"

export type { Answered } from "../model/answered"

export interface ServicesSource {
  list(sessionId: string): Promise<Answered<readonly Service[]>>
  log(sessionId: string, serviceId: string): Promise<Answered<ServiceLog>>
  act(sessionId: string, serviceId: string, act: ServiceAct): Promise<Answered<void>>
  find(sessionId: string): Promise<Answered<FoundServers>>
}
