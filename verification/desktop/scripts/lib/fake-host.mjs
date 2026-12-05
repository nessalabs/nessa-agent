/**
 * The desktop app's host, faked for a page: what `gateway-states.mjs` and
 * `gateway-window.mjs` run the real frontend against, so `host.kind` is
 * native and `main.tsx` composes `hostGateway` over IPC.
 */

import timing from "../../../../src/host/startup-timing.json" with { type: "json" }

/**
 * A host that can be held in startup: the session storage key that holds it
 * (`gatewayHost`'s `starting`), and how long it holds the desktop window's
 * read meanwhile — the real host's own number (`desktop_startup_wait` in
 * `src-tauri`), from the file both read.
 */
export const STARTING = {
  key: "nessa-fake-host-starting",
  waitMs: timing.desktopStartupWaitMs,
}

/**
 * Installed before the page's own scripts, as Tauri installs its IPC. The
 * endpoint and credential commands answer as the scenario says, and are
 * counted (the endpoint's asks timed too); every other command waits
 * forever, as an unanswered host does.
 *
 * With `notices`, the host also keeps the system's review notices as
 * `src-tauri/src/review_notices` does: notices are allowed, each
 * `review_notice_sync` set is diffed against the notices up (posted and
 * withdrawn are counted), and `window.__fakeHostOpenNotice(conversationId)`
 * is the person clicking one, sent to the window as the host's event. What
 * is up is kept in session storage, so a reloaded window must take back
 * what it no longer waits on, as it must from the real host.
 *
 * Given `starting` (`STARTING`), while its key is set in session storage the
 * host is still starting the gateway: the endpoint is answered once the key
 * is removed, as the real host holds the desktop window's read through a
 * startup still running (`GatewayReader`), and refused as still starting if
 * it is still set after `waitMs` — no failure, so the window keeps trying
 * (each such refusal is counted in `window.__fakeHostStillStarting`). A key
 * whose value is a number of milliseconds holds that launch's read for that
 * long instead, so a scenario can outlast the hold without waiting out the
 * real one. A scenario sets it before a reload and removes it once the
 * gateway is "up": a launch.
 *
 * A new channel's pickers answer from `window.__fakeHostPicks`: the next
 * folder chosen (`folders`, null for a cancel) and the next files or folders
 * (`resources`, an array per pick), each taken once, in order; a pick with
 * none queued is a cancel. Each pick is counted in `window.__fakeHostPicked`
 * with the kind it asked for. The home folder is `window.__fakeHostHome`.
 * Files dragged onto the window are a step's to send, as the host's
 * `nessa://paths-dragging`, `nessa://paths-drop-began` and
 * `nessa://paths-dropped` (`__fakeHostEmit`).
 *
 * Every window may ask for setup again (`replay_onboarding`, from Settings),
 * which is counted in `window.__fakeHostReplays`. Given `setup`, the page is
 * the setup window the real host opens for that ask: the host says it started
 * (`host_startup`) and that its gateway is up (`gateway_startup`), takes the
 * reveal, and keeps each handoff's arguments in
 * `window.__fakeHostSetupFinishes` with whether the setup window was still
 * on screen (`windowShown`), answering as a handoff that closed setup.
 * It says there is no linger question (a host with no logind), and answers
 * where its menu bar icon is (`setup_tray_point`), 80 px in from the page's
 * top right, counting each ask in `window.__fakeHostTrayAsks`.
 *
 * Every page's host carries the call pill as `src-tauri/src/call_pill.rs`
 * does: a desktop page says what its call looks like (`call_pill_set`, null
 * for no call) and whether a pane shows the call's chat, and while that
 * page is not in front, or no pane shows the chat, the picture reaches a
 * pill page (`call.html`) as `nessa://call-pill-picture` and answers its
 * `call_pill_read`; in front with the chat shown, or with no call, the pill
 * gets null. A pill
 * page's `call_pill_press` reaches the desktop page as
 * `nessa://call-pill-press`. A browser tab cannot lose the front on its
 * own, so `window.__fakeHostDesktopInFront(false)` says the desktop window
 * did. The two pages are two tabs here, so this host's two halves talk over
 * a broadcast channel. Tellings are counted in `window.__fakeHostPill.sets`.
 * A pill command with other arguments than the real one takes is refused.
 *
 * Given `panel`, the page is the menu-bar panel: the host says it started and
 * its gateway is up, as for setup, takes event listeners, answers the
 * panel's size (`panel_size`) with the page's own, and says setup chose no
 * agent (`chosen_agent`).
 *
 * Every page's host zooms a desktop page as `src-tauri/src/desktop_window.rs`
 * does: `desktop_zoom` takes `zoom`, a finite number greater than 0 and
 * nothing else, and each zoom taken is kept in `window.__fakeHostZooms`, in
 * order; anything else is refused. Given `zoomSteps` (the list the real host
 * reads, `src/host/window-zoom.json`), a zoom that is not one of them is
 * refused as the real host refuses it. A browser page cannot be zoomed from
 * a script, so the fake only records: a step that wants the page laid out as
 * the zoomed webview lays it out narrows the viewport by the zoom itself.
 *
 * Every page's host keeps installed apps as `src-tauri/src/installed_apps.rs`
 * does. The system's Install/Cancel dialog (`installed_app_confirm`) answers
 * from `window.__fakeHostAppAnswers`, each taken once, in order, Cancel when
 * none is queued; each ask is kept in `window.__fakeHostAppConfirms`. Placing
 * a launcher (`installed_app_place`, and `installed_app_open` before it runs
 * the app) is kept in `window.__fakeHostAppPlaced`; an app opened is running
 * until `installed_app_stop`, and each open is kept in
 * `window.__fakeHostAppOpens`. Removing a launcher (`installed_app_remove`)
 * is refused while the app runs, as the host refuses it, and is kept in
 * `window.__fakeHostAppRemoved`. Keeping only the gateway's apps
 * (`installed_app_keep_only`) stops and removes every other launcher, kept in
 * `window.__fakeHostAppRemoved` too. A dynamic app's credential
 * (`installed_app_credential`) is kept with its launcher, and each one handed
 * is kept in `window.__fakeHostAppCredentials`, refused unless the app may run
 * its own program here; a launcher removed loses it. What an app asks for on
 * this computer (`desktop` in its manifest, and running its program when it
 * names a server) is
 * granted as the host grants it: the bytes the dialog was answered Install
 * for, once placed, are granted all they ask; other bytes keep what was
 * granted for that digest, or nothing (`installed_app_grants`).
 * `installed_app_set_grant` turns one on or off, kept in
 * `window.__fakeHostAppGrantChanges`; turning on `localCode` takes the next
 * of `window.__fakeHostAppAnswers` as its dialog's answer, and either way
 * stops the app, and turning it off drops its credential.
 * Opening or stopping tells the desktop window
 * `nessa://installed-apps-changed`. The fake does not verify the bytes or run
 * an app; the real host does, its unit tests hold the launchers, and the
 * Linux native smoke runs `nessa-app-host` itself.
 */
