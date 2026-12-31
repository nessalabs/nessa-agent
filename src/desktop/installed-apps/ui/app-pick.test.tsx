// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { expect, it } from "vitest"
import { PermissionGrantsProvider } from "../../permissions/ui/permission-grants-context"
import type { PickAnswer } from "../model/frame-bridge"
import { AppPick, useAppPicks } from "./app-pick"

function Page({
  rights,
  hand,
}: {
  rights: readonly string[]
  hand: (picks: ReturnType<typeof useAppPicks>["picks"]) => void
}) {
  const { picks, picking, closed } = useAppPicks()
  hand(picks)
  return picking ? (
    <AppPick picking={picking} rights={async () => rights} closed={closed} />
  ) : null
}

async function asked(rights: readonly string[], onTheMac = true) {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  const root = createRoot(document.createElement("div"))
  let picks: ReturnType<typeof useAppPicks>["picks"] | undefined
  const page = <Page rights={rights} hand={(given) => (picks = given)} />
  const grants = {
    status: async () => "granted" as const,
    open: async () => ({ status: "granted" as const, attempt: null }),
    close: async () => {},
    onView: async () => () => {},
  }
  act(() =>
    root.render(
      onTheMac ? (
        <PermissionGrantsProvider value={{ offered: [], grants }}>
          {page}
        </PermissionGrantsProvider>
      ) : (
        page
      ),
    ),
  )
  const answers: PickAnswer[] = []
  await act(async () =>
    picks?.ask({ kind: "access", to: "messages" }, (answer) => answers.push(answer)),
  )
  act(() => root.unmount())
  return answers
}

it("[APPPICK-010|test|not-its-right] asks for access only for a plugin that reads messages, in the Mac app", async () => {
  const refused = [{ kind: "refused", code: "unavailable" }]
  expect(await asked(["messages.read.everywhere"])).toEqual([
    { kind: "picked", picked: { to: "messages" } },
  ])
  expect(await asked(["artifacts.change"])).toEqual(refused)
  expect(await asked(["messages.read.everywhere"], false)).toEqual(refused)
})
