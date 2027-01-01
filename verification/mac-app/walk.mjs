import { mkdirSync, readFileSync } from "node:fs"
import { openMac, sleep, until } from "./mac.mjs"
import { makeNextBuild } from "./next-build.mjs"
import { firstShown, following, prompts, readTimeline, startMarks } from "./timeline.mjs"

const PASSWORD = "maple-orbit-7391"
const INSTALLED = "/Applications/Nessa.app"
const [hands, directory, label, archive] = process.argv.slice(2)
mkdirSync(directory, { recursive: true })
const mac = openMac(hands, directory)
const facts = {}
const note = (...said) =>
  console.log(
    `[${label}]`,
    ...said.map((part) => (typeof part === "string" ? part : JSON.stringify(part))),
  )
const show = (name) => {
  const at = mac.picture(name)
  if (at) console.log(`IMAGE ${label}-${name} ${readFileSync(at).toString("base64")}`)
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

async function start() {
  const before = startMarks(mac.log()).length
  const at = mac.open()
  const marks = () => startMarks(mac.log()).slice(before)
  await until(() => marks().some(({ mark }) => mark === "gateway_ready"), 60_000)
  const window = firstShown(events(), { owner: "Nessa", from: at, large: 300 })
  const ready = marks().find(({ mark }) => mark === "gateway_ready")
  return { at, windowMs: window && window.at - at, readyMs: ready?.ms }
}

async function quit() {
  mac.quit()
  if (!(await until(() => mac.nessa().length === 0, 15_000))) throw new Error("Nessa did not quit")
}

const reconnecting = ({ role, text }) =>
  role === "AXStaticText" && /reconnecting|starting…|connecting to|not connected/i.test(text)

await step("first-start", async () => {
  mac.clear()
  mac.freshKeychain()
  mac.install(archive)
  facts.first = await start()
  await sleep(5000)
  facts.first.prompts = prompts(events(), facts.first.at).length
  show("first-start")
  await quit()
  mac.skipSetup()
})

await step("vault", async () => {
  facts.second = await start()
  const { at } = facts.second
  const [{ pid }] = mac.nessa()
  if (!named(await page(pid), "Create vault")) await sleep(3000)
  mac.keys(`keystroke "${PASSWORD}"`)
  mac.keys("key code 48")
  mac.keys(`keystroke "${PASSWORD}"`)
  await sleep(500)
  mac.keys("key code 36")
  const made = await until(() => !named(mac.words(pid), "Create vault"), 15_000)
  await until(() => mac.keychain().length > 0, 5000)
  facts.vaultKey = made === true && mac.keychain().length > 0
  show("vault-made")
  dump("vault", mac.words(pid))
  note("keychain", mac.keychain(), "prompts", prompts(events(), at))
  await quit()
})

await step("same-build", async () => {
  await sleep(2000)
  facts.again = await start()
  await sleep(8000)
  facts.again.prompts = prompts(events(), facts.again.at).length
  show("same-build")
  await quit()
})

await step("next-build", async () => {
  mac.install(archive)
  makeNextBuild(INSTALLED)
  facts.next = await start()
  const met = new Map()
  const end = Date.now() + 30_000
  while (Date.now() < end) {
    for (const prompt of prompts(events(), facts.next.at)) {
      if (met.has(prompt.id)) continue
      const agent = mac.pid("SecurityAgent")
      const words = agent ? mac.words(agent) : []
      met.set(prompt.id, words.map(({ text }) => text).join(" "))
      note("prompt", prompt, met.get(prompt.id))
      show(`prompt-${met.size}`)
      if (agent) mac.press(agent, "AXButton", "Deny")
      await sleep(700)
    }
    await sleep(300)
  }
  facts.next.prompts = met.size
  facts.next.asked = [...met.values()]
})

await step("reconnect", async () => {
  const [{ pid }] = mac.nessa()
  const words = await page(pid)
  const later = named(words, "Later") ?? named(words, "Close")
  if (later) mac.click(later)
  await sleep(1500)
  show("window")
  dump("window", mac.words(pid))
  const gateways = mac.gateways()
  note("gateways", gateways)
  const from = Date.now()
  mac.kill(gateways[0].pid)
  let said = ""
  let lost
  let back
  let server
  const [panel] = mac.panels()
  while (Date.now() - from < 30_000) {
    server ??= mac.gateways().some((one) => one.pid !== gateways[0].pid)
      ? Date.now() - from
      : undefined
    const now = [...mac.words(pid), ...mac.words(panel.pid)].filter(reconnecting).map(({ text }) => text).join(" | ")
    if (now !== said) note("the window says", Date.now() - from, now)
    if (now !== "" && lost === undefined) lost = Date.now() - from
    if (now === "" && said !== "") back = Date.now() - from
    if (now !== "") back = undefined
    said = now
    if (back !== undefined && Date.now() - from > back + 4000) break
    if (lost === undefined && Date.now() - from > 12_000) break
  }
  facts.reconnect = { server, lost, back }
  show("reconnected")
})

await step("one-nessa", async () => {
  facts.running = {
    windows: mac.nessa().length,
    panels: mac.panels().length,
    gateways: mac.gateways().length,
  }
  facts.dock = mac
    .words(mac.pid("Dock"))
    .filter(({ text }) => /nessa/i.test(text))
    .map(({ text }) => text)
})

await step("panel", async () => {
  const [{ pid }] = mac.panels()
  const extra = mac.words(pid).find(({ role, text, x }) => role === "AXMenuBarItem" && text === "" && x > 300)
  note("tray", extra)
  const opened = Date.now()
  mac.click(extra)
  await page(pid)
  facts.panel = { readMs: Date.now() - opened }
  await sleep(1500)
  show("panel")
  dump("panel", mac.words(pid))
  const allow = named(mac.words(pid), "Allow Screen Recording")
  if (!allow) throw new Error("the panel does not offer Allow Screen Recording")
  const settingsUp = (from) =>
    until(() => events().some(({ at, event, owner }) => at >= from && event === "shown" && owner !== "Window Server"), 3000)
  let pressed = Date.now()
  mac.click(allow)
  facts.panel.firstClick = (await settingsUp(pressed)) === true
  if (!facts.panel.firstClick) {
    show("first-click")
    pressed = Date.now()
    mac.click(allow)
  }
  await sleep(9000)
  show("drag-card")
  const shown = events().filter(
    ({ at, event, owner }) => at >= pressed && event === "shown" && owner !== "Window Server",
  )
  note("after Allow", shown.map((event) => ({ ...event, after: event.at - pressed })))
  for (const { pid: one } of [...mac.nessa(), ...mac.panels()])
    dump(`card-${one}`, mac.words(one).filter(({ depth }) => depth < 12))
  const settings = mac.pid("System Settings")
  const from = Date.now()
  note("moved", mac.sweep(settings, 120, 3000))
  await sleep(600)
  const all = events()
  const leader = all.findLast(({ owner, width }) => owner === "System Settings" && width > 300)
  for (const card of shown.filter(({ owner }) => /^Nessa/.test(owner)))
    note("following", card, following(all, leader?.id, card.id, from, Date.now()))
  note("moves", all.filter(({ at, event }) => at >= from && event === "moved").slice(0, 12))
  show("end")
})

await step("quit", quit)
mac.close()
note("FACTS", facts)
