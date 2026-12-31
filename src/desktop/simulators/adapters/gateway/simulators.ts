import {
  refusalCode,
  refusalDetails,
  simulatorBounds,
  type ClientGroups,
  type OpenedFeed,
  type LiveFeedEnd,
  type LiveFeeds,
  type SimulatorFailedDetails,
  type Simulators,
} from "@nessa/client/internal"
import type { Answered, PictureEnd, SimulatorsSource } from "../../application/ports"
import type { PhoneInput } from "../../model/phone-inputs"
import type { PhonesListed } from "../../model/phones"
import { picturePacket } from "../../model/picture-packet"
import type { SimulatorRefusal } from "../../model/words"

export interface SimulatorsClient extends Pick<ClientGroups, "simulators"> {
  readonly live: LiveFeeds
}

function whyOf(cause: unknown): SimulatorRefusal {
  switch (refusalCode(cause)) {
    case "not_allowed":
    case "not_supported":
      return "denied"
    case "simulator_stopped":
    case "simulator_off":
      return "stopped"
    case "simulator_touch_off":
      return "touchOff"
    case "simulator_failed":
    case "simulator_not_found":
    case "simulators_not_ready":
    case "busy":
      return "failed"
    default:
      return "unanswered"
  }
}

function listedOf({ items, missing, install, freeMegabytes }: Simulators): PhonesListed {
  return {
    phones: items.map(({ simulatorId, name, system, power, model }) => ({
      phoneId: simulatorId,
      name,
      system,
      power,
      ...(model === undefined ? {} : { model }),
    })),
    ...(missing === undefined ? {} : { missing }),
    ...(install === undefined ? {} : { install }),
    ...(freeMegabytes === undefined ? {} : { freeMegabytes }),
  }
}

const endOf = (why: LiveFeedEnd): PictureEnd =>
  why === "not_allowed" ? "denied" : "lost"

export function gatewaySimulators(
  connected: () => Promise<SimulatorsClient>,
  newId: () => string,
): SimulatorsSource {
  const ask = async <Value>(
    call: (simulators: ClientGroups["simulators"]) => Promise<Value>,
  ): Promise<Answered<Value>> => {
    try {
      return { ok: true, value: await call((await connected()).simulators) }
    } catch (cause) {
      const { reason: words } = (refusalDetails(cause) ??
        {}) as Partial<SimulatorFailedDetails>
      return { ok: false, why: whyOf(cause), ...(words ? { words } : {}) }
    }
  }
  const change = (
    call: (
      simulators: ClientGroups["simulators"],
      once: { requestId: string },
    ) => Promise<unknown>,
  ) =>
    ask<void>(async (simulators) => {
      await call(simulators, { requestId: newId() })
    })
  const sent = (simulatorId: string, input: PhoneInput) =>
    change((simulators, once) => {
      switch (input.kind) {
        case "touch": {
          const { touchId, step, at: spot, isLifted: lifted } = input
          return simulators.touch({ simulatorId, touchId, step, spot, lifted }, once)
        }
        case "type":
          return simulators.type({ simulatorId, text: input.text, byKeys: true }, once)
        case "paste":
          return simulators.type({ simulatorId, text: input.text }, once)
        case "press":
          return simulators.press({ simulatorId, button: input.button }, once)
        case "fold":
          return simulators.fold({ simulatorId, degrees: input.degrees }, once)
        case "turn":
          return simulators.turn({ simulatorId, orientation: input.to }, once)
      }
    })
  return {
    limits: simulatorBounds,
    newTouchId: newId,
    list: () => ask(async (simulators) => listedOf(await simulators.list({}))),
    start: (simulatorId) =>
      change((simulators, once) => simulators.start({ simulatorId }, once)),
    stop: (simulatorId) =>
      change((simulators, once) => simulators.stop({ simulatorId }, once)),
    repair: (simulatorId) =>
      change((simulators, once) => simulators.repair({ simulatorId }, once)),
    install: (part) => change((simulators, once) => simulators.install({ part }, once)),
    cancelInstall: () => change((simulators, once) => simulators.cancelInstall({}, once)),
    look: (simulatorId) => ask((simulators) => simulators.getLook({ simulatorId })),
    setLook: (simulatorId, look) =>
      change((simulators, once) => simulators.setLook({ simulatorId, ...look }, once)),
    things: (simulatorId) =>
      ask(async (simulators) => (await simulators.getScreen({ simulatorId })).items),
    input: sent,
    watch: (simulatorId, reader) => {
      let isClosed = false
      let feed: OpenedFeed | undefined
      const open = async () => {
        const client = await connected()
        const { ticket } = await client.simulators.watch({ simulatorId })
        if (isClosed) return
        feed = client.live.open(ticket, {
          packet: async (bytes) => {
            const packet = picturePacket(bytes)
            if (packet) await reader.draw(packet)
          },
          ended: (why) => reader.ended(endOf(why)),
        })
      }
      open().catch((cause: unknown) => {
        if (isClosed) return
        reader.ended(whyOf(cause) === "denied" ? "denied" : "lost")
      })
      return {
        close: () => {
          isClosed = true
          feed?.close()
        },
      }
    },
  }
}
