import { refusalCode, type ClientGroups } from "@nessa/client/internal"
import type { ChatIds } from "../../../workspace/model/chat-place"
import type { Answered, ServicesSource } from "../../application/ports"
import type { ServiceRefusal } from "../../model/service"

export type ServicesClient = Pick<ClientGroups, "services">

function whyOf(cause: unknown): ServiceRefusal {
  switch (refusalCode(cause)) {
    case "not_allowed":
      return "denied"
    case "not_supported":
    case "session_works_elsewhere":
      return "not_offered"
    case "service_port_taken":
      return "port_taken"
    case "service_is_stopping":
      return "stopping"
    case "service_still_runs":
    case "service_runs_already":
      return "still_runs"
    case "services_too_many":
      return "too_many"
    case "service_cannot_run_here":
      return "cannot_run_here"
    case "service_not_found":
    case "session_not_found":
      return "gone"
    default:
      return "unanswered"
  }
}

export function gatewayServices(
  connected: (gatewayId: string) => Promise<ServicesClient>,
  { runsOn }: Pick<ChatIds, "runsOn">,
  newId: () => string,
): ServicesSource {
  const ask = async <Value>(
    chat: string,
    call: (services: ServicesClient["services"], sessionId: string) => Promise<Value>,
  ): Promise<Answered<Value>> => {
    try {
      const { gatewayId, rawId } = runsOn(chat)
      const { services } = await connected(gatewayId)
      return { ok: true, value: await call(services, rawId) }
    } catch (cause) {
      return { ok: false, why: whyOf(cause) }
    }
  }
  return {
    list: (chat) =>
      ask(
        chat,
        async (services, sessionId) => (await services.list({ sessionId })).items,
      ),
    log: (chat, serviceId) =>
      ask(chat, (services, sessionId) => services.getLog({ sessionId, serviceId })),
    act: (chat, serviceId, act) =>
      ask<void>(chat, async (services, sessionId) => {
        const params = { requestId: newId(), sessionId, serviceId }
        if (act === "start") await services.start(params)
        else if (act === "stop") await services.stop(params)
        else await services.remove(params)
      }),
    find: (chat) => ask(chat, (services, sessionId) => services.listFound({ sessionId })),
  }
}