export function gatewayHost({
  endpoint,
  credential,
  notices = false,
  starting = null,
  setup = false,
  panel = false,
  zoomSteps = null,
}) {
  // Setup and the panel both wait for the host to say it is up.
  const started = setup || panel
  // The host's events for files and folders dragged onto the window. Here,
  // not beside the function: the page runs this function's text alone.
  const APPS_CHANGED = "nessa://installed-apps-changed"
  // Placed launchers by app, and the apps running now.
  const launchers = new Map()
  const runningApps = new Set()
  const appCredentials = new Map()
  // By app: what its placed bytes ask for, the digest Install was pressed
  // for, and what is granted for which digest.
  const appAsks = new Map()
  const approvedApps = new Map()
  const appGrants = new Map()
  window.__fakeHostAppGrantChanges = []
  window.__fakeHostAppCredentials = []
  window.__fakeHostAppAnswers = []
  window.__fakeHostAppConfirms = []
  window.__fakeHostAppOpens = []
  window.__fakeHostAppPlaced = []
  window.__fakeHostAppRemoved = []
  const DRAGGED_EVENTS = new Set([
    APPS_CHANGED,
    "nessa://paths-dragging",
    "nessa://paths-drop-began",
    "nessa://paths-dropped",
  ])
  // The host's typed refusals (`SurfaceCommandError`). The page maps the
  // reason; a sentence here would be an untyped failure.
  const notReady = { reason: "not-ready" }
  const stillStartingRefusal = { reason: "still-starting" }
  const notProvisioned = { reason: "not-provisioned" }
  let callbacks = 0
  const handlers = new Map()
  const asked = { load_gateway_endpoint: 0, load_surface_credential: 0 }
  window.__fakeHostAsked = asked
  // When each endpoint ask came, in the page's `performance.now()`.
  window.__fakeHostAskTimes = []
  window.__fakeHostStillStarting = 0
  window.__fakeHostReplays = 0
  window.__fakeHostZooms = []
  window.__fakeHostSetupFinishes = []
  window.__fakeHostTrayAsks = 0
  window.__fakeHostPicks = { folders: [], resources: [] }
  window.__fakeHostPicked = []
  window.__fakeHostHome = "/home/person"
  // Who listens for which host event, so a step can send one as the host
  // would, once something is listening for it.
  const listening = []
  const listeners = (event) =>
    listening.filter((each) => each.event === event && handlers.has(each.id))
  window.__fakeHostListening = (event) => listeners(event).length
  window.__fakeHostEmit = (event, payload) => {
    const reached = listeners(event)
    for (const { id } of reached) handlers.get(id)({ event, id, payload })
    return reached.length
  }
  // The call pill, between this page and the other tab.
  const PILL_PICTURE = "nessa://call-pill-picture"
  const PILL_PRESS = "nessa://call-pill-press"
  const pillWire = new BroadcastChannel("nessa-fake-host-call-pill")
  // On the desktop page: what its call looks like and whether the window
  // is in front, which together decide what the pill draws. On the pill
  // page: what it was last sent.
  let pillCall = null
  let pillChatShown = false
  let pillFront = true
  let pillPicture = null
  let pillOwner = false
  window.__fakeHostPill = { sets: 0 }
  const pillSettle = () => {
    pillPicture = pillFront && pillChatShown ? null : pillCall
    pillWire.postMessage({ kind: "picture", picture: pillPicture })
  }
  window.__fakeHostDesktopInFront = (inFront) => {
    pillFront = inFront
    if (pillOwner) pillSettle()
  }
  const pillArgs = (command, args, names) => {
    const given = Object.keys(args ?? {}).sort()
    if (JSON.stringify(given) !== JSON.stringify([...names].sort()))
      throw new Error(
        `${command} takes ${JSON.stringify(names)}, not ${JSON.stringify(given)}`,
      )
  }
  pillWire.addEventListener("message", ({ data }) => {
    if (data.kind === "picture") {
      pillPicture = data.picture
      window.__fakeHostEmit(PILL_PICTURE, data.picture)
    }
    if (data.kind === "press") window.__fakeHostEmit(PILL_PRESS, data.press)
    // A pill page that loaded after the picture was sent asks for it.
    if (data.kind === "read" && pillOwner)
      pillWire.postMessage({ kind: "picture", picture: pillPicture })
  })
  pillWire.postMessage({ kind: "read" })
  const appsChanged = () => window.__fakeHostEmit(APPS_CHANGED, null)
  const placeApp = (args) => {
    const manifest = JSON.parse(atob(args.package.manifest))
    if (manifest.appId !== args.appId) return false
    launchers.set(args.appId, args.digest)
    // Naming a server asks to run it here, as the host's manifest reads it.
    const asks = [...(manifest.desktop ?? []), ...(manifest.server ? ["localCode"] : [])]
    appAsks.set(args.appId, asks)
    const kept = appGrants.get(args.appId)
    if (approvedApps.get(args.appId) === args.digest) {
      approvedApps.delete(args.appId)
      appGrants.set(args.appId, { digest: args.digest, granted: [...asks] })
    } else if (kept?.digest !== args.digest)
      appGrants.set(args.appId, { digest: args.digest, granted: [] })
    window.__fakeHostAppPlaced.push({ appId: args.appId, digest: args.digest })
    return true
  }
  const grantsOf = (appId) => {
    if (!launchers.has(appId)) return { requested: [], granted: [] }
    const requested = appAsks.get(appId) ?? []
    const granted = appGrants.get(appId)?.granted ?? []
    const order = ["localCode", "notifications", "tray"]
    return {
      requested: order.filter((each) => requested.includes(each)),
      granted: order.filter((each) => requested.includes(each) && granted.includes(each)),
    }
  }
  window.__TAURI_INTERNALS__ = {
    transformCallback: (callback) => {
      const id = ++callbacks
      handlers.set(id, callback)
      return id
    },
    invoke(command, args) {
      if (command === "vault_command")
        return typeof window.__NESSA_VAULT_COMMAND === "function"
          ? window.__NESSA_VAULT_COMMAND(args.request)
          : new Promise(() => {})
      if (command === "vault_biometrics")
        return typeof window.__NESSA_VAULT_BIOMETRICS === "function"
          ? window
              .__NESSA_VAULT_BIOMETRICS(args.request)
              .then((answer) =>
                answer && typeof answer.refused === "string"
                  ? Promise.reject(answer.refused)
                  : answer,
              )
          : Promise.resolve({ available: false, saved: false })
      if (notices) {
        const answered = noticeHost(command, args)
        if (answered) return answered
      }
      if (command === "choose_channel_folder") {
        window.__fakeHostPicked.push("folder")
        return Promise.resolve(window.__fakeHostPicks.folders.shift() ?? null)
      }
      if (command === "choose_channel_resources") {
        window.__fakeHostPicked.push(args.folders ? "folders" : "files")
        return Promise.resolve(window.__fakeHostPicks.resources.shift() ?? [])
      }
      if (command === "home_folder") return Promise.resolve(window.__fakeHostHome)
      if (command.startsWith("ssh_")) {
        if (typeof window.__NESSA_SSH_HOST === "function")
          return window
            .__NESSA_SSH_HOST(command, args)
            .then((answer) =>
              answer && typeof answer.refused === "string"
                ? Promise.reject(answer.refused)
                : answer,
            )
        if (command === "ssh_forwards_hold") return Promise.resolve([])
        if (command === "ssh_host_run")
          return Promise.resolve({
            ok: true,
            operation: args.action,
            host: "",
            hosts: [],
          })
        if (command === "ssh_host_open")
          return Promise.reject("Opening an SSH host needs the Nessa app.")
        return Promise.resolve(null)
      }
      if (command === "preview_pane" && typeof window.__fakeBrowser === "function")
        return window.__fakeBrowser(args.key, args.action)
      if (
        command.startsWith("hosted_sign_in_") &&
        typeof window.__fakeHostedSignIn === "function"
      )
        return window.__fakeHostedSignIn(command, args ?? {})
      if (command === "call_pill_set") {
        pillArgs(command, args, ["call", "chatShown"])
        if (typeof args.chatShown !== "boolean")
          throw new Error("call_pill_set takes chatShown as a boolean")
        pillOwner = true
        pillCall = args.call
        pillChatShown = args.chatShown
        window.__fakeHostPill.sets++
        pillSettle()
        return Promise.resolve(null)
      }
      if (command === "call_pill_read") {
        pillArgs(command, args, [])
        return Promise.resolve(pillPicture)
      }
      if (command === "call_pill_press") {
        pillArgs(command, args, ["press"])
        pillWire.postMessage({ kind: "press", press: args.press })
        return Promise.resolve(null)
      }
      if (command === "call_pill_drag") {
        pillArgs(command, args, [])
        return Promise.resolve(null)
      }
      if (command === "desktop_zoom") {
        const zoom = args?.zoom
        if (
          Object.keys(args ?? {}).join() !== "zoom" ||
          typeof zoom !== "number" ||
          !Number.isFinite(zoom) ||
          zoom <= 0 ||
          (zoomSteps !== null && !zoomSteps.includes(zoom))
        )
          return Promise.reject(
            `${JSON.stringify(args)} is not one of the window's zoom steps`,
          )
        window.__fakeHostZooms.push(zoom)
        return Promise.resolve(null)
      }
      if (command === "replay_onboarding") {
        window.__fakeHostReplays++
        return Promise.resolve(null)
      }
      if (command === "installed_app_confirm") {
        window.__fakeHostAppConfirms.push(args)
        const yes = window.__fakeHostAppAnswers.shift() ?? false
        if (yes) approvedApps.set(args.appId, args.digest)
        return Promise.resolve(yes)
      }
      if (command === "installed_app_place")
        return placeApp(args)
          ? Promise.resolve(null)
          : Promise.reject("the package is not the one named")
      if (command === "installed_app_open") {
        if (!placeApp(args)) return Promise.reject("the package is not the one named")
        window.__fakeHostAppOpens.push({ appId: args.appId, digest: args.digest })
        runningApps.add(args.appId)
        appsChanged()
        return Promise.resolve(null)
      }
      if (command === "installed_app_stop") {
        if (runningApps.delete(args.appId)) appsChanged()
        return Promise.resolve(null)
      }
      if (command === "installed_app_remove") {
        if (runningApps.has(args.appId))
          return Promise.reject(`${args.appId} is still open`)
        launchers.delete(args.appId)
        appCredentials.delete(args.appId)
        appGrants.delete(args.appId)
        window.__fakeHostAppRemoved.push(args.appId)
        return Promise.resolve(null)
      }
      if (command === "installed_app_credential") {
        if (!launchers.has(args.appId))
          return Promise.reject(`${args.appId} has no launcher`)
        if (!grantsOf(args.appId).granted.includes("localCode"))
          return Promise.reject(
            `${args.appId} may not run its own program on this computer`,
          )
        appCredentials.set(args.appId, args.credential)
        window.__fakeHostAppCredentials.push({
          appId: args.appId,
          credential: args.credential,
          expiresAt: args.expiresAt,
        })
        return Promise.resolve(null)
      }
      if (command === "installed_app_has_credential")
        return Promise.resolve(appCredentials.has(args.appId))
      if (command === "installed_app_keep_only") {
        const removed = [...launchers.keys()]
          .filter((appId) => !args.appIds.includes(appId))
          .sort()
        for (const appId of removed) {
          runningApps.delete(appId)
          launchers.delete(appId)
          appCredentials.delete(appId)
          appGrants.delete(appId)
          window.__fakeHostAppRemoved.push(appId)
        }
        if (removed.length > 0) appsChanged()
        return Promise.resolve(removed)
      }
      if (command === "installed_app_grants") return Promise.resolve(grantsOf(args.appId))
      if (command === "installed_app_set_grant") {
        if (!launchers.has(args.appId))
          return Promise.reject(`${args.appId} has no launcher`)
        if (!(appAsks.get(args.appId) ?? []).includes(args.request))
          return Promise.reject(`${args.appId} does not ask for ${args.request}`)
        if (args.request === "localCode") {
          // Its own dialog first; the app is stopped either way, and its
          // credential goes when it may no longer run.
          if (args.on) {
            window.__fakeHostAppConfirms.push({ appId: args.appId, localCode: true })
            if (!(window.__fakeHostAppAnswers.shift() ?? false))
              return Promise.resolve(grantsOf(args.appId))
          }
          if (runningApps.delete(args.appId)) appsChanged()
          if (!args.on) appCredentials.delete(args.appId)
        }
        const granted = new Set(appGrants.get(args.appId)?.granted ?? [])
        if (args.on) granted.add(args.request)
        else granted.delete(args.request)
        appGrants.set(args.appId, {
          digest: launchers.get(args.appId),
          granted: [...granted],
        })
        window.__fakeHostAppGrantChanges.push({ ...args })
        return Promise.resolve(grantsOf(args.appId))
      }
      if (command === "installed_app_running")
        return Promise.resolve([...runningApps].sort())
      if (started && command === "host_startup")
        return Promise.resolve({ state: "ready" })
      // The gateway it manages is up: the stack's gateway is already running,
      // and nothing about it changes, so its listener is never told. Other
      // events reach a page only when a step plays the host (`__fakeHostEmit`).
      if (started && command === "gateway_startup")
        return Promise.resolve({ revision: 1, state: "ready" })
      // Every window listens for files dragged onto it, which a step sends
      // as the host does (`__fakeHostEmit`).
      const dragged =
        DRAGGED_EVENTS.has(args?.event) ||
        args?.event === PILL_PICTURE ||
        args?.event === PILL_PRESS ||
        args?.event === "ssh-forward-changed"
      if ((started || dragged) && command === "plugin:event|listen") {
        window.__TAURI_EVENT_PLUGIN_INTERNALS__ ??= { unregisterListener() {} }
        listening.push({ event: args.event, id: args.handler })
        return Promise.resolve(args.handler)
      }
      if ((started || dragged) && command === "plugin:event|unlisten") {
        const at = listening.findIndex((each) => each.id === args.eventId)
        if (at >= 0) listening.splice(at, 1)
        return Promise.resolve(null)
      }
      if (panel && command === "panel_size")
        return Promise.resolve({ width: innerWidth, height: innerHeight })
      // No agent chosen in setup: a new chat starts on the gateway's default.
      if (panel && command === "chosen_agent") return Promise.resolve(null)
      if (setup && command === "reveal_setup_window") return Promise.resolve(null)
      if (setup && command === "linger_status")
        return Promise.resolve({ shown: "not-applicable" })
      if (setup && command === "setup_tray_point") {
        window.__fakeHostTrayAsks++
        return Promise.resolve({ x: innerWidth - 80, y: 12 })
      }
      if (setup && command === "finish_setup") {
        // With what was on screen as it came: a handoff waits for the window
        // to land, so the window is gone by then.
        window.__fakeHostSetupFinishes.push({
          ...args,
          windowShown: document.querySelector(".nessa-setup-window") !== null,
        })
        return Promise.resolve({ setupClosed: true, closeError: null, recordError: null })
      }
      if (command === "load_gateway_endpoint") {
        asked[command]++
        window.__fakeHostAskTimes.push(performance.now())
        if (endpoint === null) return Promise.reject(notReady)
        if (!starting) return Promise.resolve(endpoint)
        return startedBy(performance.now() + holdMs()).then(() => endpoint)
      }
      if (command === "load_surface_credential") {
        asked[command]++
        return credential === null
          ? Promise.reject(notProvisioned)
          : Promise.resolve(credential)
      }
      return new Promise(() => {})
    },
  }
  // This launch's hold: the key's value when it is a number, else the host's.
  function holdMs() {
    try {
      const held = Number(sessionStorage.getItem(starting.key))
      return Number.isFinite(held) && held > 1 ? held : starting.waitMs
    } catch {
      return starting.waitMs
    }
  }

  function stillStarting() {
    try {
      return sessionStorage.getItem(starting.key) !== null
    } catch {
      return false
    }
  }

  // Answers once startup is over, or refuses as still starting at `deadline`.
  function startedBy(deadline) {
    return new Promise((resolve, reject) => {
      const check = () => {
        if (!stillStarting()) resolve()
        else if (performance.now() >= deadline) {
          window.__fakeHostStillStarting++
          reject(stillStartingRefusal)
        } else setTimeout(check, 50)
      }
      check()
    })
  }

  // Up from the start, so a window that never sends a set is seen to.
  if (notices) noticeHost(null, null)

  function noticeHost(command, args) {
    const OPENED = "nessa://review-notice-opened"
    const KEPT = "nessa-fake-host-notices"
    if (!window.__fakeHostNotices) {
      let up
      try {
        up = JSON.parse(sessionStorage.getItem(KEPT) ?? "[]")
      } catch {
        up = []
      }
      window.__fakeHostNotices = { up, posted: [], withdrawn: [], syncs: 0, opened: [] }
      window.__fakeHostOpenNotice = (conversationId) => {
        const listening = window.__fakeHostNotices.opened
        for (const id of listening)
          handlers.get(id)?.({ event: OPENED, id, payload: conversationId })
        return listening.length
      }
      window.__TAURI_EVENT_PLUGIN_INTERNALS__ ??= { unregisterListener() {} }
    }
    const state = window.__fakeHostNotices
    if (command === "review_notice_access" || command === "review_notice_ask")
      return Promise.resolve("allowed")
    if (command === "review_notice_sync") {
      const key = (each) =>
        `${each.conversationId}\u0000${each.executionId}\u0000${each.permissionId}`
      const next = args.reviews
      const staying = new Set(next.map(key))
      const shown = new Set(state.up.map(key))
      const arrived = next.filter((each) => !shown.has(key(each)))
      state.withdrawn.push(...state.up.filter((each) => !staying.has(key(each))))
      state.posted.push(...arrived)
      // A notice already up keeps the words it was posted with, as the
      // system's does: the host never posts it again.
      state.up = [
        ...state.up.filter((each) => staying.has(key(each))),
        ...arrived.map((each) => ({ ...each })),
      ]
      state.syncs++
      try {
        sessionStorage.setItem(KEPT, JSON.stringify(state.up))
      } catch {
        // Kept for this page only.
      }
      return Promise.resolve(null)
    }
    if (command === "plugin:event|listen" && args?.event === OPENED) {
      state.opened.push(args.handler)
      return Promise.resolve(args.handler)
    }
    if (command === "plugin:event|unlisten" && args?.event === OPENED) {
      state.opened = state.opened.filter((each) => each !== args.eventId)
      return Promise.resolve(null)
    }
    return null
  }
}
