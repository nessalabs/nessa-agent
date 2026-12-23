import { expect, it } from "vitest"
import { removedGateways } from "./removed-gateways"

it("[DOCAWAY-003|test|gateway-removed] tells a gateway that was removed, and not one that came or went away", () => {
  let list = [{ gatewayId: "home" }, { gatewayId: "work" }]
  let tell = (_: readonly { gatewayId: string }[]) => {}
  const gone: string[] = []
  removedGateways({
    list: () => list,
    subscribe: (listener) => {
      tell = listener
      return () => {}
    },
  })((name) => gone.push(name))
  list = [...list, { gatewayId: "later" }]
  tell(list)
  tell(list)
  expect(gone).toEqual([])
  tell(list.slice(1))
  tell(list.slice(1))
  expect(gone).toEqual(["home"])
})
