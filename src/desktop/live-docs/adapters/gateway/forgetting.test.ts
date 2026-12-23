import { memoryOutboxStore } from "@nessalabs/nessa-sync-web/testing"
import { expect, it } from "vitest"
import { clock, memoryKeys, newComputer } from "../../testing/doc-window"
import { keepingFor } from "./forgetting"

const at = { scope: "home", stream: "trip", key: "ana" }
const key = Uint8Array.of(1)

function guarded(mayKeep: boolean) {
  const { keeping } = newComputer(memoryOutboxStore(), memoryKeys()).start(clock().after)
  if (keeping === undefined) throw new Error("There is a keychain")
  return keepingFor(keeping, () => mayKeep)
}

it("[DOCAWAY-004|test|gateway-removed] keeps nothing of a gateway that is not set up here", async () => {
  const keeping = guarded(false)
  expect(await keeping.keys.keep("home", key)).toBe(false)
  expect(await keeping.docs.add(at, { canWrite: true })).toBeUndefined()
  expect(await keeping.docs.all()).toEqual([])
})

it("[DOCAWAY-004|test|gateway-removed] keeps no key while what was kept is still being deleted", async () => {
  const keeping = guarded(true)
  expect(await keeping.keys.keep("home", key)).toBe(true)
  await keeping.docs.forget("home")
  expect(await keeping.keys.keep("home", key)).toBe(false)
  await keeping.docs.forgot("home")
  expect(await keeping.keys.keep("home", key)).toBe(true)
})
