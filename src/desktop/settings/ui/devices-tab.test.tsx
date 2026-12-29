// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../clock"
import { DevicesProvider } from "../../devices"
import { sampleDevices } from "../../devices/fixture/sample-devices"
import type { SettingId } from "../model/settings-catalogue"
import { DevicesTab } from "./devices-tab"
import { FoundSetting, SettingsPageChosen } from "./settings-controls"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

afterEach(() => document.body.replaceChildren())

it("[DEVICELIST-001|test|phones-setting-opens-the-phones-page] opens the phones page for the phones setting, also when it is found again or the page's code comes late, and the list when Devices is chosen", async () => {
  const host = document.body.appendChild(document.createElement("div"))
  const root = createRoot(host)
  const show = (found: SettingId | null, chosen: number) =>
    act(async () =>
      root.render(
        <ClockProvider now={() => 1_000_000} elapsed={() => 1_000_000}>
          <DevicesProvider gateway={sampleDevices}>
            <FoundSetting.Provider value={found}>
              <SettingsPageChosen.Provider value={chosen}>
                <DevicesTab />
              </SettingsPageChosen.Provider>
            </FoundSetting.Provider>
          </DevicesProvider>
        </ClockProvider>,
      ),
    )
  const page = () =>
    host.querySelector<HTMLElement>("[data-devices-page]")?.dataset.devicesPage
  act(() => {
    root.render(null)
  })
  await show("linked-devices", 0)
  await show(null, 0)
  await act(async () => vi.dynamicImportSettled())
  expect(page()).toBe("phones")
  await show(null, 1)
  expect(page()).toBe("list")
  await show("linked-devices", 1)
  expect(page()).toBe("phones")
  await show("linked-devices", 2)
  expect(page()).toBe("phones")
  await act(async () => root.unmount())
})
