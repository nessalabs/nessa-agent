export const sampleSlotPageHtml = `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>Atlas</title>
<style>
  :root { background: var(--color-background-primary, Canvas); }
  body { margin: 0; padding: 12px 14px; font: 13px/1.45 var(--font-sans, system-ui, sans-serif);
    color: var(--color-text-primary, CanvasText); }
  .row { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .key { font-family: var(--font-mono, ui-monospace, monospace); font-size: 12px;
    color: var(--color-text-secondary, GrayText); }
  .state { margin-left: auto; font-size: 12px; color: var(--color-text-secondary, GrayText); }
  dl { display: grid; grid-template-columns: max-content 1fr; gap: 4px 14px; margin: 10px 0 0; }
  dt { color: var(--color-text-secondary, GrayText); }
  dd { margin: 0; }
  button { margin-top: 10px; font: inherit; font-size: 12px; padding: 3px 9px; border-radius: 999px;
    border: 1px solid var(--color-border-primary, GrayText); background: transparent; color: inherit;
    cursor: pointer; }
  button[aria-pressed="true"] { background: var(--color-background-secondary, Canvas); }
</style>
</head>
<body data-slot-state="loading">
<div class="row"><strong>Atlas</strong><span class="key" id="key"></span><span class="state" id="state"></span></div>
<dl>
  <dt>Sprint</dt><dd id="sprint"></dd>
  <dt>Due</dt><dd id="due"></dd>
</dl>
<button type="button" id="react" aria-pressed="false">+1 <span id="count"></span></button>
<script>
(function () {
  var parentWindow = window.parent;
  var next = 1;
  var waiting = {};
  var body = document.body;
  var count = 0;
  var mine = false;
  function post(message) { parentWindow.postMessage(message, "*"); }
  function ask(method, params) {
    var id = next++;
    post({ jsonrpc: "2.0", id: id, method: method, params: params });
    return new Promise(function (resolve) { waiting[id] = resolve; });
  }
  function tell(method, params) { post({ jsonrpc: "2.0", method: method, params: params }); }
  function show(id, text) { document.getElementById(id).textContent = text; }
  function dress(context) {
    if (!context) return;
    var root = document.documentElement;
    var variables = (context.styles && context.styles.variables) || {};
    for (var name in variables) root.style.setProperty(name, variables[name]);
    if (context.theme) root.style.colorScheme = context.theme;
  }
  function paint() {
    show("count", String(count));
    document.getElementById("react").setAttribute("aria-pressed", String(mine));
  }
  window.addEventListener("message", function (event) {
    if (event.source !== parentWindow) return;
    var message = event.data;
    if (!message || message.jsonrpc !== "2.0") return;
    if (message.id !== undefined && !message.method) {
      var resolve = waiting[message.id];
      delete waiting[message.id];
      if (resolve) resolve(message);
      return;
    }
    if (message.method === "ui/notifications/host-context-changed") {
      dress(message.params);
      return;
    }
    if (message.method === "ui/notifications/tool-input") {
      var input = message.params.arguments || {};
      show("key", input.key || "");
      show("state", input.state || "");
      show("sprint", input.sprint || "");
      show("due", input.due || "");
      count = input.reactions || 0;
      paint();
      body.setAttribute("data-slot-state", "shown");
    }
  });
  function reportSize() {
    tell("ui/notifications/size-changed", {
      width: Math.ceil(body.getBoundingClientRect().width),
      height: Math.ceil(body.getBoundingClientRect().height)
    });
  }
  ask("ui/initialize", {
    appInfo: { name: "Atlas", version: "1.0.0" },
    appCapabilities: { availableDisplayModes: ["inline"] },
    protocolVersion: "2026-01-26"
  }).then(function (answer) {
    if (answer.error) { body.setAttribute("data-slot-state", "refused"); return; }
    dress(answer.result.hostContext);
    tell("ui/notifications/initialized", {});
    reportSize();
    new ResizeObserver(reportSize).observe(body);
  });
  document.getElementById("react").addEventListener("click", function () {
    var on = !mine;
    ask("tools/call", { name: "provider_react", arguments: { target: { kind: "issue" }, reaction: "+1", on: on } })
      .then(function (answer) {
        if (answer.error || (answer.result && answer.result.isError)) return;
        mine = on;
        count += on ? 1 : -1;
        paint();
      });
  });
})();
</script>
</body>
</html>`
