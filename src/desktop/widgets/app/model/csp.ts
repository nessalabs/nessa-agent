import { field, isObject, type Json, type JsonObject } from "./json-rpc"
import { frameTokenSlot, sandboxMethods } from "./sandbox-methods"

export interface CspSource {
  readonly scheme: "https" | "http" | "wss" | "ws"
  readonly host: string
  readonly port?: number
}

export interface AppliedCsp {
  readonly connect: readonly CspSource[]
  readonly resource: readonly CspSource[]
  readonly baseUri: readonly CspSource[]
}

export const domainsPerList = 32
export const domainLength = 253

const schemes: readonly CspSource["scheme"][] = ["https", "http", "wss", "ws"]
const label = "[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?"
const ipv4 =
  "(?:25[0-5]|2[0-4]\\d|1\\d\\d|[1-9]?\\d)(?:\\.(?:25[0-5]|2[0-4]\\d|1\\d\\d|[1-9]?\\d)){3}"
const domainPattern = new RegExp(
  `^(https|http|wss|ws)://((?:\\*\\.)?${label}(?:\\.${label})*|${ipv4})(?::(\\d{1,5}))?/?$`,
)

export function parseSource(declared: Json | undefined): CspSource | undefined {
  if (typeof declared !== "string" || declared.length > domainLength) return undefined
  const match = domainPattern.exec(declared.toLowerCase())
  const scheme = schemes.find((each) => each === match?.[1])
  const host = match?.[2]
  if (scheme === undefined || host === undefined) return undefined
  const port = match?.[3]
  if (port === undefined) return { scheme, host }
  const number = Number(port)
  if (number < 1 || number > 65535) return undefined
  return { scheme, host, port: number }
}

export function sourceText(source: CspSource): string {
  return `${source.scheme}://${source.host}${source.port === undefined ? "" : `:${source.port}`}`
}

function list(csp: JsonObject | undefined, key: string): readonly CspSource[] {
  const declared = csp ? field(csp, key) : undefined
  if (!Array.isArray(declared)) return []
  const out: CspSource[] = []
  const seen = new Set<string>()
  for (const entry of declared as readonly Json[]) {
    if (out.length === domainsPerList) break
    const source = parseSource(entry)
    if (!source) continue
    const spelled = sourceText(source)
    if (seen.has(spelled)) continue
    seen.add(spelled)
    out.push(source)
  }
  return out
}

export function appliedCsp(ui: Json | undefined): AppliedCsp {
  const csp = isObject(ui) ? field(ui, "csp") : undefined
  const declared = isObject(csp) ? csp : undefined
  return {
    connect: list(declared, "connectDomains"),
    resource: list(declared, "resourceDomains"),
    baseUri: list(declared, "baseUriDomains"),
  }
}

const spell = (sources: readonly CspSource[]) => sources.map(sourceText)

export function cspPolicy(csp: AppliedCsp): string {
  const resource = spell(csp.resource)
  const or = (sources: readonly CspSource[], otherwise: string) =>
    sources.length === 0 ? [otherwise] : spell(sources)
  const directives: [string, readonly string[]][] = [
    ["default-src", ["'none'"]],
    ["script-src", ["'self'", "'unsafe-inline'", ...resource]],
    ["style-src", ["'self'", "'unsafe-inline'", ...resource]],
    ["connect-src", or(csp.connect, "'none'")],
    ["img-src", ["'self'", "data:", ...resource]],
    ["font-src", ["'self'", "data:", ...resource]],
    ["media-src", ["'self'", "data:", ...resource]],
    ["frame-src", ["'none'"]],
    ["object-src", ["'none'"]],
    ["base-uri", or(csp.baseUri, "'self'")],
    ["form-action", ["'none'"]],
  ]
  return directives.map(([name, sources]) => `${name} ${sources.join(" ")}`).join("; ")
}

export function approvedDomains(csp: AppliedCsp): JsonObject {
  const named: [string, readonly CspSource[]][] = [
    ["connectDomains", csp.connect],
    ["resourceDomains", csp.resource],
    ["baseUriDomains", csp.baseUri],
  ]
  return Object.fromEntries(
    named
      .filter(([, sources]) => sources.length > 0)
      .map(([key, sources]) => [key, spell(sources)]),
  )
}

