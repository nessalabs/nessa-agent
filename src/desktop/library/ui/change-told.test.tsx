// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { expect, it } from "vitest"
import { CloudRefused } from "../../cloud/model/refusal"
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
