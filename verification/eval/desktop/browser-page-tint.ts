import assert from "node:assert/strict"
import { readFile } from "node:fs/promises"
import type { Page } from "playwright"
import { waitFor, type CheckContext } from "../src/index.ts"
import { emit } from "./linked-pages.ts"

type Engine = "chromium" | "webkit"

const TOOLBAR =
  ".project-page[data-stripless] .project-browser .workspace-browser-toolbar"
const PROBE = new URL("../../../src-tauri/src/browser-probe.js", import.meta.url)

const PAGE = new URL("../../../src-tauri/src/browser-page.js", import.meta.url)

const cover = (color: string) =>
  `<style>body{margin:0;background:${color}}i{display:block;height:99px;background:linear-gradient(red,blue)}</style><i></i>`

const pages: Readonly<Record<string, readonly [string, string | null]>> = {
  "no background": ["<p>hi", "#ffffff"],
  "body background": ["<style>body{background:#123456}</style>hi", "#123456"],
  "body over html": [
    "<style>html{background:#111}body{margin:0;height:100vh;background:#eee}</style>",
    "#eeeeee",
  ],
  "html above the body's margin": [
    "<style>html{background:#111}body{margin:20px;background:#eee}</style>hi",
    "#111111",
  ],
  "pictured html above a plain body": [
    '<meta name="theme-color" content="rebeccapurple"><style>html{background:linear-gradient(red,blue)}body{margin:20px;background:#fff}</style>hi',
    "#663399",
  ],
  "pictured html with no theme colour": [
    "<style>html{background:linear-gradient(red,blue)}body{margin:20px;background:#fff}</style>hi",
    null,
  ],
  "see-through body": [
    "<style>body{margin:0;height:100vh;background:rgba(255,0,0,.5)}</style>hi",
    "#ff8080",
  ],
  "see-through body over html": [
    "<style>html{background:#000}body{margin:0;height:100vh;background:rgba(255,255,255,.5)}</style>hi",
    "#808080",
  ],
  "see-through html": ["<style>html{background:rgba(255,0,0,.5)}</style>hi", "#ff8080"],
  "fixed header": [
    "<style>header{position:fixed;inset:0 0 auto;height:50px;background:#24292f}</style><header>x</header>",
    "#24292f",
  ],
  "see-through header": [
    "<style>body{margin:0;background:#000}header{height:50px;background:rgba(255,255,255,.5)}</style><header>x</header>",
    "#808080",
  ],
  "faded-out overlay": [
    "<style>body{background:#abcdef}div{position:fixed;inset:0;background:red;opacity:0}</style><div>x</div>",
    "#abcdef",
  ],
  "faded group whose child covers it": [
    "<style>body{margin:0;background:#fff}div{height:50px;background:blue;opacity:.5}b{display:block;height:50px;background:red}</style><div><b></b></div>",
    "#ff8080",
  ],
  "invisible frame over a header": [
    "<style>body{margin:0}header{height:50px;background:#24292f}canvas{position:fixed;inset:0;width:100%;opacity:0}</style><header></header><canvas></canvas>",
    "#24292f",
  ],
  "header inside a web component": [
    "<style>body{margin:0}</style><x-top></x-top><script>document.querySelector('x-top').attachShadow({mode:'open'}).innerHTML='<div style=\"height:50px;background:#24292f\">x</div>'</script>",
    "#24292f",
  ],
  "dark page by its meta tag": ['<meta name="color-scheme" content="dark">x', null],
  "modern colour syntax": ["<style>body{background:oklch(1 0 0)}</style>x", "#ffffff"],
  "picture with a theme colour": [
    `<meta name="theme-color" content="rebeccapurple">${cover("#fff")}`,
    "#663399",
  ],
  "picture with a theme colour for another screen": [
    `<meta name="theme-color" media="(max-width:1px)" content="red">${cover("#222")}`,
    "#222222",
  ],
  "picture with a broken theme colour": [
    `<meta name="theme-color" content="nope">${cover("#222")}`,
    "#222222",
  ],
  "dark page that names no colour": ["<style>:root{color-scheme:dark}</style>x", null],
  "page that breaks the read": [
    "<title>Still named</title><script>window.getComputedStyle=()=>{throw 1}</script>",
    null,
  ],
}

