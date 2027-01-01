import { mkdirSync, readFileSync } from "node:fs"
import { makeNextBuild } from "./next-build.mjs"
import { openMac, sleep, until } from "./mac.mjs"
import { firstShown, following, prompts, readTimeline, startMarks } from "./timeline.mjs"

const [hands, directory, label, app] = process.argv.slice(2)
mkdirSync(directory, { recursive: true })
const mac = openMac(hands, directory)
const note = (...said) => console.log(`[${label}]`, ...said.map((x) => (typeof x === "string" ? x : JSON.stringify(x))))
const show = (name) => {
  const at = mac.picture(name)
  if (at) console.log(`IMAGE ${label}-${name} ${readFileSync(at).toString("base64")}`)
}
const dump = (name, pid) => {
  for (const { depth, role, text } of mac.words(pid).slice(0, 170))
    if (!role.startsWith("AXMenu") || depth < 3) note(name, `${" ".repeat(depth)}${role} ${text}`)
}
const events = () => readTimeline(mac.timeline())
const started = async (from) => {
  const before = startMarks(mac.log()).length
  const at = mac.open()
  const ready = await until(() => startMarks(mac.log()).slice(before).some((m) => m.mark === "gateway_ready"), 60_000)
  const window = firstShown(events(), { owner: "Nessa", from: at, large: 300 })
  note(from, { ready: ready === true, marks: startMarks(mac.log()).slice(before), windowMs: window && window.at - at, wallMs: Date.now() - at })
  return at
}
const quitAll = async () => {
  const at = Date.now()
  mac.quit()
  await until(() => mac.nessa().length === 0, 15_000)
  note("quit took", Date.now() - at, mac.ours())
}
try {
  mac.clear()
  mac.install(app)
  let at = await started("first start")
  await sleep(5000)
  note("first prompts", prompts(events(), at))
  await quitAll()
  mac.skipSetup()
  at = await started("second start")
  await sleep(6000)
  let [main] = mac.nessa()
  mac.keys('keystroke "2468"')
  mac.keys("key code 48")
  mac.keys('keystroke "2468"')
  await sleep(500)
  show("typed")
  mac.keys("key code 36")
  await sleep(4000)
  show("vault")
  dump("vault", main.pid)
  note("keychain", mac.keychain())
  for (const words of ["Done", "I saved it", "Continue", "Not now", "Close", "Later"])
    if (mac.press(main.pid, "AXButton", words)) note("pressed", words)
  await quitAll()
  await sleep(2000)
  at = await started("same build again")
  await sleep(10_000)
  note("same build prompts", prompts(events(), at))
  {
    await quitAll()
    for (const { pid } of [...mac.panels(), ...mac.gateways()]) note("still there before the next build", pid)
    mac.install(app)
    note("signatures", makeNextBuild("/Applications/Nessa.app"))
    at = await started("next build")
    const end = Date.now() + 40_000
    const met = new Set()
    while (Date.now() < end) {
      for (const prompt of prompts(events(), at)) {
        if (met.has(prompt.id)) continue
        met.add(prompt.id)
        show(`prompt-${met.size}`)
        const agent = mac.pid("SecurityAgent")
        note("PROMPT", prompt)
        if (agent) dump("prompt", agent)
        note("deny", agent && mac.press(agent, "AXButton", "Deny"))
        await sleep(700)
        show(`denied-${met.size}`)
      }
      await sleep(300)
    }
    note("next build prompts", met.size, "panels", mac.panels().length, "gateways", mac.gateways().length)
  }
  ;[main] = mac.nessa()
  show("main")
  dump("main", main.pid)
  let [panel] = mac.panels()
  note("panel", panel)
  dump("tray", panel.pid)
  const extra = mac.words(panel.pid).find(({ role }) => role === "AXMenuBarItem" || role === "AXStatusItem")
  note("tray item", extra, mac.click(panel.pid, extra?.role ?? "AXMenuBarItem", extra?.text ?? ""))
  await sleep(3000)
  show("panel")
  dump("panel", panel.pid)
  const [gateway] = mac.gateways()
  const cut = Date.now()
  mac.kill(gateway.pid)
  let last = ""
  while (Date.now() - cut < 25_000) {
    const said = mac.words(panel.pid).filter(({ role, text }) => role === "AXStaticText" && /connect|start/i.test(text)).map(({ text }) => text).join(" | ")
    if (said !== last) note("after the cut", Date.now() - cut, said)
    last = said
    await sleep(50)
  }
  show("after-cut")
  const pressed = Date.now()
  note("allow", mac.press(panel.pid, "AXButton", "Allow Screen Recording"))
  await sleep(8000)
  show("drag-card")
  note("windows since allow", events().filter((e) => e.at >= pressed && e.event !== "moved" && e.owner !== "Window Server"))
  for (const p of [...mac.nessa(), ...mac.panels()]) dump(`card ${p.pid}`, p.pid)
  const settings = mac.pid("System Settings")
  if (settings) {
    const from = Date.now()
    note("sweep", mac.sweep(settings, 120, 3000))
    await sleep(600)
    const leader = events().findLast((e) => e.owner === "System Settings" && e.width > 300)
    for (const follower of new Set(events().filter((e) => /^Nessa/.test(e.owner) && e.at >= from).map((e) => e.id)))
      note("following", follower, following(events(), leader.id, follower, from, Date.now()))
    note("moves", events().filter((e) => e.at >= from && e.event === "moved").length)
  }
  show("end")
  await quitAll()
} catch (error) {
  note("FAILED", String(error?.stack ?? error))
  show("failed")
} finally {
  mac.close()
}
