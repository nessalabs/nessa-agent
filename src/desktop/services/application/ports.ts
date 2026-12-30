import type { Service, ServiceAct, ServiceLog, ServiceRefusal } from "../model/service"

export type Answered<Value> =
  | { readonly ok: true; readonly value: Value }
  | { readonly ok: false; readonly why: ServiceRefusal }

export interface ServicesSource {
  list(sessionId: string): Promise<Answered<readonly Service[]>>
  log(sessionId: string, serviceId: string): Promise<Answered<ServiceLog>>
  act(sessionId: string, serviceId: string, act: ServiceAct): Promise<Answered<void>>
}