export async function pageTopColor(
  engine: Engine,
  { people, abort }: CheckContext,
): Promise<void> {
  const probe = await readFile(PROBE, "utf8")
  const opened = await people.owner.window(engine)
  const page = await opened.page.context().newPage()
  let body = ""
  await page.route("**/*", (route) =>
    new URL(route.request().url()).pathname === "/page"
      ? route.fulfill({ contentType: "text/html", body })
      : route.abort(),
  )
  try {
    for (const [name, [html, color]] of Object.entries(pages)) {
      body = `<!doctype html>${html}`
      await page.goto("http://top-color.test/page")
      const answer = (await page.evaluate(probe)) as readonly unknown[]
      assert.equal(answer[4], color, `${engine}: ${name}`)
      assert.equal(answer[5], name.startsWith("picture"), `${engine}: ${name}, a picture`)
      if (name === "page that breaks the read") assert.equal(answer[3], "Still named")
    }
    await stillLoadingAnswers(engine, page, probe, abort)
  } finally {
    await page.close()
  }
}

async function installPaintedBrowser(page: Page): Promise<void> {
  await page.evaluate(() => {
    const colors: Record<string, string | null> = {
      "dark.test": "#0d1117",
      "light.test": "#ffffff",
      "middle.test": "#1a73e8",
      "silent.test": null,
    }
    const urls = new Map<string, string>()
    const win = window as unknown as Record<string, unknown>
    win.__fakeBrowser = (key: string, action: { kind: string; url?: string }) => {
      if (action.kind === "close") urls.delete(key)
      if (action.kind === "show" || action.kind === "navigate")
        urls.set(key, action.url ?? "")
      const url = urls.get(key)
      if (!url || action.kind === "place") return Promise.resolve(null)
      return Promise.resolve({
        url,
        favicon: null,
        faviconSettled: true,
        title: `A page on ${new URL(url).hostname}`,
        color: action.kind === "read" ? (colors[new URL(url).hostname] ?? null) : null,
        audible: false,
        snapshot: null,
        canGoBack: false,
        canGoForward: false,
      })
    }
  })
}

const paint = (page: Page) =>
  page.evaluate((toolbar) => {
    const styleOf = (selector: string) => {
      const found = document.querySelector(selector)
      return found ? getComputedStyle(found) : null
    }
    return {
      header: styleOf(toolbar)?.backgroundColor ?? "",
      rule: styleOf(toolbar)?.borderBottomColor ?? "",
      address: styleOf(`${toolbar} .browser-address`)?.color ?? "",
      add: styleOf(".workspace-titlebar-extra .issues-add")?.backgroundColor ?? "",
      addInk: styleOf(".workspace-titlebar-extra .issues-add")?.color ?? "",
      tinted: document.querySelector(toolbar)?.hasAttribute("data-page-ink") ?? false,
    }
  }, TOOLBAR)

async function openBrowser(
  page: Page,
  install: () => Promise<void>,
  host: string,
): Promise<void> {
  await page.evaluate(() =>
    window.localStorage.setItem("nessa.desktop.workspace-layout", "issues"),
  )
  await page.reload()
  await install()
  await page.locator(".issues-side .issues-side-new").click()
  const field = page.locator(".project-new-tab-field input")
  await field.waitFor()
  await field.fill(host)
  await page.keyboard.press("Enter")
}

