import { mkdirSync, readFileSync } from "node:fs"
import { INSTALLED, KEYCHAIN_PASSWORD, openMac, sleep, until } from "./mac.mjs"
import { judge } from "./judge.mjs"
import { makeNextBuild } from "./next-build.mjs"
import { whatIsWrong } from "./reading.mjs"
import {
  firstShown,
  following,
  lastPlace,
  prompts,
  readTimeline,
  startMarks,
  touches,
} from "./timeline.mjs"

const PASSWORD = "739164"
const [hands, directory, app] = process.argv.slice(2)
mkdirSync(directory, { recursive: true })
const mac = openMac(hands, directory)
const facts = {}
const note = (...said) =>
  console.log(
    ...said.map((part) => (typeof part === "string" ? part : JSON.stringify(part))),
  )
const show = (name) => {
  const at = mac.picture(name)
  if (at) console.log(`IMAGE ${name} ${readFileSync(at).toString("base64")}`)
}
const events = () => readTimeline(mac.timeline())
const named = (words, name) =>
  words.find(({ role, text }) => role === "AXButton" && text.startsWith(name))
const page = (pid, ms = 20_000) =>
  until(() => {
    const words = mac.words(pid)
    return words.some(({ role }) => role === "AXWebArea") ? words : undefined
  }, ms)
const dump = (name, words) => {
  for (const { depth, role, text } of (words ?? []).slice(0, 120))
    if (!/^AXMenu/.test(role)) note(name, `${" ".repeat(depth)}${role} ${text}`)
}
async function step(name, act) {
  try {
    await act()
  } catch (error) {
    note("could not finish", name, String(error?.stack ?? error))
    show(`unfinished-${name}`)
  }
}

async function typeIn(pid, field, text) {
  const spot = mac
    .words(pid)
    .find((one) => one.role === "AXTextField" && one.text === field)
  if (!spot) throw new Error(`there is no field ${field}`)
  mac.click(spot)
  await sleep(600)
  mac.click(spot)
  await sleep(200)
  mac.keys(`keystroke "${text}"`)
}

async function start() {
  if (mac.nessa().length > 0) {
    mac.quit()
    if (!(await until(() => mac.nessa().length === 0, 15_000)))
      throw new Error("the Nessa before this one still runs")
    await sleep(2000)
  }
  const before = startMarks(mac.log()).length
  const at = mac.open()
  const marks = () => startMarks(mac.log()).slice(before)
  await until(() => marks().some(({ mark }) => mark === "gateway_ready"), 60_000)
  const window = await until(
    () => firstShown(events(), { owner: "Nessa", from: at, large: 300 }),
    30_000,
  )
  const ready = marks().find(({ mark }) => mark === "gateway_ready")
  await sleep(2000)
  const front = mac.front()
  note("in front", front, "Nessa Panel", mac.panels())
  return {
    at,
    windowMs: window && window.at - at,
    readyMs: ready?.ms,
    panelInFront: front && mac.panels().some(({ pid }) => pid === front),
  }
}

const linesAbout = (log) =>
  log.split("\n").filter((line) => /Nessa Panel (crashed|ended|is back)/.test(line))

const running = () => ({
  windows: mac.nessa().length,
  panels: mac.panels().length,
  gateways: mac.gateways().length,
})

function counted(start, many, limit) {
  const seen = start.windowMs !== undefined && start.readyMs !== undefined
  return seen || many > limit ? many : undefined
}

async function quit() {
  if (mac.nessa().length === 0) throw new Error("Nessa was gone before it was quit")
  const from = Date.now()
  mac.quit()
  const gone = await until(() => mac.nessa().length === 0, 15_000)
  const ms = gone ? Date.now() - from : undefined
  await sleep(2000)
  const { windows, panels, gateways } = running()
  const stuckBefore = facts.quit !== undefined && facts.quit.ms === undefined
  facts.quit = {
    ms: stuckBefore ? undefined : ms,
    left: [
      [windows, "app"],
      [panels, "panel"],
      [gateways, "server"],
    ]
      .filter(([many]) => many > 0)
      .map(([many, what]) => `${many} ${what}`),
  }
  if (!gone) throw new Error("Nessa did not quit")
}

await step("first-start", async () => {
  mac.clear()
  mac.freshKeychain()
  mac.install(app)
  facts.first = await start()
  await sleep(5000)
  facts.first.prompts = counted(facts.first, prompts(events(), facts.first.at).length, 0)
  note(
    "first windows",
    events().filter(({ event }) => event === "shown"),
  )
  show("first-start")
  await quit()
  mac.skipSetup()
})

