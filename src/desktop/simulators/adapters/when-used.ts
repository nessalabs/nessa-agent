import { simulatorBounds } from "@nessa/client/internal"
import type { OpenPicture, SimulatorsSource } from "../application/ports"

const refused = () => ({ ok: false, why: "unanswered" }) as const

export function simulatorsWhenUsed(
  load: () => Promise<SimulatorsSource>,
  newTouchId: () => string,
): SimulatorsSource {
  let loading: Promise<SimulatorsSource> | undefined
  const source = () =>
    (loading ??= load().catch((cause: unknown) => {
      loading = undefined
      throw cause
    }))
  return {
    limits: simulatorBounds,
    newTouchId,
    list: () => source().then((from) => from.list(), refused),
    start: (phoneId) => source().then((from) => from.start(phoneId), refused),
    stop: (phoneId) => source().then((from) => from.stop(phoneId), refused),
    repair: (phoneId) => source().then((from) => from.repair(phoneId), refused),
    install: (part) => source().then((from) => from.install(part), refused),
    cancelInstall: () => source().then((from) => from.cancelInstall(), refused),
    look: (phoneId) => source().then((from) => from.look(phoneId), refused),
    setLook: (phoneId, look) =>
      source().then((from) => from.setLook(phoneId, look), refused),
    things: (phoneId) => source().then((from) => from.things(phoneId), refused),
    input: (phoneId, input) =>
      source().then((from) => from.input(phoneId, input), refused),
    watch: (phoneId, reader) => {
      let isClosed = false
      let open: OpenPicture | undefined
      source().then(
        (from) => {
          if (!isClosed) open = from.watch(phoneId, reader)
        },
        () => {
          if (!isClosed) reader.ended("lost")
        },
      )
      return {
        close: () => {
          isClosed = true
          open?.close()
        },
      }
    },
  }
}
