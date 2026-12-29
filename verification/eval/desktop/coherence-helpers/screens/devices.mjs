import { TOASTS, SSH_HOSTS } from "../shared.mjs"

const GATEWAY_PAIRING = [
  "src/desktop/devices/ui/add-gateway.tsx",
  "src/desktop/devices/ui/add-gateway-cards.tsx",
  "src/desktop/devices/ui/devices.css",
  "src/desktop/devices/fixture/preview.tsx",
]

async function openGatewayPairing(page) {
  await page.locator('[data-devices-action="add"]').click()
  await page.locator('[data-devices-add="gateway"]').click()
  await page.locator('[data-devices-page="add-gateway"]').waitFor()
}

const SERVERS = [
  "src/desktop/devices/fixture/sample-servers.ts",
  "src/desktop/devices/ui/servers.tsx",
  "src/desktop/devices/ui/cloud-box-rows.tsx",
  "src/desktop/settings/ui/row-actions.tsx",
]

const LIST = [
  "devices-preview.html",
  "src/desktop/devices/fixture/",
  "src/desktop/devices/ui/device-tile.tsx",
  "src/desktop/devices/ui/devices-view.tsx",
  "src/desktop/devices/ui/devices.css",
  "src/desktop/settings/fixture/sample-linked-devices.ts",
  "src/desktop/settings/ui/account-devices-group.tsx",
  "src/desktop/settings/ui/devices-tab.tsx",
]

