// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { expect, it } from "vitest"
import { CloudRefused, type CloudRefusal } from "../../cloud/model/refusal"
import { createToasts, ToastsProvider } from "../../toasts"
import { useChangeFailure } from "./change-failure"
import { titleOf } from "./use-library-folders"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

it("[LIBACT-004|test|refused-after-leaving] says that a move was refused though the page is gone", async () => {
  const toasts = createToasts({ now: () => 0, after: () => () => {} })
  let told: ReturnType<typeof useChangeFailure<string>> | undefined
  function Page() {
    told = useChangeFailure<string>("library:test", (name) => `Couldn’t move ${name}`)
    return null
  }
  const root = createRoot(document.createElement("div"))
  const draw = (page: boolean) =>
    act(() =>
      root.render(
        <ToastsProvider toasts={toasts}>{page ? <Page /> : null}</ToastsProvider>,
      ),
    )
  draw(true)
  let refuse = (_: Error) => {}
  const change = told?.("Trip planner", () => new Promise((_, no) => (refuse = no)))
  draw(false)
  refuse(new CloudRefused({ kind: "offline" }))
  await expect(change).rejects.toThrow()
  expect(JSON.stringify(toasts.state().toasts)).toContain("Couldn’t move Trip planner")
  act(() => root.unmount())
})

it("[DEVRUN-008|test|library-toast] says and copies the code of an outage, and none for a refusal", async () => {
  const toasts = createToasts({ now: () => 0, after: () => () => {} })
  let told: ReturnType<typeof useChangeFailure<string>> | undefined
  function Page() {
    told = useChangeFailure<string>("library:test", (name) => `Couldn’t move ${name}`)
    return null
  }
  const root = createRoot(document.createElement("div"))
  act(() =>
    root.render(
      <ToastsProvider toasts={toasts}>
        <Page />
      </ToastsProvider>,
    ),
  )
  const toastAfter = async (refusal: CloudRefusal) => {
    const change = told?.("Trip planner", () => Promise.reject(new CloudRefused(refusal)))
    await expect(change).rejects.toThrow()
    return toasts.state().toasts[0]
  }
  const outage = await toastAfter({ kind: "unavailable", runId: "7K2MQ4RT9XWB" })
  expect(outage?.body).toBe("Try again in a moment. Error code 7K2M-Q4RT-9XWB.")
  expect(outage?.details).toBe("7K2M-Q4RT-9XWB")
  expect(outage?.copyLabel).toBe("Copy error code")
  const refused = await toastAfter({ kind: "gone" })
  expect(refused?.body).toBe("It isn’t there any more.")
  expect(refused?.details).toBeUndefined()
  act(() => root.unmount())
})

it("[LIBACT-004|test|refused-name-is-said] says the name that was typed when a folder could not be made or renamed", () => {
  expect(titleOf({ kind: "create", gatewayId: "local", name: "Holiday plans" })).toBe(
    "Couldn’t make the folder “Holiday plans”",
  )
  expect(
    titleOf({
      kind: "rename",
      folder: { gatewayId: "local", folderId: "f" },
      from: "Trips",
      name: "Lisbon",
    }),
  ).toBe("Couldn’t rename the folder to “Lisbon”")
})