export async function headerTakesPageColor(
  engine: Engine,
  { people, abort }: CheckContext,
): Promise<void> {
  const opened = await people.owner.window(engine, { host: "desktop" })
  const { page } = opened
  await openBrowser(page, () => installPaintedBrowser(page), "dark.test")
  const white = "rgb(255, 255, 255)"
  const black = "rgb(0, 0, 0)"
  const seen = (what: string, header: string, ink: string) =>
    waitFor(
      () => paint(page),
      (each) =>
        each.header === header &&
        each.address === ink &&
        each.add === ink &&
        each.addInk === (ink === white ? black : white),
      abort,
      `${engine}: ${what}`,
    )
  const dark = await seen(
    "a dark page's colour under light text",
    "rgb(13, 17, 23)",
    white,
  )
  assert.equal(dark.rule, "rgba(0, 0, 0, 0)", `${engine}: no line under a tinted header`)

  const visit = async (host: string) => {
    await page.locator(`${TOOLBAR} button.browser-address`).click()
    await page.locator(`${TOOLBAR} .browser-address input`).fill(host)
    await page.keyboard.press("Enter")
  }
  await page.getByRole("button", { name: "Hide Sidebar" }).click()
  const corner = await waitFor(
    () =>
      page.evaluate((toolbar) => {
        const toggle = document.querySelector(".workspace-titlebar-navigation button")
        const back = document.querySelector(`${toolbar} button`)
        return {
          open: toggle?.getAttribute("aria-expanded"),
          ink: toggle ? getComputedStyle(toggle).getPropertyValue("--foreground") : "",
          gap:
            toggle && back
              ? back.getBoundingClientRect().left - toggle.getBoundingClientRect().right
              : -1,
        }
      }, TOOLBAR),
    (each) => each.open === "false" && each.gap >= 0,
    abort,
    `${engine}: Back to stand clear of the sidebar's button once the sidebar is hidden`,
  )
  assert.equal(corner.ink.trim(), "#fff", `${engine}: the sidebar's button takes the ink`)
  await visit("light.test")
  await seen("a light page's colour under dark text", white, black)
  await visit("middle.test")
  await seen("a mid-tone page's colour", "rgb(26, 115, 232)", black)
  await page.locator(`${TOOLBAR} button.browser-address`).hover()
  await waitFor(
    () =>
      page.evaluate((toolbar) => {
        const rest = document.querySelector(`${toolbar} .browser-address-rest`)
        const box = document.querySelector(`${toolbar} .browser-address-box`)
        return {
          text: rest ? getComputedStyle(rest).color : "",
          shade: box ? getComputedStyle(box).backgroundColor : "",
        }
      }, TOOLBAR),
    (each) => each.text === black && /^color\(srgb 1 1 1 \/ 0\.07\)$/.test(each.shade),
    abort,
    `${engine}: the title in full ink, and the address box lightened, over a mid-tone page`,
  )
  const app = await page.evaluate(() => {
    const probe = document.createElement("span")
    probe.style.cssText = "color: var(--foreground); background: var(--background)"
    document.body.append(probe)
    const { color, backgroundColor } = getComputedStyle(probe)
    probe.remove()
    return { ink: color, opposite: backgroundColor }
  })
  assert.ok(
    ![white, black].includes(app.ink),
    `${engine}: the app's ink differs from a page's`,
  )
  await visit("silent.test")
  await waitFor(
    () => paint(page),
    (each) => !each.tinted && each.add === app.ink && each.addInk === app.opposite,
    abort,
    `${engine}: a page that names no colour gives the header back to the app, with Add a solid fill`,
  )
}

const loadingPages = [
  { name: "plain page", html: "<p>hi", color: "#ffffff", pictured: false },
  {
    name: "page topped by a picture",
    html: `<title>x</title><style>body{margin:0}img{display:block;width:100%;height:300px}</style><img src="data:image/svg+xml,<svg xmlns='http://www.w3.org/2000/svg' width='9' height='9'><rect width='9' height='9' fill='red'/></svg>"><p>hi`,
    color: "#ffffff",
    pictured: true,
  },
] as const