await step("vault", async () => {
  facts.second = await start()
  const { at } = facts.second
  const [{ pid }] = mac.nessa()
  if (!named(await page(pid), "Create vault")) await sleep(3000)
  await typeIn(pid, "Password", PASSWORD)
  await typeIn(pid, "Password again", PASSWORD)
  await sleep(500)
  mac.keys("key code 36")
  const code = await until(
    () =>
      mac.words(pid).find(({ text }) => /^([A-Z0-9]{4}[- ]){6}[A-Z0-9]{4}$/.test(text))
        ?.text,
    15_000,
  )
  if (code === undefined) throw new Error("no recovery code was shown")
  mac.click(named(mac.words(pid), "I’ve saved it"))
  await sleep(1000)
  mac.keys(`keystroke "${code}"`)
  await sleep(500)
  mac.keys("key code 36")
  await sleep(1000)
  show("code-typed")
  await until(() => !named(mac.words(pid), "Show it again"), 15_000)
  await until(() => mac.keychain().length > 0, 5000)
  facts.vaultKey = mac.keychain().length > 0
  show("vault-made")
  dump("vault", mac.words(pid))
  note("keychain", mac.keychain(), "prompts", prompts(events(), at))
  await quit()
})

await step("same-build", async () => {
  await sleep(2000)
  facts.again = await start()
  await sleep(8000)
  facts.again.prompts = counted(facts.again, prompts(events(), facts.again.at).length, 0)
  show("same-build")
  await quit()
})

await step("next-build", async () => {
  mac.install(app)
  makeNextBuild(INSTALLED)
  facts.next = await start()
  const met = new Map()
  const answer = async (ms) => {
    const end = Date.now() + ms
    while (Date.now() < end) {
      for (const prompt of prompts(events(), facts.next.at)) {
        if (met.has(prompt.id)) continue
        await sleep(500)
        const agent = mac.pid("SecurityAgent")
        const words = agent ? mac.words(agent) : []
        met.set(prompt.id, words.map(({ text }) => text).join(" "))
        show(`prompt-${met.size}`)
        const label = words.find(({ text }) => text.startsWith("Password"))
        const deny = named(words, "Deny")
        if (label && deny) mac.click({ x: deny.x, y: label.y })
        await sleep(300)
        mac.keys(`keystroke "${KEYCHAIN_PASSWORD}"`)
        if (agent && !mac.press(agent, "AXButton", "Always Allow"))
          mac.keys("key code 36")
        const isGone = () => lastPlace(events(), prompt.id) === undefined
        const answered = (await until(isGone, 5000)) === true
        note("prompt", met.size, answered ? "answered" : "still open")
        show(`prompt-${met.size}-after`)
      }
      await sleep(300)
    }
  }
  const [{ pid }] = mac.nessa()
  await page(pid)
  await answer(10_000)
  show("next-build")
  dump("next", mac.words(pid))
  await typeIn(pid, "Password", PASSWORD)
  mac.keys("key code 36")
  await answer(15_000)
  show("next-build-unlocked")
  facts.next.asked = [...met.values()]
})

await step("one-nessa", () => {
  facts.running = running()
  const dock = mac.words(mac.pid("Dock"))
  if (dock.length === 0) throw new Error("the Dock could not be read")
  facts.dock = dock.filter(({ text }) => /nessa/i.test(text)).map(({ text }) => text)
})

await step("reconnect", async () => {
  const [{ pid }] = mac.nessa()
  const words = await page(pid)
  const later = named(words, "Later") ?? named(words, "Close")
  if (later) mac.click(later)
  await sleep(1500)
  show("window")
  dump("window", mac.words(pid))
  const wrong = () => {
    const [panel] = mac.panels()
    return whatIsWrong(mac.words(pid), panel ? mac.words(panel.pid) : [])
  }
  const already = wrong()
  if (already !== "") throw new Error(`it was not connected before the cut: ${already}`)
  const before = new Set(mac.gateways().map((gateway) => gateway.pid))
  const [ended] = before
  if (ended === undefined) throw new Error("no server runs")
  const from = Date.now()
  mac.kill(ended)
  let said = ""
  let lost
  let back
  let server
  while (Date.now() - from < 30_000) {
    server ??= mac.gateways().some((one) => !before.has(one.pid))
      ? Date.now() - from
      : undefined
    const now = wrong()
    if (now !== said) note("the window says", Date.now() - from, now)
    if (now !== "" && lost === undefined) lost = Date.now() - from
    if (now === "" && said !== "") back = Date.now() - from
    if (now !== "") back = undefined
    said = now
    if (back !== undefined && Date.now() - from > back + 4000) break
    if (lost === undefined && Date.now() - from > 12_000) break
  }
  facts.reconnect = {
    ended: !mac.gateways().some((one) => one.pid === ended),
    server,
    lost,
    back,
  }
  show("reconnected")
})

