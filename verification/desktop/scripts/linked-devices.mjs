#!/usr/bin/env node
/**
 * Settings › Connections › Linked devices (#462) against a scripted product
 * session: linking off, the switch turning it on across a gateway restart, a
 * refused owner, the web tunnel, a code in a modal with one orb, approve, revoke, and an
 * expired code. Chromium and WebKit. The phone's scanner is not this screen.
 *
 * The page is the dev server's, opened with `?gateway` so it uses the browser
 * session. `/browser/check` is answered here, and so is the product socket:
 * no gateway binary. Rows L1–L3, L5, L7, L11, L15, L17, L18, L20 and L23.
 */
import { createRequire } from "node:module"
import { openPage, need, withEngines } from "./lib/browser.mjs"
import { attempt } from "./lib/cli.mjs"
import { main } from "./lib/run.mjs"
import { css, keys, names, selectorFor } from "./lib/selectors.mjs"

const agentsDescribed = createRequire(import.meta.url)(
  "../../../protocol/defaults/agents-described.json",
)
const nessaRelay = createRequire(import.meta.url)("../../../protocol/product/v1.json")[
  "x-nessaRelay"
]

const wireCodes = [
  "pairing_not_configured",
  "pairing_not_found",
  "pairing_busy",
  "pairing_unavailable",
  "pairing_address_in_use",
  "pairing_slot_occupied",
  "pairing_capacity",
  "pairing_conflict",
  "pairing_ineligible",
  "pairing_linking_off",
  "pairing_tunnel_incomplete",
  "not_ready",
  "forbidden",
  "unauthorized",
  "invalid_request",
  "temporarily_unavailable",
  "credential_not_found",
  "credential_conflict",
  "credential_capacity",
]

const invitationId = Array.from({ length: 16 }, (_, index) => index + 1)
const ownerPhoneClass = "gateway-owner-conversation-read-write"
const deviceKey = Array.from({ length: 32 }, () => 1)
const grant = (action) => ({
  action,
  resource: { organizationId: "personal", id: "gateway" },
})

const sessionReady = {
  version: 1,
  gatewayId: "gateway",
  buildVersion: "0.2.1",
  principalId: "owner",
  organizationId: "personal",
  membershipId: "membership",
  credentialId: "owner-credential",
  audienceId: "gateway",
  expiresAt: 2_000_000_000,
  grants: [grant("conversation.read"), grant("credential.manage")],
  complete: true,
  methods: [
    "server.health",
    "auth.session",
    "workspace.publish",
    "conversation.subscribeList",
    "conversation.unsubscribe",
    "credential.list",
    "credential.revoke",
    "channel.list",
    "mcpServers.list",
    "terminal.list",
    "agents.describe",
    "agents.list",
    "voice.status",
    "share.received",
    "share.candidates",
    "org.linkStatus",
    "budget.list",
    "pairing.pending",
    "pairing.create",
    "pairing.cancel",
    "pairing.approve",
    "pairing.setLinking",
    "pairing.setTunnel",
    "pairing.tunnel",
  ],
}

function status(patch) {
  return {
    invitationId,
    consentId: Array.from({ length: 16 }, () => 2),
    generation: 1,
    class: "gateway-conversation-read",
    grant: grant("conversation.read"),
    createdAtMs: 1_000,
    expiresAtMs: Date.now() + 120_000,
    phase: "available",
    cleanupPending: false,
    ...patch,
  }
}

function credential(id, actions, revokedAt = null) {
  return {
    id,
    principalId: "owner",
    organizationId: "personal",
    audienceId: "gateway",
    issuedAt: 1_700_000_000,
    expiresAt: null,
    revokedAt,
    grants: actions.map(grant),
  }
}

const same = (a, b) =>
  Array.isArray(a) &&
  Array.isArray(b) &&
  a.length === b.length &&
  a.every((byte, index) => byte === b[index])

/**
 * A product socket that answers the methods this screen calls. `scenario`
 * is the case: linking off, refused, or on, with whatever is already open.
 */
