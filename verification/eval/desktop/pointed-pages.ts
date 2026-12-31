import { readFileSync } from "node:fs"
import type { FrameLocator, Page } from "playwright"
import type { LivePage } from "./linked-pages.ts"

const script = (name: string) =>
  readFileSync(new URL(`../../../src-tauri/src/${name}`, import.meta.url), "utf8")

const APP = `<!doctype html><title>Shop settings</title>
<style>
  body { margin: 0; font: 16px system-ui; color: #1c2330; background: #fff }
  main { padding: 48px 56px }
  form { display: flex; gap: 12px; align-items: center; margin: 24px 0 }
  input, button { font: inherit; padding: 10px 14px; border-radius: 8px }
  input { border: 1px solid #c8ced8 }
  button { border: 0; background: #1c7c54; color: #fff }
  section { height: 120px; overflow: auto; border: 1px solid #e2e6ec; padding: 0 16px }
</style>
<main>
  <h1>Shop settings</h1>
  <form>
    <input aria-label="Shop name" value="typed by the person">
    <input type="hidden" name="children"><input type="hidden" name="id"><input type="hidden" name="attributes">
    <button id="save" type="button" class="primary">Save changes</button>
    <button type="button">Undo</button>
  </form>
  <section id="orders">${Array.from({ length: 30 }, (_, at) => `<p>Order ${at + 1}</p>`).join("")}</section>
</main>`

const START = `(() => {
  const save = document.querySelector("#save")
  save.addEventListener("click", () => { parent.__pageClicks += 1 })
  const component = (name, above) => ({ type: Object.assign(() => null, { displayName: name }), return: above })
  const form = component("SettingsForm", component("App", null))
  save["__reactFiber$eval"] = {
    type: "button",
    _debugSource: { fileName: "/src/settings-form.tsx", lineNumber: 42 },
    return: form,
  }
})()`

export async function installPointedPages(page: Page): Promise<void> {
  const inPage = async (key: string, code: string): Promise<unknown> => {
    const drawn = await page.locator(`[data-pointed-page="${key}"]`).elementHandle()
    const frame = await drawn?.contentFrame()
    if (!frame) throw new Error("the page is not drawn")
    return frame.evaluate(code)
  }
  await page.exposeFunction("__inPage", inPage)
  await page.evaluate(
    ({ app, start, point, component }) => {
      type Action = {
        kind: string
        on?: boolean
        keep?: readonly string[]
        taken?: string | null
      }
      type Answer = Record<string, unknown> | null
      const win = window as unknown as {
        __fakeBrowser: (key: string, action: Action) => Promise<Answer>
        __fakeHostEmit: (event: string, data: unknown) => void
        __inPage: typeof inPage
        __pageClicks: number
        __pointsKept: number
        __pointAsks: { key: string; on: boolean }[]
        __livePages: { live: Record<string, LivePage> }
      }
      win.__pageClicks = 0
      win.__pointAsks = []
      const frames = new Map<string, { frame: HTMLIFrameElement; url: string }>()
      let lastAsk: Promise<unknown> = Promise.resolve()
      const isPage = (each: Element | null) =>
        each?.matches("[data-pointed-page]") === true
      const nativeAt = document.elementFromPoint.bind(document)
      document.elementFromPoint = (x, y) =>
        isPage(nativeAt(x, y))
          ? (document.elementsFromPoint(x, y).find((each) => !isPage(each)) ?? null)
          : nativeAt(x, y)
      const under = win.__fakeBrowser
      const place = (key: string, frame: HTMLIFrameElement) => {
        const bounds = win.__livePages.live[key]?.bounds
        frame.style.cssText =
          "position:fixed;z-index:2147483647;border:0;background:#fff;pointer-events:auto"
        frame.style.display = bounds ? "block" : "none"
        for (const side of ["left", "top", "width", "height"] as const)
          frame.style[side] = `${bounds?.[side] ?? 0}px`
      }
      const show = async (key: string, url: string) => {
        const shown = frames.get(key)
        if (shown?.url === url) return place(key, shown.frame)
        shown?.frame.remove()
        const frame = document.createElement("iframe")
        frame.dataset.pointedPage = key
        frame.srcdoc = app
        place(key, frame)
        frames.set(key, { frame, url })
        const loaded = new Promise((done) => frame.addEventListener("load", done))
        document.body.append(frame)
        await loaded
        frame.contentWindow?.addEventListener(
          "pointerdown",
          () => win.__fakeHostEmit("nessa://browser-input", { key, press: null }),
          true,
        )
        await win.__inPage(key, start)
        await win.__inPage(key, point.replace("window.top !== window", "false"))
      }
      const picture = () => {
        const canvas = document.createElement("canvas")
        canvas.width = 320
        canvas.height = 200
        const pen = canvas.getContext("2d")
        if (pen) {
          pen.fillStyle = "#dfe9e4"
          pen.fillRect(0, 0, 320, 200)
          pen.fillStyle = "#1c7c54"
          pen.fillRect(120, 80, 90, 28)
        }
        return canvas.toDataURL("image/png")
      }
      win.__fakeBrowser = async (key, action) => {
        const answer = await under(key, action)
        if (!answer) {
          if (action.kind !== "close") return answer
          frames.get(key)?.frame.remove()
          frames.delete(key)
          return answer
        }
        if (action.kind === "snapshot") return { ...answer, snapshot: picture() }
        await show(key, String(answer.url))
        if (action.kind !== "point") return answer
        win.__pointAsks.push({ key, on: action.on === true })
        if (!frames.has(key)) return answer
        const asked = lastAsk.then(async () => ({
          component: action.on ? await win.__inPage(key, component) : null,
          element: await win.__inPage(
            key,
            `globalThis.nessaPoint?.(${action.on}, ${JSON.stringify(action.keep)}, ${JSON.stringify(action.taken ?? null)}) ?? null`,
          ),
        }))
        lastAsk = asked.catch(() => null)
        const { component: made, element } = await asked
        win.__pointsKept = action.keep?.length ?? 0
        return element
          ? { ...answer, pointed: { element: { ...element }, component: made } }
          : answer
      }
    },
    {
      app: APP,
      start: START,
      point: script("browser-point.js"),
      component: script("browser-component.js"),
    },
  )
}

export const pointedPage = (page: Page, key: string): FrameLocator =>
  page.frameLocator(`[data-pointed-page="${key}"]`)

export const pageClicks = (page: Page): Promise<number> =>
  page.evaluate(() => (window as unknown as { __pageClicks: number }).__pageClicks)

export const lastPointAsk = (page: Page): Promise<boolean | undefined> =>
  page.evaluate(
    () =>
      (window as unknown as { __pointAsks: { on: boolean }[] }).__pointAsks.at(-1)?.on,
  )

export const pointsKept = (page: Page): Promise<number> =>
  page.evaluate(() => (window as unknown as { __pointsKept: number }).__pointsKept)
