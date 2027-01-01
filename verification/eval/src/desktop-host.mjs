import timing from "../../../src/host/startup-timing.json" with { type: "json" }

export const STARTING = {
  key: "nessa-fake-host-starting",
  waitMs: timing.desktopStartupWaitMs,
}

export function gatewayHost({
  endpoint,
  credential,
  notices = false,
  starting = null,
  setup = false,
  panel = false,
  access = {},
  zoomSteps = null,
  startup = { revision: 1, state: "ready" },
}) {
  const started = setup || panel
  const APPS_CHANGED = "nessa://installed-apps-changed"
  const launchers = new Map()
  const runningApps = new Set()
  const appCredentials = new Map()
  const appAsks = new Map()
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
  const notReady = { reason: "not-ready" }
  const stillStartingRefusal = { reason: "still-starting" }
  const unansweredRefusal = { reason: "not-listening" }
  const notProvisioned = { reason: "not-provisioned" }
  let callbacks = 0
  const handlers = new Map()
  const asked = { load_gateway_endpoint: 0, load_surface_credential: 0 }
  window.__fakeHostAsked = asked
  window.__fakeHostAskTimes = []
  window.__fakeHostStillStarting = 0
  window.__fakeHostUnanswered = false
  window.__fakeHostReplays = 0
  window.__fakeHostNessaOpens = 0
  window.__fakeHostZooms = []
  window.__fakeHostWindowActs = []
  window.__fakeHostSetupFinishes = []
  window.__fakeHostTrayAsks = 0
  window.__fakeHostPicks = {
    resources: [],
    programs: [],
    appFolders: [],
  }
  window.__fakeHostPicked = []
  window.__fakeHostHome = "/home/person"
  const listening = []
  const listeners = (event) =>
    listening.filter((each) => each.event === event && handlers.has(each.id))
  window.__fakeHostListening = (event) => listeners(event).length
  window.__fakeHostEmit = (event, payload) => {
    const reached = listeners(event)
    for (const { id } of reached) handlers.get(id)({ event, id, payload })
    return reached.length
  }
  const PILL_PICTURE = "nessa://call-pill-picture"
  const PILL_PRESS = "nessa://call-pill-press"
  const pillWire = new BroadcastChannel("nessa-fake-host-call-pill")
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
    if (data.kind === "read" && pillOwner)
      pillWire.postMessage({ kind: "picture", picture: pillPicture })
  })
  pillWire.postMessage({ kind: "read" })
  const ACCESS_KEPT = "nessa-fake-host-access"
  const accessNow = () => ({
    ...access,
    ...JSON.parse(sessionStorage.getItem(ACCESS_KEPT) ?? "{}"),
  })
  let guideRevision = 0
  let guideShown = null
  window.__fakeHostAccess = { asked: [], restarts: 0, reveals: 0 }
  window.__fakeHostAccessIs = (permission, status) =>
    sessionStorage.setItem(
      ACCESS_KEPT,
      JSON.stringify({ ...accessNow(), [permission]: status }),
    )
  window.__fakeHostGuide = (permission, stage) => {
    if (stage === "dropped" && permission === "screen-recording")
      window.__fakeHostAccessIs(permission, "after-reopening")
    guideShown = permission && {
      attempt: window.__fakeHostAccess.asked.length,
      permission,
      stage,
      target: "hidden",
      card: null,
      targetArea: null,
    }
    window.__fakeHostEmit("nessa://permission-grant-view", {
      revision: ++guideRevision,
      view: guideShown,
    })
  }
  const accessCommand = (command, args) => {
    switch (command) {
      case "permission_grant_status":
        return accessNow()[args.permission] ?? "not-applicable"
      case "permission_grant_open":
        window.__fakeHostAccess.asked.push(args.permission)
        window.__fakeHostGuide(args.permission, "waiting")
        return {
          status: accessNow()[args.permission] ?? "not-applicable",
          attempt: guideShown.attempt,
        }
      case "permission_guide_view":
        return { revision: guideRevision, view: guideShown }
      case "restart_nessa":
        window.__fakeHostAccess.restarts++
        return null
      case "reveal_panel":
        window.__fakeHostAccess.reveals++
        return null
      default:
        return undefined
    }
  }
  const ASK_HOLD = "nessa://ask-hold"
  const ASKED = "nessa://asked"
  const askWire = new BroadcastChannel("nessa-fake-host-ask")
  const isMainPage = !/(ask|card)\.html$/.test(location.pathname)
  const asksWaiting = []
  let screenField = null
  const screenAsks = new Map()
  const screenTurns = new Map()
  window.__fakeHostScreen = (next) => {
    screenField = next && { app: "Mail", text: "", keysHeld: false, ...next }
  }
  window.__fakeHostScreenNow = () => ({
    text: screenField?.text ?? null,
    turns: screenTurns.size,
  })
  let thing = null
  let clickWaits = null
  let clicked = 0
  window.__fakeHostThing = (next) => void (thing = next)
  window.__fakeHostClicked = () => clicked
  window.__fakeHostClickEnds = (by) => {
    const { ends } = clickWaits
    clickWaits = null
    if (by === "nobody") return ends({ outcome: "refused", code: "stopped" })
    clicked++
    return ends({ outcome: "clicked", by })
  }
  const KINDS = ["asked", "unsure", "changes"]
  const screenClick = (turn, { name, kind }) => {
    if (!thing) return { outcome: "refused", code: "nothing_there", found: null }
    const means = KINDS[Math.max(KINDS.indexOf(kind), KINDS.indexOf(thing.kind))]
    const found = { name: thing.name, kind: means }
    if (thing.name !== name) return { outcome: "refused", code: "other_name", found }
    if (turn.hasClicked) return { outcome: "refused", code: "no_more_clicks", found }
    turn.hasClicked = true
    if (means !== "asked") {
      const ended = new Promise((ends) => (clickWaits = { ends }))
      clickWaits.ended = ended
      return { outcome: "waits", click: 1, found }
    }
    clicked++
    return { outcome: "clicked", by: "nessa", found }
  }
  let askHeld = 0
  let askOpen = null
  let askKeys = "control-option"
  window.__fakeHostPanelPages = []
  window.__fakeHostAsk = { barDone: 0, notSent: 0, keys: askKeys }
  window.__fakeHostHold = (phase, seen = true) => {
    if (phase === "held") askOpen = { id: ++askHeld, seen }
    if (phase === "cancelled") askOpen = null
    return window.__fakeHostEmit(ASK_HOLD, {
      phase,
      id: askHeld,
      ...(phase === "held" ? { seen } : {}),
    })
  }
  askWire.addEventListener("message", ({ data }) => {
    if (!panel || !isMainPage) return
    screenAsks.set(data.id, screenField)
    asksWaiting.push({
      ...data,
      near: { x: 200, y: 100 },
      screen: screenField && { app: screenField.app },
    })
    window.__fakeHostEmit(ASKED, null)
  })
  const screenPicture = async () => {
    const canvas = new OffscreenCanvas(64, 40)
    canvas.getContext("2d").fillRect(0, 0, 32, 40)
    const picture = await canvas.convertToBlob({ type: "image/jpeg" })
    return picture.arrayBuffer()
  }
  const screenRead = (turn, outcome) => {
    turn.given = { number: turn.given.number + 1, text: turn.field.text }
    return {
      outcome,
      field: {
        app: turn.field.app,
        reading: turn.given.number,
        before: turn.field.text,
        selected: "",
        after: "",
        isCut: false,
        lines: "several",
      },
    }
  }
  const screenTyped = (turn, { text, reading, replace }) => {
    const { field, given } = turn
    if (field.keysHeld) return "keys_held"
    if (reading !== given.number) return "read_first"
    if (field.text !== given.text) return "changed"
    if (replace !== undefined && !field.text.includes(replace)) return "not_found"
    field.text =
      replace === undefined ? field.text + text : field.text.replace(replace, () => text)
    return null
  }
  const screen = (command, args) => {
    const turn = screenTurns.get(args.turn ?? args.from)
    if (command === "screen_begin") {
      const field = screenAsks.get(args.ask)
      screenAsks.delete(args.ask)
      if (field) screenTurns.set(args.turn, { field, given: { number: 0, text: null } })
      return null
    }
    if (command === "screen_carry") {
      if (screenTurns.delete(args.from) && turn) screenTurns.set(args.to, turn)
      return null
    }
    if (command === "screen_over") {
      screenTurns.delete(args.turn)
      return null
    }
    if (command === "screen_open") {
      if (!screenField) return null
      screenTurns.set(args.turn, { field: null })
      return { app: screenField.app, near: { x: 200, y: 100 } }
    }
    if (command === "screen_look") return turn ? screenPicture() : Promise.reject("over")
    if (command === "screen_is_one") return args.one.x < 1440 === args.other.x < 1440
    if (command === "screen_safe")
      return { from: { x: 0, y: 40 }, to: { x: 700, y: 930 } }
    const refused = (code) => ({ outcome: "refused", code })
    if (command === "screen_click_ended") return clickWaits.ended
    if (!turn) return refused("over")
    if (command === "screen_click") return screenClick(turn, args.ask)
    if (turn.field !== screenField) return refused("other_field")
    if (command === "screen_read") return screenRead(turn, "read")
    const cannot = screenTyped(turn, args)
    return cannot ? refused(cannot) : screenRead(turn, "typed")
  }
  const ask = (command, args) => {
    const waiting = asksWaiting.find((each) => each.id === args?.id)
    switch (command) {
      case "ask_keys":
        return Promise.resolve(askKeys)
      case "set_ask_keys":
        askKeys = args.keys
        window.__fakeHostAsk.keys = askKeys
        return Promise.resolve(null)
      case "ask_said":
        if (askOpen?.id !== args.id) return Promise.resolve(false)
        if (args.words.trim() !== "")
          askWire.postMessage({
            ...askOpen,
            words: args.words.trim(),
          })
        askOpen = null
        return Promise.resolve(true)
      case "ask_bar_done":
        window.__fakeHostAsk.barDone++
        return Promise.resolve(null)
      case "ask_next":
        return Promise.resolve(asksWaiting[0] ?? null)
      case "ask_picture": {
        if (!waiting?.seen) return Promise.reject("failed")
        return screenPicture()
      }
      case "ask_taken":
        screenAsks.delete(args.id)
        if (waiting) asksWaiting.splice(asksWaiting.indexOf(waiting), 1)
        return Promise.resolve(null)
      case "ask_panel_open":
        return Promise.resolve(false)
      case "ask_not_sent":
        window.__fakeHostAsk.notSent++
        return Promise.resolve(null)
      default:
        return Promise.reject(new Error(`the fake host does not know ${command}`))
    }
  }
  const cardWire = new BroadcastChannel("nessa-fake-host-card")
  let cardNow = null
  let isOverCard = false
  window.__fakeHostCard = { copied: null, drawn: [], hasKeys: false }
  const cardDrawn = (card) => {
    if (card?.number !== cardNow?.number) {
      isOverCard = false
      staysAt = null
    }
    if (card?.face.reply?.phase !== "open") window.__fakeHostCard.hasKeys = false
    cardNow = card
    window.__fakeHostCard.drawn.push(card)
    window.__fakeHostEmit("nessa://card", card)
  }
  window.__fakeHostShowCard = (face, at, marks = []) =>
    cardDrawn(
      face && {
        number: (cardNow?.number ?? 0) + 1,
        textSize: textSize(),
        face: {
          copy: null,
          choices: [],
          drawing: null,
          trips: null,
          step: 0,
          guess: null,
          reply: null,
          ...face,
        },
        at,
        marks,
      },
    )
  window.__fakeHostRedrawCard = (face) =>
    cardDrawn({ ...cardNow, face: { ...cardNow.face, ...face } })
  window.__fakeHostOtherApp = () => {
    const { number } = cardNow
    cardWire.postMessage({ told: { kind: "movedOn", number } })
  }
  const mouse = { x: 40, y: 40 }
  const placedMarks = ({ at, marks }, { labels }) => {
    const spot = ({ x, y }) => ({
      x: (x * innerWidth) / 1000,
      y: (y * innerHeight) / 1000,
    })
    const tip = at && spot(at)
    const put = marks.map((mark, index) => {
      const [from, to] = [spot(mark.from), spot(mark.to)]
      const label = labels[index]
      const isUnder = mark.kind === "underline"
      return {
        from,
        to,
        label: label && {
          x: isUnder ? Math.min(from.x, to.x) : Math.max(from.x, to.x) + 10,
          y: isUnder ? to.y + 6 : (from.y + to.y - label.height) / 2,
        },
        isLabelTurned: false,
      }
    })
    const corner = tip ? { x: tip.x + 20, y: tip.y + 20 } : { x: 44, y: 44 }
    const turns = { isTipLeft: false, isTipAbove: false, mouse }
    return { corner, tip, marks: put, isLeft: false, isAbove: false, ...turns }
  }
  let staysAt = null
  let mouseAt = null
  const TEXT_SIZE = "nessa-fake-host-card-text-size"
  const textSize = () => Number(localStorage.getItem(TEXT_SIZE) ?? 14)
  const resizeText = (size) => {
    if (!isMainPage || !cardNow) return
    cardNow = { ...cardNow, textSize: size }
    cardWire.postMessage({ card: cardNow })
  }
  const cardText = (command, { size } = {}) => {
    if (command === "card_text_size") return Promise.resolve(textSize())
    localStorage.setItem(TEXT_SIZE, `${size}`)
    resizeText(size)
    staysAt = isOverCard ? mouseAt : null
    cardWire.postMessage({ textSize: size })
    return Promise.resolve(null)
  }
  cardWire.addEventListener("message", ({ data }) => {
    if (data.textSize) resizeText(data.textSize)
    if (data.told && isMainPage) window.__fakeHostEmit("nessa://card-told", data.told)
    if (data.clickEnds && isMainPage) window.__fakeHostClickEnds(data.clickEnds)
    if (data.read && isMainPage) cardWire.postMessage({ card: cardNow })
    if ("card" in data && !isMainPage) cardDrawn(data.card)
  })
  if (location.pathname.endsWith("card.html")) {
    cardWire.postMessage({ read: true })
    window.addEventListener("pointermove", ({ clientX: x, clientY: y, buttons }) => {
      const box = document.querySelector(".screen-card")?.getBoundingClientRect()
      const isInside =
        cardNow !== null &&
        box !== undefined &&
        x > box.left - 10 &&
        x < box.right + 10 &&
        y > box.top - 10 &&
        y < box.bottom + 10
      mouseAt = { x, y }
      if (staysAt && Math.hypot(x - staysAt.x, y - staysAt.y) > 16) staysAt = null
      const isOver = isInside || staysAt !== null || (isOverCard && buttons === 1)
      if (isOver || isOverCard)
        window.__fakeHostEmit("nessa://card-mouse", isOver ? { x, y } : null)
      if (isOver === isOverCard) return
      isOverCard = isOver
      cardWire.postMessage({
        told: { kind: "attended", number: cardNow?.number ?? 0, isAttended: isOver },
      })
    })
  }
  const card = (command, args) => {
    switch (command) {
      case "card_draw": {
        cardNow = args.card && {
          ...args.card,
          textSize: args.card.number === cardNow?.number ? cardNow.textSize : textSize(),
        }
        const isPointing = cardNow && (cardNow.marks.length > 0 || cardNow.at)
        const hidden = isPointing ? window.__fakeHostHidesMarks : undefined
        if (hidden) cardNow = { ...cardNow, marks: [], at: null }
        if (cardNow?.face.kind === "click") {
          const { face, number } = cardNow
          const seconds = face.counts ? 6 : null
          const counted = (keys) => ({ ...face, count: { seconds, keys } })
          cardNow = { ...cardNow, face: counted("soon") }
          setTimeout(() => {
            if (cardNow?.number !== number) return
            cardNow = { ...cardNow, face: counted("taken") }
            cardWire.postMessage({ card: cardNow })
          }, 600)
        }
        cardWire.postMessage({ card: cardNow })
        return Promise.resolve(hidden ?? "shown")
      }
      case "card_takes_clicks":
        return Promise.resolve(true)
      case "card_now":
        return Promise.resolve(cardNow)
      case "card_sized": {
        if (args.number !== cardNow?.number) return Promise.resolve(null)
        const { at, marks } = cardNow
        const { card } = args.sizes
        if (marks.length > 0) return Promise.resolve(placedMarks(cardNow, args.sizes))
        if (at && innerWidth >= 900) {
          const tip = { x: (at.x * innerWidth) / 1000, y: (at.y * innerHeight) / 1000 }
          const isLeft = tip.x + 20 + card.width > innerWidth - 8
          const corner = {
            x: isLeft ? tip.x - 20 - card.width : tip.x + 20,
            y: Math.max(8, Math.min(tip.y + 20, innerHeight - 8 - card.height)),
          }
          const turns = { isTipLeft: isLeft, isTipAbove: false, mouse }
          return Promise.resolve({
            corner,
            tip,
            marks: [],
            isLeft,
            isAbove: false,
            ...turns,
          })
        }
        const isLeft = at !== null && at.x > 700
        const isAbove = at !== null && at.y > 700
        const side = (isFar, length) => (isFar ? length + 64 : 44)
        const tip = at && {
          x: side(isLeft, card.width),
          y: side(isAbove, card.height),
        }
        const corner = {
          x: at === null || isLeft ? 44 : 64,
          y: at === null || isAbove ? 44 : 64,
        }
        const turns = { isTipLeft: isLeft, isTipAbove: isAbove, mouse }
        return Promise.resolve({ corner, tip, marks: [], isLeft, isAbove, ...turns })
      }
      case "card_close":
        cardWire.postMessage({ told: { kind: "closed", number: args.number } })
        return Promise.resolve(null)
      case "card_pick":
        cardWire.postMessage({
          told: { kind: "picked", number: args.number, label: args.label },
        })
        return Promise.resolve(null)
      case "card_click":
        cardWire.postMessage({ clickEnds: args.isYes ? "person" : "nobody" })
        return Promise.resolve(null)
      case "card_keys": {
        const { number, face } = cardNow ?? {}
        const isOpen = args.number === number && face?.reply?.phase === "open"
        if (isOpen) window.__fakeHostCard.hasKeys = true
        return Promise.resolve(isOpen)
      }
      case "card_reply":
        cardWire.postMessage({
          told: { kind: "replied", number: args.number, text: args.text },
        })
        return Promise.resolve(null)
      case "card_guess":
        cardWire.postMessage({
          told: { kind: "guessed", number: args.number, at: args.at },
        })
        return Promise.resolve(null)
      case "card_step":
        cardWire.postMessage({
          told: { kind: "stepped", number: args.number, to: args.to },
        })
        return Promise.resolve(null)
      case "card_copy":
        window.__fakeHostCard.copied = cardNow?.face.copy ?? null
        return Promise.resolve(null)
      default:
        return Promise.reject(new Error(`the fake host does not know ${command}`))
    }
  }
  const SPEECH_MODEL = "nessa://speech-model"
  const noWords = { settled: "", open: "" }
  let speechModel = { order: 0, kind: "ready" }
  let speechToken = null
  window.__fakeHostSpeech = {
    words: noWords,
    heard: 0,
    opened: 0,
    refuse: false,
    model: "ready",
  }
  window.__fakeHostSpeechModel = (next) => {
    speechModel = { ...next, order: speechModel.order + 1 }
    window.__fakeHostSpeech.model = next.kind
    return window.__fakeHostEmit(SPEECH_MODEL, speechModel)
  }
  const speech = (command, args, options) => {
    const fake = window.__fakeHostSpeech
    if (command === "speech_model_read") return Promise.resolve(speechModel)
    if (command === "speech_model_get") {
      if (speechModel.kind === "missing")
        window.__fakeHostSpeechModel({ kind: "getting", received: 0, total: 100 })
      return Promise.resolve(speechModel)
    }
    if (command === "speech_model_cancel") {
      if (speechModel.kind === "getting")
        window.__fakeHostSpeechModel({ kind: "missing", problem: null })
      return Promise.resolve(null)
    }
    if (command === "speech_open") {
      if (speechModel.kind !== "ready") return Promise.reject("no-model")
      speechToken = args.token
      fake.opened++
      return Promise.resolve(null)
    }
    if (command === "speech_stop") {
      if (speechToken === args.token) {
        speechToken = null
        fake.words = noWords
      }
      return Promise.resolve(null)
    }
    if (!(args instanceof Uint8Array) || args.length % 2 !== 0)
      return Promise.reject("malformed")
    if (options?.headers?.["x-nessa-speech-token"] !== speechToken)
      return Promise.reject("not-open")
    if (fake.refuse) {
      fake.refuse = false
      return Promise.reject("failed")
    }
    fake.heard += args.length / 2
    if (command === "speech_hear") return Promise.resolve(fake.words)
    speechToken = null
    const settled = [fake.words.settled, fake.words.open].filter(Boolean).join(" ")
    fake.words = noWords
    return Promise.resolve({ settled, open: "" })
  }
  let gatewayStartup = startup
  window.__fakeHostStartupRetries = 0
  window.__fakeHostStartup = (next) => {
    gatewayStartup = next
    return window.__fakeHostEmit("nessa://gateway-startup", next)
  }
  const appsChanged = () => window.__fakeHostEmit(APPS_CHANGED, null)
  const placeApp = (args) => {
    const manifest = JSON.parse(atob(args.package.manifest))
    if (manifest.appId !== args.appId) return false
    launchers.set(args.appId, args.digest)
    const asks = [...(manifest.desktop ?? []), ...(manifest.server ? ["localCode"] : [])]
    appAsks.set(args.appId, asks)
    const kept = appGrants.get(args.appId)
    if (kept?.digest !== args.digest)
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
    invoke(command, args, options) {
      if (command.startsWith("ask_") || command === "set_ask_keys")
        return ask(command, args)
      if (command.endsWith("card_text_size")) return cardText(command, args)
      if (command.startsWith("card_")) return card(command, args)
      if (command.startsWith("screen_")) return Promise.resolve(screen(command, args))
      if (command.startsWith("speech_")) return speech(command, args, options)
      if (command === "vault_command")
        return typeof window.__NESSA_VAULT_COMMAND === "function"
          ? window.__NESSA_VAULT_COMMAND(args.request)
          : Promise.resolve({
              ok: true,
              status: { state: "unlocked", shortPassword: false, retryAfterSeconds: 0 },
            })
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
      if (command === "person_key")
        return typeof window.__NESSA_PERSON_KEY === "function"
          ? window.__NESSA_PERSON_KEY(args.request)
          : Promise.resolve(args.request.operation === "keep" ? false : null)
      if (notices) {
        const answered = noticeHost(command, args)
        if (answered) return answered
      }
      if (command === "installed_app_from_folder") {
        window.__fakeHostPicked.push("appFolder")
        const pick = window.__fakeHostPicks.appFolders.shift() ?? null
        return typeof pick === "string" ? Promise.reject(pick) : Promise.resolve(pick)
      }
      if (command === "choose_agent_program") {
        window.__fakeHostPicked.push("program")
        return Promise.resolve(window.__fakeHostPicks.programs.shift() ?? null)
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
        command === "browser_everyday" &&
        typeof window.__fakeBrowserEveryday === "function"
      )
        return window.__fakeBrowserEveryday(args.query)
      if (
        command === "browser_profile" &&
        typeof window.__fakeBrowserProfile === "function"
      )
        return window.__fakeBrowserProfile(args.query)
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
      if (command === "plugin:window|start_dragging") {
        window.__fakeHostWindowActs.push("move")
        return Promise.resolve(null)
      }
      if (command === "plugin:window|internal_toggle_maximize") {
        window.__fakeHostWindowActs.push("zoom")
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
      if (command === "open_nessa_app") {
        window.__fakeHostNessaOpens++
        return Promise.resolve(null)
      }
      if (command === "replay_onboarding") {
        window.__fakeHostReplays++
        return Promise.resolve(null)
      }
      if (command === "installed_app_accept") {
        const manifest = JSON.parse(atob(args.package.manifest))
        if (manifest.appId !== args.appId)
          return Promise.reject("the package is not the one named")
        const asks = [
          ...(manifest.desktop ?? []),
          ...(manifest.server ? ["localCode"] : []),
        ]
        if (!args.accepted.every((each) => asks.includes(each)))
          return Promise.reject(`${args.appId} does not ask for that`)
        window.__fakeHostAppConfirms.push({
          appId: args.appId,
          digest: args.digest,
          accepted: [...args.accepted],
        })
        runningApps.delete(args.appId)
        placeApp(args)
        appGrants.set(args.appId, { digest: args.digest, granted: [...args.accepted] })
        appsChanged()
        return Promise.resolve(null)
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
      if (started && command === "gateway_startup") return Promise.resolve(gatewayStartup)
      if (started && command === "retry_gateway_startup") {
        window.__fakeHostStartupRetries += 1
        return Promise.resolve(null)
      }
      const dragged =
        DRAGGED_EVENTS.has(args?.event) ||
        args?.event === PILL_PICTURE ||
        args?.event === PILL_PRESS ||
        args?.event === SPEECH_MODEL ||
        args?.event === "ssh-forward-changed" ||
        args?.event === "nessa://browser-history" ||
        args?.event === "nessa://browser-open-tab" ||
        args?.event === "nessa://browser-input" ||
        args?.event === "nessa://browser-popup" ||
        args?.event === "nessa://browser-repainted" ||
        args?.event === "nessa://browser-swipe" ||
        args?.event === "nessa://menu-shortcut" ||
        args?.event === "nessa://panel-ask"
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
      const accessed = panel ? accessCommand(command, args) : undefined
      if (accessed !== undefined) return Promise.resolve(accessed)
      if (panel && command === "panel_size")
        return Promise.resolve({ width: innerWidth, height: innerHeight })
      if (panel && command === "chosen_agent") return Promise.resolve(null)
      if (panel && command === "panel_watch_begin")
        return Promise.resolve({ window: 1, copy: null, stopped: [] })
      if (panel && /^panel_page_(draw|gone|keep|answer|try)$/.test(command)) {
        window.__fakeHostPanelPages.push({ command, ...args })
        return Promise.resolve(null)
      }
      if (setup && command === "reveal_setup_window") return Promise.resolve(null)
      if (setup && command === "linger_status")
        return Promise.resolve({ shown: "not-applicable" })
      if (setup && command === "setup_tray_point") {
        window.__fakeHostTrayAsks++
        return Promise.resolve({ x: innerWidth - 80, y: 12 })
      }
      if (setup && command === "finish_setup") {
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
        if (window.__fakeHostUnanswered) return Promise.reject(unansweredRefusal)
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
      state.up = [
        ...state.up.filter((each) => staying.has(key(each))),
        ...arrived.map((each) => ({ ...each })),
      ]
      state.syncs++
      try {
        sessionStorage.setItem(KEPT, JSON.stringify(state.up))
        return Promise.resolve(null)
      } catch {
        return Promise.resolve(null)
      }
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