function scriptedGateway(scenario) {
  const invitations = [...(scenario.invitations ?? [])]
  // The saved web tunnel; a quick one is ready at its address once the
  // gateway has restarted with it.
  const tunnel = { enabled: false, mode: "quick", ...(scenario.tunnel ?? {}) }
  let devices = [...(scenario.devices ?? [])]
  let subscriptions = 0
  const unexpected = []
  const cancellations = []
  const enrollees = []
  const readWaiters = []
  const heldReads = []
  const known = new Set([
    "server.health",
    "channel.list",
    "mcpServers.list",
    "terminal.list",
    "agents.describe",
    "agents.list",
    "voice.status",
    "share.received",
    "share.candidates",
    "org.linkStatus",
    "budget.list",
    "workspace.publish",
    "conversation.subscribeList",
    "conversation.unsubscribe",
    "auth.session",
    "credential.list",
    "credential.revoke",
    "pairing.pending",
    "pairing.create",
    "pairing.cancel",
    "pairing.status",
    "pairing.approve",
    "pairing.deny",
    "pairing.setLinking",
    "pairing.setTunnel",
    "pairing.tunnel",
  ])

  function reply(method, params, publish) {
    if (!known.has(method)) {
      unexpected.push(method)
      return { ok: false, error: { code: "invalid_request", message: "not this check" } }
    }
    if (method === "workspace.publish") return publish(params)
    if (method === "server.health")
      return {
        ok: true,
        payload: { ok: true, runtimeStatus: "ready", uptimeMs: 1 },
      }
    // The window tells the gateway what it shows; held as sent.
    if (method === "workspace.publish")
      return { ok: true, payload: { revision: params.revision, applied: true } }
    // The workspace follows the (empty) list; its frame is sent by `route`.
    if (method === "conversation.subscribeList") {
      subscriptions += 1
      return { ok: true, payload: { subscriptionId: String(subscriptions) } }
    }
    if (method === "conversation.unsubscribe") return { ok: true, payload: {} }
    if (method === "auth.session") return { ok: true, payload: sessionReady }
    // The workspace's channel picker reads the channels; none here.
    if (method === "channel.list")
      return { ok: true, payload: { channels: [], complete: true } }
    // Connections opens its read-only MCP inventory before Linked devices.
    if (method === "mcpServers.list")
      return {
        ok: true,
        payload: { complete: true, revision: "linked-devices-fixture", servers: [] },
      }
    if (method === "terminal.list") return { ok: true, payload: { terminals: [] } }
    if (method === "agents.describe") return { ok: true, payload: agentsDescribed }
    if (method === "agents.list")
      return {
        ok: true,
        payload: {
          defaultAgent: "claude",
          nativeHooks: { claude: "off", codex: "off" },
          launchSources: [],
          agents: [
            {
              agent: "claude",
              launchSource: "default",
              defaultModel: "claude-sonnet-5",
              models: [
                {
                  modelId: "claude-sonnet-5",
                  displayName: "Claude Sonnet 5",
                  maxContextWindowTokens: 200000,
                  reasoning: true,
                  imageInput: true,
                  approvalModes: [
                    {
                      id: "ask",
                      name: "Provider asks",
                      description: "The provider requests approval where required.",
                    },
                  ],
                },
              ],
            },
          ],
        },
      }
    if (method === "voice.status")
      return { ok: true, payload: { keySaved: false, model: "gpt-realtime" } }
    if (method === "share.received")
      return { ok: true, payload: { shares: [], serverNowMs: Date.now() } }
    if (method === "share.candidates")
      return { ok: true, payload: { people: [], teams: [], complete: true } }
    if (method === "org.linkStatus") return { ok: true, payload: {} }
    if (method === "budget.list")
      return { ok: true, payload: { revision: 0, limits: [] } }
    if (method === "credential.list")
      return { ok: true, payload: { credentials: devices } }
    if (method === "credential.revoke") {
      devices = devices.filter((item) => item.id !== params?.credentialId)
      return { ok: true, payload: { credentialId: params?.credentialId, revision: 1 } }
    }
    // Answered whether linking is on or off. The gateway restarts to apply
    // it: `route` closes the socket, and the next one finds the new mode.
    if (method === "pairing.setLinking") {
      scenario.mode = params?.enabled ? "on" : "off"
      return { ok: true, payload: { enabled: params?.enabled, applies: "restarting" } }
    }
    if (scenario.mode === "off")
      return { ok: false, error: { code: "pairing_not_configured", message: "off" } }
    if (scenario.mode === "refused")
      return { ok: false, error: { code: "forbidden", message: "no" } }
    if (method === "pairing.setTunnel") {
      tunnel.enabled = params?.enabled === true
      tunnel.mode = params?.mode ?? tunnel.mode
      return {
        ok: true,
        payload: { enabled: tunnel.enabled, mode: tunnel.mode, applies: "restarting" },
      }
    }
    if (method === "pairing.tunnel")
      return {
        ok: true,
        payload: {
          enabled: tunnel.enabled,
          mode: tunnel.mode,
          hasToken: false,
          ingress: "127.0.0.1:47651",
          status: tunnel.enabled ? "ready" : "off",
          ...(tunnel.enabled
            ? { address: "https://linked-check.trycloudflare.com" }
            : {}),
          relay: nessaRelay,
        },
      }
    if (method === "pairing.pending")
      return { ok: true, payload: { complete: true, items: invitations } }
    if (method === "pairing.create") {
      enrollees.push(params?.enrollee)
      if (params?.enrollee !== "ownerPhone")
        return {
          ok: false,
          error: { code: "invalid_request", message: "owner phone required" },
        }
      if (invitations.some((item) => item.phase === "available"))
        return { ok: false, error: { code: "pairing_slot_occupied", message: "open" } }
      const created = status({
        class: ownerPhoneClass,
        expiresAtMs: scenario.expire ? 1 : Date.now() + 120_000,
      })
      invitations.push(created)
      return { ok: true, payload: { code: "ABCD-2345", status: created } }
    }
    const id = params?.invitationId
    const found = invitations.find((item) => same(item.invitationId, id))
    if (method === "pairing.cancel") {
      cancellations.push(params?.invitationId)
      if (!found)
        return { ok: false, error: { code: "pairing_not_found", message: "gone" } }
      const at = invitations.indexOf(found)
      invitations.splice(at, 1)
      return {
        ok: true,
        payload: status({
          class: found.class,
          phase: "terminal",
          terminal: {
            cause: "cancelled",
            initiator: { kind: "principal", principalId: "owner" },
          },
        }),
      }
    }
    if (method === "pairing.approve") {
      if (!found)
        return { ok: false, error: { code: "pairing_not_found", message: "gone" } }
      found.phase = "approved"
      return {
        ok: true,
        payload: { status: found, activationStopped: "retryable" },
      }
    }
    return { ok: false, error: { code: "invalid_request", message: "not this check" } }
  }

  function route(socket) {
    let publication
    const publish = (params) => {
      const { windowId, revision } = params ?? {}
      if (
        typeof windowId !== "string" ||
        !/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/.test(
          windowId,
        ) ||
        !Number.isSafeInteger(revision) ||
        revision < 0
      )
        return { ok: false, error: { code: "invalid_request", message: "publication" } }
      const held = publication?.windowId === windowId ? publication.revision : undefined
      const applied = held === undefined || revision >= held
      if (applied) publication = { windowId, revision }
      return { ok: true, payload: { revision: applied ? revision : held, applied } }
    }
    const nonce = `linked-${Math.random().toString(16).slice(2)}`
    // Events continue the socket's one sequence, after the challenge's.
    let seq = 1
    socket.send(
      JSON.stringify({
        type: "event",
        event: "session.challenge",
        seq: 1,
        stateVersion: 0,
        payload: { minVersion: 1, maxVersion: 1, nonce, expiresAt: 2_000_000_000 },
      }),
    )
    socket.onMessage((raw) => {
      let frame
      try {
        frame = JSON.parse(String(raw))
      } catch {
        return
      }
      if (!frame || typeof frame.id !== "string") return
      if (frame.method === "session.authenticate") {
        const matches = frame.params?.nonce === nonce
        socket.send(
          JSON.stringify(
            matches
              ? { type: "res", id: frame.id, ok: true, payload: sessionReady }
              : {
                  type: "res",
                  id: frame.id,
                  ok: false,
                  error: { code: "unauthorized", message: "nonce" },
                },
          ),
        )
        return
      }
      const result = reply(frame.method, frame.params, publish)
      // Freeze the read at its original observation, before a later cancel
      // mutates the fixture. FIFO release exercises the reducer's sequence fence.
      const response = JSON.stringify({ type: "res", id: frame.id, ...result })
      const held = frame.method === "pairing.pending" ? readWaiters.shift() : null
      if (held) {
        heldReads.push(() => socket.send(response))
        held()
      } else socket.send(response)
      if (
        (frame.method === "pairing.setLinking" || frame.method === "pairing.setTunnel") &&
        result.ok
      )
        setTimeout(
          () =>
            void socket.close({
              code: 1012,
              reason: JSON.stringify({ code: "gateway_restarting", retryable: true }),
            }),
          100,
        )
      if (frame.method === "conversation.subscribeList" && result.ok) {
        seq += 1
        socket.send(
          JSON.stringify({
            type: "event",
            event: "conversation.listed",
            seq,
            stateVersion: 0,
            payload: {
              subscriptionId: result.payload.subscriptionId,
              replace: true,
              conversations: [],
              removed: [],
              complete: true,
              serverNowMs: Date.now(),
            },
          }),
        )
      }
    })
  }

  return {
    route,
    unexpected,
    cancellations,
    enrollees,
    replaceInvitations: (items) => invitations.splice(0, invitations.length, ...items),
    holdNextRead: () =>
      new Promise((resolve, reject) => {
        const timer = setTimeout(
          () => reject(new Error("quiet read did not arrive in 5 seconds")),
          5_000,
        )
        readWaiters.push(() => {
          clearTimeout(timer)
          resolve()
        })
      }),
    releaseReads: () => {
      for (const release of heldReads.splice(0)) release()
    },
  }
}