const reporter = `(function () {
  "use strict";
  var token = ${JSON.stringify(frameTokenSlot)};
  var parentWindow = window.parent;
  var post = parentWindow.postMessage.bind(parentWindow);
  // Taken now, before any of the app's scripts can replace them, and called
  // through \`apply\`, never looked up on the event again.
  var apply = Reflect.apply;
  var sourceOf = Object.getOwnPropertyDescriptor(MessageEvent.prototype, "source").get;
  var dataOf = Object.getOwnPropertyDescriptor(MessageEvent.prototype, "data").get;
  var stopImmediately = Event.prototype.stopImmediatePropagation;
  var ownDescriptor = Object.getOwnPropertyDescriptor;
  var hasOwn = Object.prototype.hasOwnProperty;
  // A field of a message, only as the message's own data: never one its
  // prototype chain lends it, nor a getter.
  function own(object, key) {
    var found = ownDescriptor(object, key);
    return found !== undefined && apply(hasOwn, found, ["value"]) ? found.value : undefined;
  }
  var bytes = crypto.getRandomValues(new Uint8Array(16));
  var documentId = "";
  for (var i = 0; i < bytes.length; i++) documentId += (bytes[i] + 256).toString(16).slice(1);
  function here(check) {
    post({ jsonrpc: "2.0", method: ${JSON.stringify(sandboxMethods.appCheck)}, params: { token: token, document: documentId, check: check } }, "*");
  }
  window.addEventListener("securitypolicyviolation", function (event) {
    var origin;
    try { origin = new URL(event.blockedURI).origin; } catch (error) { origin = undefined; }
    post({ jsonrpc: "2.0", method: ${JSON.stringify(sandboxMethods.cspViolation)}, params: origin && origin !== "null" ? { origin: origin } : {} }, "*");
  }, true);
  window.addEventListener("message", function (event) {
    // Only a message the browser delivered (an event the app dispatches
    // itself is not trusted, and \`isTrusted\` is the event's own, past
    // the app's reach), from the proxy.
    if (event.isTrusted !== true || apply(sourceOf, event, []) !== parentWindow) return;
    var data = apply(dataOf, event, []);
    if (data === null || typeof data !== "object" || own(data, "method") !== ${JSON.stringify(sandboxMethods.appCheck)}) return;
    apply(stopImmediately, event, []);
    var params = own(data, "params");
    here(params !== null && typeof params === "object" ? own(params, "check") : undefined);
  }, true);
  window.addEventListener("click", function (event) {
    if (event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    var path = event.composedPath();
    var link = null;
    for (var at = 0; at < path.length && link === null; at++) {
      var node = path[at];
      if (node && (node.localName === "a" || node.localName === "area") && typeof node.getAttribute === "function") link = node;
    }
    if (link === null) return;
    var target = link.getAttribute("target");
    if ((target !== null && target !== "" && target.toLowerCase() !== "_self") || link.hasAttribute("download")) return;
    var href = link.getAttribute("href");
    if (href === null) href = link.getAttributeNS("http://www.w3.org/1999/xlink", "href");
    if (href === null || href.indexOf("#") === -1) return;
    var to, base;
    try { to = new URL(href, document.baseURI); base = new URL(document.baseURI); } catch (error) { return; }
    var fragment = to.hash;
    to.hash = "";
    base.hash = "";
    if (to.href !== base.href) return;
    event.preventDefault();
    location.hash = fragment;
  }, false);
  window.addEventListener("pagehide", function () {
    post({ jsonrpc: "2.0", method: ${JSON.stringify(sandboxMethods.appLeft)}, params: { token: token } }, "*");
  }, true);
  here();
})();`

export function appDocument(html: string, csp: AppliedCsp): string {
  return (
    `<!doctype html><meta http-equiv="Content-Security-Policy" content="${cspPolicy(csp)}">` +
    `<script>${reporter}</script>` +
    html
  )
}
