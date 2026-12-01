/** Drive the desktop's pane menu and address bar in a native dev build.
 * The fixture reports its URL from inside the child webview and inside the
 * OS-registered browser. The desktop driver never supplies the second URL.
 */
import assert from "node:assert/strict"
import { execFileSync, spawn } from "node:child_process"
import { mkdtempSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { randomUUID } from "node:crypto"
import { once } from "node:events"
import { createServer } from "node:http"
import { createServer as createViteServer } from "vite"

const scratch = mkdtempSync(join(tmpdir(), "nessa-browser-"))
const inspector = join(scratch, "window-check")
const capture = process.env.NESSA_BROWSER_SCREENSHOT || join(scratch, "pane.png")
const marker = randomUUID()
const seen = []
const result = Promise.withResolvers()
const service = createServer(async (request, response) => {
  // Keep the initial navigation uncommitted while the native host polls the URL.
  if (request.url === "/pending") return
  if (request.method === "POST" && request.url === "/seen") {
    let data = ""
    for await (const chunk of request) {
      data += chunk
      if (data.length > 4096) return response.writeHead(413).end()
    }
    try {
      const report = JSON.parse(data)
      if (report.marker !== marker) return response.writeHead(400).end()
      seen.push(report)
    } catch {
      return response.writeHead(400).end()
    }
    return response.end()
  }
  if (request.url === "/tab-icon.svg") {
    response.setHeader("Content-Type", "image/svg+xml")
    return response.end(
      '<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32"><rect width="32" height="32" rx="6" fill="#20584a"/><circle cx="16" cy="16" r="8" fill="#e8f5d1"/></svg>',
    )
  }
  if (request.url === "/favicon.ico") return response.writeHead(404).end()
  response.setHeader("Content-Type", "text/html")
  response.end(`<title>Nessa browser test</title>${request.url === "/first" ? "" : '<link rel="icon" href="/tab-icon.svg">'}<style>html{background:#e8f5d1;color:#213820;font:18px system-ui;padding:2rem}p{font:12px monospace}</style><h1>Local browser check</h1><p>${marker}</p><script>
    if (location.pathname === "/second") history.replaceState(null,"","/report?q=1#chart")
    sessionStorage.client ||= crypto.randomUUID()
    addEventListener("pageshow",()=>fetch("/seen",{method:"POST",body:JSON.stringify({
      url:location.href, marker:document.querySelector("p").textContent, client:sessionStorage.client,
      bridge:typeof window.__TAURI_INTERNALS__, standalone:top===window, agent:navigator.userAgent
    })}))
  </script>`)
})
service.listen(0, "127.0.0.1")
await once(service, "listening")
const origin = `http://127.0.0.1:${service.address().port}`
const driver = `
  async function until(read, label) {
    const end=performance.now()+12000
    while(performance.now()<end) {
      const result=await read()
      if(result) return result
      await new Promise(r=>setTimeout(r,50))
    }
    throw Error("Timed out waiting for "+label+"; "+JSON.stringify([...document.querySelectorAll(".workspace-browser-page,.workspace-conversation,#workspace-panel,[role=dialog],.workspace-titlebar-navigation,.workspace-panel-tabs,#workspace-panel [role=tab],#workspace-panel [data-slot=chat-tabs]")].map(e=>[e.className,e.getBoundingClientRect().toJSON()])))
  }
  const button = name => document.querySelector('[aria-label="'+name+'"]')
  const active=()=>document.querySelector('#workspace-panel .workspace-browser:not([hidden])')
  const control=name=>active()?.querySelector('[aria-label="'+name+'"]')
  const address=()=>control("Web address")
  const visits=async()=>await (await fetch("/_browser_visits")).json()
  function visit(text) {
    const field=address()
    field.focus()
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,"value").set.call(field,text)
    field.dispatchEvent(new Event("input",{bubbles:true}))
    field.form.requestSubmit()
  }
  try {
    const menu=await until(()=>button("Pane Actions"),"Pane Actions")
    menu.focus()
    menu.dispatchEvent(new KeyboardEvent("keydown",{key:"Enter",bubbles:true}))
    const item=await until(()=>Array.from(document.querySelectorAll('[role="menuitem"]')).find(e=>e.textContent.includes("Open Browser Tab")),"browser menu item")
    item.click()
    await until(address,"browser address bar")
    const controls=[...address().closest(".workspace-browser-toolbar").querySelectorAll("button,input")].map(el=>el.getAttribute("aria-label"))
    if (controls.join("|")!=="Back|Forward|Reload|Web address|Open in browser") throw Error("Unexpected toolbar order: "+controls.join(", "))
    const slot=active().querySelector(".workspace-browser-page")
    await until(()=>{
      // The sample can offer to unlock local storage. Dismiss that optional dialog
      // through its own close control before checking the unobscured workspace.
      document.querySelector('[role="dialog"]:has([data-vault-dialog]) [data-slot="dialog-close-button"]')?.click()
      const rect=slot.getBoundingClientRect()
      const sidebar=slot.closest("#workspace-panel")
      const chat=document.querySelector(".workspace-conversation")
      return rect.width>=320 && rect.height>=200 &&
        (sidebar && chat && chat.clientWidth>=280 && chat.getBoundingClientRect().right<=rect.left+1) &&
        document.elementFromPoint(rect.x+rect.width/2,rect.y+rect.height/2)===slot
    },"readable browser layout")
    // A widget gutter around a native page is visible as a frame along the rail.
    const fitsPanel=()=>{
      const panel=slot.closest("#workspace-panel").getBoundingClientRect()
      const page=slot.getBoundingClientRect()
      const toolbar=active().querySelector(".workspace-browser-toolbar").getBoundingClientRect()
      const tabs=document.querySelector("#workspace-panel .workspace-panel-tabs").getBoundingClientRect()
      return Math.abs(panel.left-page.left)<1 && Math.abs(panel.right-page.right)<1 &&
        Math.abs(panel.bottom-page.bottom)<1 && Math.abs(tabs.bottom-toolbar.top)<1 &&
        Math.abs(toolbar.bottom-page.top)<1
    }
    await until(fitsPanel,"browser flush with docked panel")
    // Read the same native child that the address bar polls, before WebKit
    // has a document. This used to panic on the desktop event-loop thread.
    const { previewPane } = await import("/src/host/window.ts")
    const pendingKey = crypto.randomUUID()
    try {
      await previewPane(pendingKey, {kind:"show", url:"${origin}/pending", bounds:null})
      const initial = await previewPane(pendingKey, {kind:"read"})
      if (!["", "about:blank", "${origin}/pending"].includes(initial.url))
        throw Error("Unexpected URL while the first response was pending")
    } finally {
      await previewPane(pendingKey, {kind:"close"})
    }
    visit("GII")
    await until(()=>!control("Reload").disabled,"single-label navigation accepted")
    visit("${origin}/first")
    await until(async()=>(await visits()).some(v=>v.url==="${origin}/first"),"first page")
    await until(()=>address().value==="${origin}/first","first address")
    visit("${origin}/second")
    await until(()=>address().value==="${origin}/report?q=1#chart" && !control("Back").disabled,"second address")
    const icon=()=>document.querySelector('#workspace-panel [aria-selected="true"] img.browser-tab-favicon')
    await until(()=>icon()?.naturalWidth===32,"page favicon in sidebar tab")
    const paint=await fetch("/_browser_paint",{method:"POST"})
    if (!paint.ok) throw Error("The fixture was not visible in the Nessa window")
    button("Expand Panel").click()
    await until(()=>{
      const tabs=document.querySelector("#workspace-panel [role=tab]")
      const hostControls=document.querySelector(".workspace-titlebar-navigation")
      if (!button("Restore Panel (Esc)") || !fitsPanel() || !tabs || !hostControls) return false
      const start=tabs.getBoundingClientRect().left
      const edge=Math.max(hostControls.getBoundingClientRect().right,slot.getBoundingClientRect().left)
      return start>=edge-1 && start-edge<=16
    },"expanded browser aligned beside window controls")
    await until(async()=>(await fetch("/_browser_expanded",{method:"POST"})).ok,"native page painted after expansion")
    button("Restore Panel (Esc)").click()
    await until(()=>button("Expand Panel") && fitsPanel(),"browser flush after restoring panel")
    const absent=async(path="/_browser_absent")=>{
      const check=await fetch(path,{method:"POST"})
      if (!check.ok) throw Error("The closed or background browser is still painted")
    }
    const toggle=()=>document.querySelector('button[aria-controls="workspace-panel"][aria-expanded]').click()
    toggle()
    await until(()=>!address(),"hidden sidebar")
    await absent()
    toggle()
    await until(()=>address()?.value==="${origin}/report?q=1#chart","restored sidebar")
    button("New browser tab").click()
    await until(()=>address()?.value==="","second tab")
    await absent()
    const closeActive=()=>document.querySelector('#workspace-panel [role="tab"][aria-selected="true"]').parentElement.querySelector('[data-slot="chat-tab-close"]').click()
    visit("${origin}/recovery")
    await until(async()=>(await visits()).some(v=>v.url==="${origin}/recovery"),"second tab loaded")
    // Retire this real native child behind the component, then let its normal
    // status poll discover the loss. Only the verification build exposes its key.
    await previewPane(window.__verificationBrowserKey, {kind:"close"})
    const retry=()=>Array.from(document.querySelectorAll('#workspace-panel button')).find(b=>b.textContent.trim()==="Try again")
    await until(()=>retry() && document.querySelector('#workspace-panel [role="alert"]')?.textContent.includes("Browser failed"),"local browser failure")
    await absent("/_browser_failure")
    const composer=await until(()=>document.querySelector('.workspace-conversation textarea'),"chat composer")
    composer.focus()
    if (document.activeElement!==composer) throw Error("Chat cannot take focus during browser failure")
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype,"value").set.call(composer,"Draft during browser failure")
    composer.dispatchEvent(new Event("input",{bubbles:true}))
    const beforeRetry=(await visits()).filter(v=>v.url==="${origin}/recovery").length
    retry().click()
    await until(async()=>(await visits()).filter(v=>v.url==="${origin}/recovery").length>beforeRetry,"recovered tab loaded")
    if (composer.value!=="Draft during browser failure") throw Error("Chat draft lost during browser recovery")
    closeActive()
    await until(()=>address()?.value==="${origin}/report?q=1#chart","original tab")
    control("Back").click()
    await until(()=>address().value==="${origin}/first" && !control("Forward").disabled,"back")
    await until(()=>!icon(),"globe on page without an icon")
    control("Forward").click()
    await until(()=>address().value==="${origin}/report?q=1#chart","forward")
    const count=(await visits()).length
    control("Reload").click()
    await until(async()=>(await visits()).length>count,"reload")
    visit("file:///etc/hosts")
    await until(()=>active()?.querySelector('[role="alert"]')?.textContent.includes("HTTP"),"refused file address")
    control("Open in browser").click()
    await until(async()=>new Set((await visits()).filter(v=>v.url==="${origin}/report?q=1#chart").map(v=>v.client)).size===2,"default browser")
    const closed=active().id
    closeActive()
    await until(()=>!document.getElementById(closed) && button("Pane Actions"),"return to the workspace")
    await absent()
    await fetch("/_browser_done",{method:"POST"})
  } catch(error) {
    await fetch("/_browser_done",{method:"POST",body:String(error)})
  }
`

let app
let vite
let timer
try {
  execFileSync("swiftc", [
    "verification/desktop/scripts/browser-window.swift",
    "-o",
    inspector,
  ])
  vite = await createViteServer({
    cacheDir: join(scratch, "vite-cache"),
    define: { "import.meta.env.VITE_NESSA_SAMPLE_WORKSPACE": JSON.stringify("1") },
    server: { host: "127.0.0.1", port: 1420, strictPort: true },
    plugins: [
      {
        name: "native-browser-verification",
        enforce: "pre",
        transform(source, id) {
          if (!id.endsWith("/src/host/window.ts")) return
          const invokePreview = 'return invoke("preview_pane", { key, action })'
          if (!source.includes(invokePreview))
            throw Error("Cannot observe browser creation")
          return source.replace(
            invokePreview,
            'if (action.kind === "show") Object.assign(window, { __verificationBrowserKey: key });\n  ' +
              invokePreview,
          )
        },
        transformIndexHtml(html, context) {
          return context.path === "/desktop.html"
            ? [
                {
                  tag: "script",
                  attrs: { type: "module" },
                  children: driver,
                  injectTo: "body",
                },
              ]
            : html
        },
        configureServer(server) {
          server.middlewares.use(async (request, response, next) => {
            if (
              request.method === "POST" &&
              [
                "/_browser_paint",
                "/_browser_expanded",
                "/_browser_absent",
                "/_browser_failure",
              ].includes(request.url)
            ) {
              try {
                const id = execFileSync(inspector, ["window", String(app.pid)], {
                  encoding: "utf8",
                }).trim()
                const absent = ["/_browser_absent", "/_browser_failure"].includes(
                  request.url,
                )
                const file =
                  request.url === "/_browser_failure" &&
                  process.env.NESSA_BROWSER_FAILURE_SCREENSHOT
                    ? process.env.NESSA_BROWSER_FAILURE_SCREENSHOT
                    : absent
                      ? join(scratch, "absent.png")
                      : request.url === "/_browser_expanded"
                        ? process.env.NESSA_BROWSER_EXPANDED_SCREENSHOT ||
                          join(scratch, "expanded.png")
                        : capture
                execFileSync("screencapture", ["-ox", "-l", id, file])
                execFileSync(inspector, [absent ? "absent" : "paint", file])
                response.end()
              } catch (error) {
                console.error(error.message)
                response.writeHead(500).end()
              }
            } else if (request.url === "/_browser_visits") {
              response.setHeader("Content-Type", "application/json")
              response.end(JSON.stringify(seen))
            } else if (request.url === "/_browser_done" && request.method === "POST") {
              let error = ""
              for await (const bytes of request) error += bytes
              response.end()
              if (error) result.reject(Error(error))
              else result.resolve()
            } else next()
          })
        },
      },
    ],
  })
  await vite.listen()
  app = spawn("target/debug/nessa-app", [], { stdio: "inherit" })
  await Promise.race([
    result.promise,
    once(app, "exit").then(([code]) => {
      throw Error("Desktop exited: " + code)
    }),
    new Promise((_, reject) => {
      timer = setTimeout(
        () => reject(Error("Native browser verification timed out")),
        70000,
      )
    }),
  ])
  const clients = new Set(
    seen.filter((v) => v.url !== origin + "/recovery").map((v) => v.client),
  )
  assert.equal(clients.size, 2)
  for (const client of clients)
    assert(
      seen.some((v) => v.client === client && v.url === origin + "/report?q=1#chart"),
    )
  for (const view of seen) {
    assert.equal(view.marker, marker)
    assert.equal(view.bridge, "undefined")
    assert.equal(view.standalone, true)
  }
  console.log(
    JSON.stringify({
      url: origin + "/report?q=1#chart",
      browsers: [...new Set(seen.map((v) => v.agent))],
      visits: seen.length,
    }),
  )
} finally {
  clearTimeout(timer)
  if (app && app.exitCode === null && app.signalCode === null) {
    const exited = once(app, "exit")
    app.kill()
    await exited
  }
  await vite?.close()
  service.closeAllConnections()
  service.close()
  rmSync(scratch, { recursive: true, force: true })
}