function gatewayUrl(url) {
  const page = new URL(url)
  page.searchParams.set("gateway", "1")
  return page.href
}

async function openGateway(browser, url, scenario) {
  const gate = scriptedGateway(scenario)
  const opened = await openPage(browser, {
    url: gatewayUrl(url),
    layout: "columns",
    width: 1200,
    height: 900,
    preparePage: scenario.clock ? async (page) => page.clock.install() : undefined,
    beforeLoad: async (context) => {
      const ok = (route) =>
        route.fulfill({ status: 200, contentType: "application/json", body: "{}" })
      await context.route("**/browser/check", ok)
      await context.route("**/browser/login", ok)
      await context.routeWebSocket(/\/browser\/session/, gate.route)
    },
  })
  return { ...opened, gate }
}

async function showLinked(page) {
  if (!(await page.$(css.settings))) await page.keyboard.press(keys.settings)
  await need(page, css.settings, "Settings")
  await page.locator(css.settingsCategory, { hasText: names.connections }).click()
  await page.locator(css.settingsTab, { hasText: names.linkedDevices }).click()
  await page.waitForFunction(
    (selector) => {
      const phase = document.querySelector(selector)?.getAttribute("data-linked")
      return phase && phase !== "checking"
    },
    css.linked,
    { timeout: 15_000 },
  )
}

