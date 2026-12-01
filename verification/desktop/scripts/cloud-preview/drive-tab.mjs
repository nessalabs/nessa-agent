export async function runCloudCheck({
  base,
  conversationId,
  dependencies,
  store,
  loadWorkspace,
  openSession,
}) {
  const config = await (await fetch(base + "/connection")).json()
  await fetch(base + "/step", { method: "POST", body: "adding gateway" })
  const remote = await dependencies.gatewayRegistry.add({
    label: "Boat preview",
    url: config.url,
    credential: config.auth.credential,
  })
  const { qualifyEntityId } = await import("/src/desktop/workspace/model/gateway-id")
  const id = qualifyEntityId(remote.gatewayId, conversationId)
  await fetch(base + "/step", { method: "POST", body: "opening conversation" })
  const { selectFocusedSessionId } =
    await import("/src/desktop/workspace/adapters/store/selectors")
  for (let i = 0; i < 4; i++) {
    await store.dispatch(loadWorkspace())
    await store.dispatch(openSession({ sessionId: id }))
    if (selectFocusedSessionId(store.getState()) === id) break
    await new Promise((resolve) => setTimeout(resolve, 200))
  }
  if (selectFocusedSessionId(store.getState()) !== id) {
    const w = store.getState().workspace
    const mapped = await dependencies.workspace.index()
    throw Error(
      "Remote conversation missing; sessions=" +
        JSON.stringify(mapped.sessions.map((s) => s.id)) +
        " held=" +
        Object.keys(w.sessions) +
        " expected=" +
        id +
        " status=" +
        JSON.stringify(dependencies.gatewayRegistry.list().map((g) => g.status)),
    )
  }

  const { openBrowserTab } =
    await import("/src/desktop/workspace/adapters/store/pane-commands")
  await store.dispatch(openBrowserTab(id))
  const region = () =>
    document.querySelector("#workspace-panel .workspace-browser:not([hidden])")
  const until = async (fn) => {
    for (let i = 0; i < 300; i++) {
      const v = fn()
      if (v) return v
      await new Promise((r) => setTimeout(r, 100))
    }
    throw Error("Tab did not become ready: " + (region()?.innerText || "missing"))
  }
  const address = await until(() => region()?.querySelector('[aria-label="Web address"]'))
  document
    .querySelector(
      '[role="dialog"]:has([data-vault-dialog]) [data-slot="dialog-close-button"]',
    )
    ?.click()
  await fetch(base + "/step", { method: "POST", body: "entering remote address" })
  const enter = (address) => {
    address.focus()
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(
      address,
      "http://localhost:38163/report?q=1#chart",
    )
    address.dispatchEvent(new Event("input", { bubbles: true }))
    address.form.requestSubmit()
  }
  enter(address)
  await until(
    () =>
      address.value.startsWith("http://127.0.0.1:") &&
      !region().querySelector('[aria-label="Open in browser"]').disabled,
  )
  const first = address.value
  await store.dispatch(openBrowserTab(id))
  const second = await until(() => {
    const a = region()?.querySelector('[aria-label="Web address"]')
    return a && a !== address && a
  })
  enter(second)
  await until(
    () =>
      second.value === first &&
      !region().querySelector('[aria-label="Open in browser"]').disabled,
  )
  await fetch(base + "/step", {
    method: "POST",
    body: "both tabs share the forwarded URL",
  })
  const closeTab = () =>
    document
      .querySelector('#workspace-panel [role="tab"][aria-selected="true"]')
      .parentElement.querySelector('[data-slot="chat-tab-close"]')
      .click()
  closeTab()
  await until(() => region()?.contains(address))
  // The other tab's reference still serves this address. Only the final close releases it.
  if (!(await fetch(base + "/shared", { method: "POST", body: first })).ok)
    throw Error("Shared port closed early")
  closeTab()
  await until(() => !region())
  if (!(await fetch(base + "/released", { method: "POST", body: first })).ok)
    throw Error("Closed tab retained its listener")
  await store.dispatch(openBrowserTab(id))
  await fetch(base + "/step", {
    method: "POST",
    body: "closed the last tab and released its listener",
  })
  const reopened = await until(() =>
    region()?.querySelector('[aria-label="Web address"]'),
  )
  enter(reopened)
  await until(
    () =>
      reopened.value.startsWith("http://127.0.0.1:") &&
      !region().querySelector('[aria-label="Open in browser"]').disabled,
  )
  await fetch(base + "/step", { method: "POST", body: "replacement tab loaded" })
  const result = await fetch(base + "/forward", { method: "POST", body: reopened.value })
  if (!result.ok) throw Error(await result.text())
  region().querySelector('[aria-label="Open in browser"]').click()
}