async function stillLoadingAnswers(
  engine: Engine,
  page: Page,
  probe: string,
  abort: AbortSignal,
): Promise<void> {
  for (const { name, html, color, pictured } of loadingPages) {
    await page.route("**/slow.png", () => undefined)
    await page.route("**/loading", (route) =>
      route.fulfill({
        contentType: "text/html",
        body: `<!doctype html>${html}<img style="width:1px;height:1px" src="/slow.png">`,
      }),
    )
    await page.goto("http://top-color.test/loading", { waitUntil: "commit" })
    const answer = await waitFor(
      () => page.evaluate(probe) as Promise<readonly unknown[]>,
      (each) => each[4] !== null,
      abort,
      `${engine}: a colour for a ${name} that is still loading`,
    )
    assert.notEqual(await page.evaluate("document.readyState"), "complete")
    assert.deepEqual([answer[4], answer[5]], [color, pictured], `${engine}: ${name}`)
    await page.unroute("**/loading")
  }
}

const followedPage = `<!doctype html><title>Followed</title>
<style>body{margin:0;background:#f0f2f5}header{height:60px;background:#fff}main{height:4000px}</style>
<header>top</header><main>rest</main>`
const lateHeader = `<!doctype html><title>Followed</title>
<style>body{margin:0;height:4000px}header{position:fixed;inset:0 0 auto;height:60px;background:#fff}.down{background:#f0f2f5}</style>
<header>top</header><script>addEventListener("scroll",()=>setTimeout(()=>document.querySelector("header").classList.toggle("down",scrollY>0),50))</script>`
const shadedPage = `<!doctype html><title>Followed</title>
<style>body{margin:0;background:#fff}main{height:4000px}.shade{position:fixed;inset:0;background:rgba(0,0,0,.5);animation:shade .1s}@keyframes shade{from{opacity:0}}</style>
<main>rest</main>`
const FOLLOWS_WITHIN_MS = 200
const TURNS = 6
const scrollTurn = (away: boolean) =>
  new Promise<number>((resolve) => {
    window.addEventListener(
      "scroll",
      (event) => resolve(performance.timeOrigin + event.timeStamp),
      { once: true },
    )
    window.scrollTo(0, away ? 200 : 0)
  })
const shadeTurn = (away: boolean) => {
  if (away)
    document.body.append(
      Object.assign(document.createElement("div"), { className: "shade" }),
    )
  else document.querySelector(".shade")?.remove()
  return performance.timeOrigin + new Event("turned").timeStamp
}