async function panelText(page) {
  return page.locator(css.settingsPanel).innerText()
}

function rawCodesIn(text) {
  return wireCodes.filter((code) => text.includes(code))
}

async function laidOut(page) {
  return page.evaluate(
    ({ panel, linked, dialog }) => {
      const bounds = document.querySelector(panel)?.getBoundingClientRect()
      const root = document.querySelector(linked)?.getBoundingClientRect()
      if (!bounds || !root) return ["the linked devices page was not measured"]
      const outside = []
      if (root.left < bounds.left - 1 || root.right > bounds.right + 1)
        outside.push("the page is wider than the settings panel")
      // The pairing modal, when open, fits the window with nothing cut inside it.
      const modal = document.querySelector(dialog)
      if (modal) {
        const box = modal.getBoundingClientRect()
        // Settings is a fixed layer over the window: a modal portalled past it
        // is in the page and drawn underneath, unseen.
        if (!modal.closest("[data-settings-layers]"))
          outside.push(
            "the pairing modal is not inside Settings, so it is drawn under it",
          )
        if (
          box.left < 0 ||
          box.top < 0 ||
          box.right > innerWidth ||
          box.bottom > innerHeight
        )
          outside.push("the pairing modal does not fit the window")
        for (const part of modal.querySelectorAll(
          '[data-slot="signal-orb"], [data-slot="pairing-code"]',
        )) {
          const inner = part.getBoundingClientRect()
          if (inner.left < box.left - 1 || inner.right > box.right + 1)
            outside.push(`${part.getAttribute("data-slot")} is wider than the modal`)
        }
      }
      return outside
    },
    { panel: css.settingsPanel, linked: css.linked, dialog: css.pairingDialog },
  )
}