export const screens = [
  {
    name: "devices-machines",
    page: "/devices-preview.html?view=machines",
    ready: "[data-machine-stat]",
    size: { width: 1280, height: 860 },
    sources: [
      ...LIST,
      "src/desktop/devices/model/machines.ts",
      "src/desktop/devices/ui/machines-view.tsx",
      "src/desktop/devices/ui/machines.css",
    ],
  },
  {
    name: "devices-add",
    page: "/devices-preview.html?ssh",
    ready: '[data-devices-action="add"]',
    size: { width: 1280, height: 860 },
    open: async (page) => {
      await page.locator('[data-devices-action="add"]').click()
      await page.locator("[data-devices-add]").first().waitFor()
    },
    sources: LIST,
  },
  ...[1440, 760].map((width) => ({
    name: `devices-servers-${width}`,
    page: "/devices-preview.html?boxes",
    ready: "[data-other-machine]",
    size: { width, height: 1300 },
    sources: SERVERS,
  })),
  {
    name: "devices-servers-away",
    page: "/devices-preview.html?boxes&away",
    ready: "[data-other-machine]",
    size: { width: 1440, height: 900 },
    sources: SERVERS,
  },
  {
    name: "devices-delete-box",
    page: "/devices-preview.html?boxes",
    ready: "[data-other-machine]",
    size: { width: 1440, height: 1300 },
    open: async (page) => {
      await page.locator('[data-cloud-box="box-Notes"] [data-row-more]').click()
      await page.locator('[data-row-action="delete"]').click()
      await page.locator("[data-row-question]").waitFor()
    },
    sources: [...SERVERS, "src/desktop/settings/ui/question.tsx"],
  },
  {
    name: "devices-connect-server",
    page: "/devices-preview.html",
    ready: '[data-devices-action="add"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-devices-action="add"]').click()
      await page.locator('[data-devices-add="server"]').click()
      await page.locator("[data-gateway-dialog]").waitFor()
    },
    sources: ["src/desktop/devices/ui/connect-server.tsx"],
  },
  {
    name: "devices-introduced",
    page: "/devices-preview.html",
    ready: "[data-devices-introduced]",
    size: { width: 1280, height: 860 },
    sources: [...LIST, "src/desktop/devices/ui/introduced-phone"],
  },
  {
    name: "devices-allow-phone",
    page: "/devices-preview.html",
    ready: "[data-devices-introduced]",
    size: { width: 1280, height: 860 },
    open: async (page) => {
      await page.locator("[data-devices-introduced]").click()
      await page.locator("[data-allow-phone]").waitFor()
    },
    sources: [
      "src/desktop/devices/ui/allow-phone-dialog.tsx",
      "src/desktop/devices/ui/allow-phone-dialog.css",
      "src/desktop/ui/dialog-alert.",
    ],
  },
  {
    name: "devices-allow-phone-failed",
    page: "/devices-preview.html?answer=failed",
    ready: "[data-devices-introduced]",
    size: { width: 1280, height: 860 },
    open: async (page) => {
      await page.locator("[data-devices-introduced]").click()
      await page.locator('[data-allow-phone-action="allow"]').click()
      await page.locator("[data-allow-phone-said]").waitFor()
    },
    sources: [
      "src/desktop/devices/ui/allow-phone-dialog.tsx",
      "src/desktop/devices/ui/allow-phone-dialog.css",
      "src/desktop/ui/dialog-alert.",
    ],
  },
  {
    name: "devices-allow-phone-unsaved",
    page: "/devices-preview.html?answer=unsaved",
    ready: "[data-devices-introduced]",
    size: { width: 1280, height: 860 },
    open: async (page) => {
      await page.locator("[data-devices-introduced]").click()
      await page.locator("[data-allow-phone-always]").click()
      await page.locator('[data-allow-phone-action="allow"]').click()
      await page.locator('[data-allow-phone-state="unsaved"]').waitFor()
    },
    sources: [
      "src/desktop/devices/ui/allow-phone-dialog.tsx",
      "src/desktop/devices/ui/allow-phone-dialog.css",
    ],
  },
  {
    name: "machines-allow-phone-unsaved",
    page: "/devices-preview.html?view=machines&answer=unsaved",
    ready: "[data-devices-introduced]",
    size: { width: 1280, height: 860 },
    open: async (page) => {
      await page.locator("[data-devices-introduced]").click()
      await page.locator("[data-allow-phone-always]").click()
      await page.locator('[data-allow-phone-action="allow"]').click()
      await page.locator('[data-allow-phone-state="unsaved"]').waitFor()
    },
    sources: [
      "src/desktop/devices/ui/allow-phone-dialog.tsx",
      "src/desktop/devices/ui/allow-phone-dialog.css",
      "src/desktop/devices/ui/machines-view.tsx",
    ],
  },
  {
    name: "devices-choice-unread",
    page: "/devices-preview.html?answer=unread",
    ready: '[data-account-devices="unknown"]',
    size: { width: 1280, height: 860 },
    sources: LIST,
  },
  {
    name: "toast-one",
    page: "/devices-preview.html?ssh=add&toast=one",
    ready: "[data-toast]",
    size: { width: 1280, height: 860 },
    scope: "[data-toasts]",
    sources: TOASTS,
  },
  {
    name: "toast-stack",
    page: "/devices-preview.html?ssh=add&toast=stack",
    ready: "[data-toast]",
    size: { width: 1280, height: 860 },
    scope: "[data-toasts]",
    sources: TOASTS,
  },
  {
    name: "toast-stack-expanded",
    page: "/devices-preview.html?ssh=add&toast=stack",
    ready: "[data-toast]",
    open: async (page) => {
      await page.locator("[data-toasts]").hover()
      await page.locator("[data-toasts][data-expanded]").waitFor()
    },
    size: { width: 1280, height: 860 },
    scope: "[data-toasts]",
    sources: TOASTS,
  },
  {
    name: "toast-action",
    page: "/devices-preview.html?ssh=add&toast=action",
    ready: "[data-toast]",
    size: { width: 1280, height: 860 },
    scope: "[data-toasts]",
    sources: TOASTS,
  },
  {
    name: "devices-ssh-add",
    page: "/devices-preview.html?ssh=add",
    ready: '[data-devices-action="add"]',
    size: { width: 1280, height: 860 },
    open: async (page) => {
      await page.locator('[data-devices-action="add"]').first().click()
      await page.locator('[data-devices-add="ssh"]').click()
      await page.locator("[data-ssh-host]").first().waitFor()
    },
    sources: SSH_HOSTS,
  },
  {
    name: "devices-ssh-host",
    page: "/devices-preview.html?ssh",
    ready: '[data-devices-action="add"]',
    size: { width: 1280, height: 860 },
    open: async (page) => {
      await page.locator("[data-devices-ssh-host]").first().click()
      await page.locator("[data-ssh-host-page]").first().waitFor()
    },
    sources: SSH_HOSTS,
  },
  {
    name: "devices-gateway-choice",
    page: "/devices-preview.html?pairing=off",
    ready: '[data-devices-action="add"]',
    size: { width: 1280, height: 860 },
    open: async (page) => {
      await openGatewayPairing(page)
      await page.getByRole("checkbox").check()
    },
    sources: GATEWAY_PAIRING,
  },
  {
    name: "devices-gateway-unfinished",
    page: "/devices-preview.html?pairing=unfinished",
    ready: '[data-devices-action="add"]',
    size: { width: 1280, height: 860 },
    open: async (page) => {
      await openGatewayPairing(page)
      await page.getByRole("button", { name: "Continue" }).click()
      await page.locator("[data-gateway-pending]").first().waitFor()
    },
    sources: GATEWAY_PAIRING,
  },
  {
    name: "devices-gateway-invitation",
    page: "/devices-preview.html?pairing",
    ready: '[data-devices-action="add"]',
    size: { width: 1280, height: 860 },
    open: async (page) => {
      await openGatewayPairing(page)
      await page.getByRole("button", { name: "Continue" }).click()
      await page.getByRole("button", { name: "Create invitation" }).click()
      await page.locator("[data-gateway-code]").waitFor()
    },
    sources: GATEWAY_PAIRING,
  },
  {
    name: "devices-gateway-fingerprint",
    page: "/devices-preview.html?pairing=unfinished",
    ready: '[data-devices-action="add"]',
    size: { width: 1280, height: 860 },
    open: async (page) => {
      await openGatewayPairing(page)
      await page.getByRole("button", { name: "Continue" }).click()
      await page.locator("[data-gateway-pending] button").first().click()
      await page.locator("[data-gateway-fingerprint]").waitFor()
    },
    sources: GATEWAY_PAIRING,
  },
  {
    name: "devices-gateway-paired",
    page: "/devices-preview.html?pairing=unfinished",
    ready: '[data-devices-action="add"]',
    size: { width: 1280, height: 860 },
    open: async (page) => {
      await openGatewayPairing(page)
      await page.getByRole("button", { name: "Continue" }).click()
      await page.locator("[data-gateway-pending] button").first().click()
      await page.getByRole("button", { name: "Approve", exact: true }).click()
      await page.getByRole("button", { name: "Pair another" }).waitFor()
    },
    sources: GATEWAY_PAIRING,
  },
  {
    name: "devices-phone-notice",
    page: "/devices-preview.html?notice",
    ready: "[data-phone-request]",
    size: { width: 1280, height: 860 },
    sources: [
      "src/desktop/devices/ui/phone-request-notices.tsx",
      "src/desktop/devices/ui/phone-request-notices.css",
      "src/desktop/ui/notice-card.css",
      "src/desktop/ui/icons/",
    ],
  },
]