export async function headerFollowsPage(
  engine: Engine,
  { people, abort }: CheckContext,
): Promise<void> {
  const [probe, source] = await Promise.all([
    readFile(PROBE, "utf8"),
    readFile(PAGE, "utf8"),
  ])
  const script = source
    .replace("__NESSA_CHANNEL__", '"followed"')
    .replace("__NESSA_SETTLING__", '"settling"')
    .replace("__NESSA_LONGEST__", "2048")
  const opened = await people.owner.window(engine, { host: "desktop" })
  const { page } = opened
  const browser = page.context().browser()
  assert.ok(browser, `${engine}: the window has its own browser`)
  const visiting = await browser.newContext()
  const visited = await visiting.newPage()
  try {
    let key = ""
    let body = followedPage
    let reads = 0
    await visited.route("**/*", (route) =>
      new URL(route.request().url()).pathname === "/"
        ? route.fulfill({ contentType: "text/html", body })
        : route.abort(),
    )
    await visited.exposeFunction("nessaPosted", (body: string) => {
      const { kind } = JSON.parse(body) as { kind: string }
      if (kind === "repainted" && key)
        return emit(page, "nessa://browser-repainted", { key })
    })
    await visited.addInitScript(() => {
      const host = window as unknown as {
        nessaPosted: (body: string) => void
        ipc: { postMessage: (body: string) => void }
      }
      host.ipc = { postMessage: (body) => host.nessaPosted(body) }
    })
    await visited.addInitScript(script)
    await visited.goto("https://followed.test/")
    await page.exposeFunction("nessaRead", async (asked: string) => {
      key = asked
      reads += 1
      return (await visited.evaluate(probe)) as unknown
    })
    const install = () =>
      page.evaluate(() => {
        const host = window as unknown as {
          nessaRead: (key: string) => Promise<readonly unknown[]>
          __fakeBrowser: (key: string, action: { kind: string }) => Promise<unknown>
        }
        host.__fakeBrowser = async (key, action) => {
          if (action.kind === "place" || action.kind === "close") return null
          const answer =
            action.kind === "read" || action.kind === "glance"
              ? await host.nessaRead(key)
              : []
          return {
            url: "https://followed.test/",
            favicon: null,
            faviconSettled: true,
            title: "Followed",
            color: answer[4] ?? null,
            audible: false,
            snapshot: null,
            canGoBack: false,
            canGoForward: false,
          }
        }
      })
    await openBrowser(page, install, "followed.test")
    const header = (color: string, what: string) =>
      waitFor(
        () => paint(page),
        (each) => each.header === color,
        abort,
        `${engine}: ${what}`,
      )
    await header("rgb(255, 255, 255)", "the page's white top")
    await page.evaluate((toolbar) => {
      const bar = document.querySelector(toolbar)
      const seen: { color: string; at: number }[] = []
      Object.assign(window, { __headerColors: seen })
      if (!bar) return
      new MutationObserver(() =>
        requestAnimationFrame((at) =>
          seen.push({
            color: getComputedStyle(bar).backgroundColor,
            at: performance.timeOrigin + at,
          }),
        ),
      ).observe(bar, { attributes: true, attributeFilter: ["style"] })
    }, TOOLBAR)
    const gray = "rgb(240, 242, 245)"
    for (const [name, html, awayColor, act] of [
      ["a page that scrolls under", followedPage, gray, scrollTurn],
      ["a page that changes its header after a scroll", lateHeader, gray, scrollTurn],
      [
        "a page that opens a box over itself",
        shadedPage,
        "rgb(128, 128, 128)",
        shadeTurn,
      ],
    ] as const) {
      body = html
      await visited.goto("https://followed.test/")
      await header("rgb(255, 255, 255)", `the white top of ${name}`)
      const waits: { away: number[]; back: number[] } = { away: [], back: [] }
      for (let turn = 0; turn < TURNS; turn += 1) {
        const away = turn % 2 === 0
        const color = away ? awayColor : "rgb(255, 255, 255)"
        await new Promise((resolve) => setTimeout(resolve, 150 + turn * 90))
        const began = await visited.evaluate(act, away)
        await header(color, `the page's top after change ${turn + 1}`)
        const shown = await waitFor(
          () =>
            page.evaluate(
              () =>
                (window as unknown as { __headerColors: { color: string; at: number }[] })
                  .__headerColors,
            ),
          (each) => each.at(-1)?.color === color,
          abort,
          `${engine}: the frame that showed ${color}`,
        )
        const at = shown.at(-1)?.at ?? Infinity
        waits[away ? "away" : "back"].push(at - began)
      }
      console.log(`${engine}: header follows ${name}, ms: ${JSON.stringify(waits)}`)
      for (const wait of [...waits.away, ...waits.back])
        assert.ok(
          wait < FOLLOWS_WITHIN_MS,
          `${engine}: the header took ${wait}ms to follow the page`,
        )
    }
    const readsBefore = reads
    const seconds = await visited.evaluate(
      () =>
        new Promise<number>((resolve) => {
          let first = 0
          let step = 0
          const next = (at: number) => {
            first ||= at
            step += 1
            window.scrollTo(0, 200 + step * 10)
            if (step < 120) requestAnimationFrame(next)
            else resolve((at - first) / 1000)
          }
          requestAnimationFrame(next)
        }),
    )
    const perSecond = (reads - readsBefore) / seconds
    console.log(`${engine}: reads while scrolling: ${perSecond.toFixed(1)} a second`)
    assert.ok(perSecond <= 13, `${engine}: ${perSecond} reads a second while scrolling`)
  } finally {
    await visiting.close()
  }
}