const meta = {
  name: "linked-devices",
  summary: "Linked devices: off, toggle, tunnel, refused, pair, approve, revoke, expired",
  defaults: { engine: "chromium,webkit" },
  help: `
Usage: node verification/desktop/scripts/linked-devices.mjs [options]

Per engine, against a scripted product session (and one sample page):
  pending    no gateway: the page is pending and offers no pairing
  off        linking off: the switch can be turned, no config hint, no group title, no pair control
  toggle     turning the switch on restarts the gateway, and the page comes back on
  tunnel     the web tunnel turns on across a restart and shows its address; named says where to route
  refused    this sign-in cannot pair; recover-owner is named
  pair       a code and one orb in a modal; Escape hides it, Show code brings it back, Cancel clears it
  approve    a claimed device's fingerprint; Approve stays on a retryable stop
  revoke     a linked device is revoked only after confirm; the owner credential is not listed
  expired    a code already past its deadline reads as expired
  fit        the page is not wider than the settings panel
  codes      no wire code is on the page`,
}

await main(meta, async ({ options, rep, url }) => {
  await withEngines(options, rep, async (engine, browser) => {
    const step = (name, body) => attempt(rep, { engine, name }, body)

    await step("pending", async () => {
      const opened = await openPage(browser, {
        url,
        layout: "columns",
        width: 1200,
        height: 900,
      })
      try {
        await showLinked(opened.page)
        const phase = await opened.page.locator(css.linked).getAttribute("data-linked")
        const text = await panelText(opened.page)
        return {
          phase,
          failures: [
            phase === "pending" ? null : `phase was ${phase}, expected pending`,
            text.includes("Not available yet")
              ? null
              : "the pending sentence was missing",
            (await opened.page.locator(selectorFor.linkedAction("pair")).count()) === 0
              ? null
              : "a pair control was offered with no gateway",
            ...rawCodesIn(text).map((code) => `wire code on the page: ${code}`),
          ].filter(Boolean),
        }
      } finally {
        await opened.close()
      }
    })

    async function gatewayStep(name, scenario, check) {
      await step(name, async () => {
        const opened = await openGateway(browser, url, scenario)
        try {
          await showLinked(opened.page)
          const failures = await check(opened.page, opened.gate)
          const text = await panelText(opened.page)
          return {
            failures: [
              ...failures,
              ...rawCodesIn(text).map((code) => `wire code on the page: ${code}`),
              ...opened.gate.unexpected.map((method) => `unexpected method ${method}`),
            ],
          }
        } finally {
          opened.gate.releaseReads()
          await opened.close()
        }
      })
    }

    await gatewayStep("off", { mode: "off" }, async (page) => {
      const phase = await page.locator(css.linked).getAttribute("data-linked")
      const toggle = page.locator(css.linkingSwitch)
      const text = await panelText(page)
      return [
        phase === "off" ? null : `phase was ${phase}, expected off`,
        (await toggle.getAttribute("aria-checked")) === "false"
          ? null
          : "the switch read on",
        (await toggle.isDisabled()) ? "the switch could not be turned" : null,
        text.includes("config.json") ? "the config.json hint is still shown" : null,
        (await page
          .locator(`${css.linked} [data-slot="settings-group-title"]`, {
            hasText: "Native linking",
          })
          .count()) === 0
          ? null
          : "the Native linking group title is still shown",
        (await page.locator(selectorFor.linkedAction("pair")).count()) === 0
          ? null
          : "pair was offered while linking is off",
      ].filter(Boolean)
    })

    await gatewayStep("toggle", { mode: "off" }, async (page) => {
      const toggle = page.locator(css.linkingSwitch)
      await toggle.click()
      await page.waitForFunction(
        (selector) =>
          document.querySelector(selector)?.getAttribute("data-linked") === "on",
        css.linked,
        { timeout: 20_000 },
      )
      return [
        (await toggle.getAttribute("aria-checked")) === "true"
          ? null
          : "the switch read off",
        (await page.locator(selectorFor.linkedAction("pair")).count()) === 1
          ? null
          : "pair was not offered once linking came back on",
      ].filter(Boolean)
    })

    await gatewayStep("tunnel", { mode: "on" }, async (page) => {
      const folded = [
        (await page.locator(css.tunnel).count()) === 0
          ? null
          : "an off tunnel was shown before clicking More options",
      ]
      await page.locator(css.tunnelMore).click()
      // Linking and the tunnel are read independently. Wait for this read before
      // checking its off-state sentence rather than sampling the loading state.
      await page.waitForFunction(
        (selector) => document.querySelector(selector)?.dataset.tunnelEnabled === "false",
        css.tunnel,
        { timeout: 10_000 },
      )
      const text = await panelText(page)
      const toggle = page.locator(css.tunnelSwitch)
      const before = [
        ...folded,
        text.includes("through the Nessa relay") ? null : "the tunnel did not read off",
        text.includes("changes whenever cloudflared")
          ? null
          : "the quick address was not said to change",
      ]
      await toggle.click()
      await page.waitForSelector(css.tunnelAddress, { timeout: 20_000 })
      const address = await page.locator(css.tunnelAddress).innerText()
      await page.locator("[data-tunnel-mode] button", { hasText: "Named" }).click()
      const named = await panelText(page)
      return [
        ...before,
        (await toggle.getAttribute("aria-checked")) === "true"
          ? null
          : "the tunnel switch read off once the gateway was back",
        address === "https://linked-check.trycloudflare.com"
          ? null
          : `the address read ${address}`,
        named.includes("http://127.0.0.1:47651")
          ? null
          : "a named tunnel did not say where to route its hostname",
        named.includes("never changes") ? null : "a named address was not said to stay",
      ].filter(Boolean)
    })

    await gatewayStep(
      "tunnel-off",
      { mode: "on", tunnel: { enabled: true } },
      async (page) => {
        await page.waitForSelector(css.tunnelAddress, { timeout: 20_000 })
        const shown = [
          (await page.locator(css.tunnelMore).count()) === 0
            ? null
            : "an active tunnel was folded under More options",
        ]
        await page.locator(css.tunnelSwitch).click()
        await page.waitForFunction(
          (selector) =>
            document
              .querySelector(selector)
              ?.textContent?.includes("Restarting the gateway"),
          css.tunnel,
          { timeout: 5_000 },
        )
        const settled = await page
          .waitForFunction(
            ([group, more]) => {
              const open = document.querySelector(group)
              return (
                document.querySelector(more) !== null ||
                (open?.dataset.tunnelEnabled === "false" &&
                  !open.textContent?.includes("Restarting the gateway"))
              )
            },
            [css.tunnel, css.tunnelMore],
            { timeout: 20_000 },
          )
          .then(() => true)
          .catch(() => false)
        return [
          ...shown,
          settled ? null : "the tunnel did not read off after it was turned off",
          (await page.locator(css.tunnelSwitch).isVisible())
            ? null
            : "the tunnel switch was folded away after it was turned off",
          (await page.locator(css.tunnelMore).count()) === 0
            ? null
            : "More options came back after the tunnel was turned off",
          (await page.locator(css.tunnelSwitch).count()) === 0 ||
          (await page.locator(css.tunnelSwitch).getAttribute("aria-checked")) === "false"
            ? null
            : "the tunnel switch did not read off",
        ].filter(Boolean)
      },
    )

    await gatewayStep("refused", { mode: "refused" }, async (page) => {
      const phase = await page.locator(css.linked).getAttribute("data-linked")
      const text = await panelText(page)
      return [
        phase === "refused" ? null : `phase was ${phase}, expected refused`,
        text.includes("auth recover-owner") ? null : "recover-owner was not named",
        (await page.locator(selectorFor.linkedAction("pair")).count()) === 0
          ? null
          : "pair was offered to a refused sign-in",
        (await page.locator("[data-credential]").count()) === 0
          ? null
          : "a device was listed for a refused sign-in",
      ].filter(Boolean)
    })

    await gatewayStep("pair", { mode: "on" }, async (page) => {
      await page.locator(selectorFor.linkedAction("pair")).click()
      const dialog = page.locator(css.pairingDialog)
      const cancel = dialog.locator(selectorFor.linkedAction("cancel"))
      await page.waitForFunction(
        (selector) => {
          const button = document.querySelector(selector)
          return button && !button.disabled
        },
        `${css.pairingDialog} ${selectorFor.linkedAction("cancel")}`,
        { timeout: 10_000 },
      )
      const shown = (
        await dialog.locator('[data-slot="pairing-code-value"]').innerText()
      ).replace(/\s+/g, "")
      const orbs = {
        signal: await dialog.locator(css.signalOrb).count(),
        qr: await page.locator(css.qrOrb).count(),
        onPage: await page.locator(`${css.linked} ${css.pairingCode}`).count(),
      }
      const fit = await laidOut(page)
      // Escape closes the modal and leaves the code open; the row shows it
      // again, and focus is on it.
      await page.keyboard.press("Escape")
      await dialog.waitFor({ state: "detached", timeout: 10_000 })
      const returned = await page
        .waitForFunction(
          (selector) => document.activeElement === document.querySelector(selector),
          selectorFor.linkedAction("show"),
          { timeout: 5_000 },
        )
        .then(() => true)
        .catch(() => false)
      await page.locator(selectorFor.linkedAction("show")).click()
      await dialog.waitFor({ timeout: 10_000 })
      const again = (
        await dialog.locator('[data-slot="pairing-code-value"]').innerText()
      ).replace(/\s+/g, "")
      await cancel.click()
      await dialog.waitFor({ state: "detached", timeout: 10_000 })
      return [
        shown === "ABCD2345" ? null : `the code was ${shown}`,
        again === shown ? null : `the code shown again was ${again}`,
        orbs.signal === 1 ? null : `signal orbs in the modal: ${orbs.signal}`,
        orbs.qr === 0 ? null : `qr orbs: ${orbs.qr}`,
        orbs.onPage === 0
          ? null
          : "the code was drawn on the page, not only in the modal",
        returned ? null : "focus did not return to Show code when the modal closed",
        (await page.locator(selectorFor.linkedAction("pair")).count()) === 1
          ? null
          : "Pair a device was not offered again after cancelling",
        ...fit,
      ].filter(Boolean)
    })

    for (const target of ["modal", "row"]) {
      await gatewayStep(
        `cancel-during-poll-${target}`,
        {
          mode: "on",
          clock: true,
          ...(target === "row"
            ? { invitations: [status({ phase: "available", class: ownerPhoneClass })] }
            : {}),
        },
        async (page, gate) => {
          if (target === "modal") {
            await page.locator(selectorFor.linkedAction("pair")).click()
            await page.locator(css.pairingDialog).waitFor({ timeout: 10_000 })
          }
          const cancel = page.locator(
            target === "modal"
              ? `${css.pairingDialog} ${selectorFor.linkedAction("cancel")}`
              : `${css.linked} ${selectorFor.linkedAction("cancel")}`,
          )
          const press = await cancel.evaluateHandle((button) => {
            const observed = []
            button.addEventListener(
              "pointerdown",
              () =>
                observed.push({
                  disabled: button.disabled,
                  busy:
                    document
                      .querySelector('[data-setting="linked-devices"][data-connection]')
                      ?.getAttribute("aria-busy") === "true",
                }),
              { once: true },
            )
            return observed
          })
          try {
            const box = await cancel.boundingBox()
            if (!box) throw new Error("Cancel has no pointer target")
            await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
            await page.mouse.down()
            const initial = await press.jsonValue()
            if (initial.length !== 1 || initial[0].disabled || initial[0].busy)
              throw new Error("Cancel did not start enabled and quiet")
            const polling = gate.holdNextRead()
            await page.clock.fastForward(4_000)
            await polling
            if (!(await cancel.isEnabled()))
              throw new Error("quiet polling disabled Cancel during its pointer gesture")
            if ((await page.locator(css.linked).getAttribute("aria-busy")) === "true")
              throw new Error("quiet polling marked the tab busy during the gesture")
            const reconciling = gate.holdNextRead()
            await page.mouse.up()
            await reconciling
            if (JSON.stringify(gate.cancellations) !== JSON.stringify([invitationId]))
              throw new Error("Cancel did not target exactly the held invitation once")
            if (
              JSON.stringify(gate.enrollees) !==
              JSON.stringify(target === "modal" ? ["ownerPhone"] : [])
            )
              throw new Error(
                "phone cancellation changed enrollment consent or created again",
              )
            if ((await page.locator(css.pairingDialog).count()) !== 0)
              throw new Error("confirmed cancellation left its modal open")
            // The old available snapshot is delivered before the new empty
            // reconciliation snapshot on the same socket. Neither may revive
            // a code or a hidden invitation after the captured cancellation.
            gate.releaseReads()
            await page.waitForFunction(
              (selector) => {
                const button = document.querySelector(selector)
                return button && !button.disabled
              },
              selectorFor.linkedAction("pair"),
              { timeout: 10_000 },
            )
            return [
              (await page.locator(selectorFor.linkedAction("show")).count()) === 0
                ? null
                : "the old poll restored the code",
              gate.cancellations.length === 1
                ? null
                : "a late read replayed cancellation",
              ...(await laidOut(page)),
            ].filter(Boolean)
          } finally {
            await page.mouse.up()
            await press.dispose()
          }
        },
      )
    }

    await gatewayStep(
      "cancel-retarget",
      {
        mode: "on",
        clock: true,
        invitations: [status({ phase: "available", class: ownerPhoneClass })],
      },
      async (page, gate) => {
        const cancel = page.locator(`${css.linked} ${selectorFor.linkedAction("cancel")}`)
        const old = await cancel.elementHandle()
        if (!old) throw new Error("the held invitation has no Cancel target")
        try {
          const box = await cancel.boundingBox()
          if (!box || !(await cancel.isEnabled()))
            throw new Error("Cancel is not actionable")
          await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
          await page.mouse.down()
          const other = invitationId.map((byte) => byte + 16)
          const otherHex = other
            .map((byte) => byte.toString(16).padStart(2, "0"))
            .join("")
          gate.replaceInvitations([
            status({
              invitationId: other,
              consentId: Array.from({ length: 16 }, () => 3),
              class: ownerPhoneClass,
              phase: "available",
            }),
          ])
          await page.clock.fastForward(4_000)
          await page
            .locator(
              `${selectorFor.linkedAction("cancel")}[data-invitation="${otherHex}"]`,
            )
            .waitFor({ timeout: 10_000 })
          if (await old.evaluate((button) => button.isConnected))
            throw new Error("the pressed Cancel target was rebound to another invitation")
          await page.mouse.up()
          await cancel.click()
          await page
            .locator(selectorFor.linkedAction("pair"))
            .waitFor({ timeout: 10_000 })
          return [
            JSON.stringify(gate.cancellations) === JSON.stringify([other])
              ? null
              : "the stale gesture cancelled or retargeted an invitation",
            gate.enrollees.length === 0 ? null : "cancellation created an invitation",
          ].filter(Boolean)
        } finally {
          await page.mouse.up()
          await old.dispose()
        }
      },
    )

    await gatewayStep(
      "approve",
      {
        mode: "on",
        invitations: [status({ phase: "claimed", claimedDeviceKey: deviceKey })],
      },
      async (page) => {
        await page.waitForSelector(css.fingerprint, { timeout: 10_000 })
        const before = await panelText(page)
        await page.locator(selectorFor.linkedAction("approve")).click()
        await page.waitForSelector(css.linkedNotice, { timeout: 10_000 })
        const after = await panelText(page)
        return [
          before.includes("182F") ? null : "the fingerprint was not shown",
          after.includes("Try again") ? null : "the retryable stop was not said",
          (await page.locator(selectorFor.linkedAction("approve")).count()) === 1
            ? null
            : "Approve was withdrawn",
        ].filter(Boolean)
      },
    )

    await gatewayStep(
      "revoke",
      {
        mode: "on",
        devices: [
          credential("device-1", ["conversation.read"]),
          credential("owner-credential", ["conversation.read", "credential.manage"]),
        ],
      },
      async (page) => {
        const rows = await page
          .locator("[data-credential]")
          .evaluateAll((nodes) =>
            nodes.map((node) => node.getAttribute("data-credential")),
          )
        await page.locator(selectorFor.linkedAction("revoke")).click()
        const asked = await panelText(page)
        await page.locator(selectorFor.linkedAction("confirm-revoke")).click()
        await page.waitForSelector(css.linkedNotice, { timeout: 10_000 })
        const after = await panelText(page)
        return [
          rows.includes("owner-credential") ? "the session credential was listed" : null,
          rows.includes("device-1") ? null : "the linked device was not listed",
          asked.includes("Revoke this device?") ? null : "revoke was not asked",
          after.includes("next time it reads") ? null : "the revoke sentence was missing",
        ].filter(Boolean)
      },
    )

    await gatewayStep("expired", { mode: "on", expire: true }, async (page) => {
      await page.locator(selectorFor.linkedAction("pair")).click()
      await page.waitForSelector(
        `${css.pairingDialog} ${css.pairingCode}[data-state="expired"]`,
        { timeout: 10_000 },
      )
      const text = await page.locator(css.pairingDialog).innerText()
      const orbs = await page.locator(`${css.pairingDialog} ${css.signalOrb}`).count()
      return [
        text.includes("This code has expired")
          ? null
          : "the expired sentence was missing",
        orbs === 0 ? null : "an expired code still drew an orb",
      ].filter(Boolean)
    })
  })
})