await step("panel", async () => {
  mac.warmSystemSettings()
  await sleep(8000)
  mac.closeSystemSettings()
  const [{ pid }] = mac.panels()
  const icon = mac
    .words(pid)
    .find(({ role, text, x }) => role === "AXMenuBarItem" && text === "" && x > 300)
  if (!icon) throw new Error("the panel has no icon in the menu bar")
  mac.click(icon)
  await page(pid)
  await sleep(1500)
  show("panel")
  dump("panel", mac.words(pid))
  const allow = named(mac.words(pid), "Allow Screen Recording")
  if (!allow) throw new Error("the panel does not offer Allow Screen Recording")
  const seen = (from) => {
    const shown = events().filter(({ at, event }) => at >= from && event === "shown")
    const settings = shown.find(
      ({ owner, width }) => owner === "System Settings" && width > 300,
    )
    const card = shown.find(({ owner }) => /^Nessa/.test(owner))
    return settings && card ? { settings, card } : undefined
  }
  let from
  let both
  let pressed = 0
  while (both === undefined && pressed < 2) {
    pressed += 1
    from = Date.now()
    mac.click(allow)
    const pressedAt = from
    both = await until(() => seen(pressedAt), 15_000)
    if (both === undefined) show(`pressed-${pressed}`)
  }
  facts.card = { pressed }
  if (both === undefined) throw new Error("no card came")
  const { settings, card } = both
  facts.card.settingsMs = settings.at - from
  facts.card.afterSettingsMs = card.at - settings.at
  const told = () =>
    mac
      .words(card.pid)
      .map(({ text }) => text)
      .filter((text) => /^drag /i.test(text))
  const words = await until(() => {
    const now = told()
    return now.length > 0 ? now : undefined
  }, 5000)
  facts.card.words = [...new Set(words)]
  await sleep(1500)
  show("drag-card")
  const places = [settings.id, card.id].map((id) => lastPlace(events(), id))
  note("places", places)
  facts.card.beside = places.every(Boolean) ? touches(...places) : undefined
  const swept = Date.now()
  mac.sweep(settings.pid, 120, 3000)
  await sleep(600)
  facts.card.follows = following(events(), settings.id, card.id, swept, Date.now())
  show("drag-card-after")
})

await step("panel-crash", async () => {
  const [panel] = mac.panels()
  if (!panel) throw new Error("no panel runs")
  const before = mac.log().length
  const from = Date.now()
  mac.kill(panel.pid, "SIGABRT")
  const back = await until(
    () => mac.panels().find(({ pid }) => pid !== panel.pid),
    15_000,
  )
  const ms = back ? Date.now() - from : undefined
  await until(() => /back after a crash/.test(mac.log().slice(before)), 10_000)
  facts.panelCrash = { back: ms, said: linesAbout(mac.log().slice(before)) }
  if (!back) throw new Error("the panel did not come back")
  mac.kill(back.pid, "SIGTERM")
  await until(() => mac.panels().length === 0, 5000)
  await sleep(8000)
  facts.panelCrash.stayedAway = mac.panels().length === 0
  note("panel lines", linesAbout(mac.log().slice(before)))
})

await step("every-question", () => {
  const asked = prompts(events(), facts.next.at)
  const isOpen = asked.some(({ id }) => lastPlace(events(), id) !== undefined)
  facts.next.prompts =
    isOpen && asked.length < 2 ? undefined : counted(facts.next, asked.length, 1)
})
await step("quit", quit)
mac.close()
note("FACTS", facts)
const results = judge(facts)
note("RESULTS", results)
for (const [check, { result, note: why }] of Object.entries(results))
  console.log(`${result.padEnd(8)} ${check}: ${why}`)
process.exitCode = Object.values(results).some(({ result }) => result === "broken")
  ? 1
  : 0
