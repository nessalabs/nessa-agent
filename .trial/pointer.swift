import AppKit
import WebKit
setvbuf(stdout, nil, _IONBF, 0)
let app = NSApplication.shared
app.setActivationPolicy(.regular)
let V = ProcessInfo.processInfo.operatingSystemVersionString
print("macOS", V, "WebKit", Bundle(for: WKWebView.self).infoDictionary?["CFBundleVersion"] ?? "?")
let known: [(String, NSCursor)] = [("arrow", .arrow), ("hand", .pointingHand), ("text", .iBeam), ("resize", .resizeLeftRight), ("cross", .crosshair), ("grab", .openHand)]
func name(_ c: NSCursor?) -> String {
  guard let c else { return "nil" }
  for (n, k) in known where k === c || k == c { return n }
  for (n, k) in known where k.hotSpot == c.hotSpot && k.image.size == c.image.size && k.image.tiffRepresentation == c.image.tiffRepresentation { return n }
  return "other(\(c.hotSpot),\(c.image.size))"
}
func rectCursor() -> String {
  let s = NSSelectorFromString("_cursorRectCursor")
  guard app.responds(to: s) else { return "n/a" }
  return app.perform(s).map { name($0.takeUnretainedValue() as? NSCursor) } ?? "none"
}
let window = NSWindow(contentRect: NSRect(x: 80, y: 80, width: 800, height: 560), styleMask: [.titled, .closable, .resizable, .fullSizeContentView], backing: .buffered, defer: false)
let content = NSView(frame: window.contentView!.bounds)
window.contentView = content
@MainActor func rest(_ s: Double) async { try? await Task.sleep(nanoseconds: UInt64(s * 1e9)) }
@MainActor func view(_ rect: NSRect, _ html: String) -> WKWebView {
  let v = WKWebView(frame: rect, configuration: WKWebViewConfiguration())
  content.addSubview(v)
  v.loadHTMLString(html, baseURL: nil)
  return v
}
let page = "<body style='margin:0;font:20px Arial'><style>div,a,input{position:absolute;left:0;width:500px;height:60px;display:block}a:hover{text-decoration:underline;color:red}</style><div style='top:0'></div><a href='https://example.com' style='top:80px'>a link a link a link a link a link a link a link</a><div style='top:160px'>some text some text some text some text some</div><div style='top:240px;cursor:col-resize'></div><div style='top:320px;cursor:grab'></div></body>"
let rows: [(String, CGFloat)] = [("hand", 90), ("text", 172), ("resize", 270), ("grab", 350), ("arrow", 30)]
let shellStill = "<body style='background:#111;color:#fff'>shell<script>window.n=0;onmousemove=()=>n++</script></body>"
let shellBusy = "<body style='background:#111;color:#fff'><p id=p>shell</p><script>window.n=0;onmousemove=()=>n++;let k=0;setInterval(()=>{p.textContent='shell '+k++;p.style.paddingTop=(k%20)+'px'},50)</script></body>"
@MainActor func move(_ x: CGFloat, _ yDown: CGFloat) {
  let inWindow = NSPoint(x: x, y: content.bounds.height - yDown)
  let p = window.convertPoint(toScreen: inWindow)
  let top = NSScreen.screens[0].frame.height
  CGEvent(mouseEventSource: nil, mouseType: .mouseMoved, mouseCursorPosition: CGPoint(x: p.x, y: top - p.y), mouseButton: .left)?.post(tap: .cghidEventTap)
}
@MainActor func scenario(_ label: String, shell: String?, _ prepare: (WKWebView?) -> Void = { _ in }) async {
  content.subviews.forEach { $0.removeFromSuperview() }
  let under = shell.map { view(content.bounds, $0) }
  let over = view(NSRect(x: 200, y: 0, width: 600, height: 500), page)
  prepare(under)
  await rest(2)
  app.activate(ignoringOtherApps: true); window.makeKeyAndOrderFront(nil)
  move(60, 300); await rest(0.3); move(70, 300); await rest(0.3)
  let off = 560.0 - 500.0
  var said: [String] = []
  for (want, y) in rows {
    for s in 0..<12 { move(210 + CGFloat(s) * 4, off + y); await rest(0.03) }
    var seen: [String: Int] = [:]
    for _ in 0..<20 { await rest(0.03); seen["\(name(NSCursor.current))/\(name(NSCursor.currentSystem))", default: 0] += 1 }
    said.append("\(want)=\(seen.sorted { $0.value > $1.value }.map { "\($0.key)x\($0.value)" }.joined(separator: ","))")
  }
  let n = under == nil ? "-" : "\((try? await under!.evaluateJavaScript("n")) ?? "?")"
  let hover = (try? await over.evaluateJavaScript("document.querySelectorAll(':hover').length")) ?? "?"
  print("\(label): key \(window.isKeyWindow) rectCursor \(rectCursor()) shellMoves \(n) pageHover \(hover)\n   ", said.joined(separator: "  "))
}
Task { @MainActor in
  await scenario("page alone", shell: nil)
  await scenario("still shell", shell: shellStill)
  await scenario("busy shell", shell: shellBusy)
  await scenario("busy shell, first responder", shell: shellBusy) { v in window.makeFirstResponder(v) }
  await scenario("busy shell, clear background", shell: shellBusy) { v in v?.setValue(false, forKey: "drawsBackground") }
  exit(0)
}
app.run()
