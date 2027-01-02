import AppKit
import ApplicationServices

struct Seen: Hashable {
  let id: Int
  let owner: String
  let pid: Int
  let name: String
  let layer: Int
  let x: Int
  let y: Int
  let width: Int
  let height: Int
}

func now() -> Int { Int(Date().timeIntervalSince1970 * 1000) }

func say(_ value: [String: Any]) {
  let data = try! JSONSerialization.data(withJSONObject: value, options: [.sortedKeys])
  print(String(decoding: data, as: UTF8.self))
  fflush(stdout)
}

func onScreen() -> [Seen] {
  let options: CGWindowListOption = [.optionOnScreenOnly, .excludeDesktopElements]
  let list = CGWindowListCopyWindowInfo(options, kCGNullWindowID) as? [[String: Any]] ?? []
  return list.compactMap { window in
    guard let id = window[kCGWindowNumber as String] as? Int,
      (window[kCGWindowAlpha as String] as? Double ?? 1) > 0,
      let bounds = window[kCGWindowBounds as String] as? [String: Double]
    else { return nil }
    return Seen(
      id: id,
      owner: window[kCGWindowOwnerName as String] as? String ?? "",
      pid: window[kCGWindowOwnerPID as String] as? Int ?? 0,
      name: window[kCGWindowName as String] as? String ?? "",
      layer: window[kCGWindowLayer as String] as? Int ?? 0,
      x: Int(bounds["X"] ?? 0), y: Int(bounds["Y"] ?? 0),
      width: Int(bounds["Width"] ?? 0), height: Int(bounds["Height"] ?? 0))
  }
}

func record(_ event: String, _ window: Seen) {
  say([
    "at": now(), "event": event, "id": window.id, "owner": window.owner, "pid": window.pid,
    "name": window.name, "layer": window.layer, "x": window.x, "y": window.y,
    "width": window.width, "height": window.height,
  ])
}

func watch(everyMs: Int) -> Never {
  var before: [Int: Seen] = [:]
  while true {
    var current: [Int: Seen] = [:]
    for window in onScreen() {
      current[window.id] = window
      if let old = before[window.id] {
        if old != window { record("moved", window) }
      } else {
        record("shown", window)
      }
    }
    for (id, window) in before where current[id] == nil { record("gone", window) }
    before = current
    usleep(useconds_t(everyMs * 1000))
  }
}

func attribute(_ element: AXUIElement, _ name: String) -> AnyObject? {
  var value: AnyObject?
  return AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success ? value : nil
}

func words(_ element: AXUIElement) -> String {
  for name in [kAXTitleAttribute, kAXDescriptionAttribute, kAXValueAttribute, kAXHelpAttribute] {
    if let text = attribute(element, name as String) as? String, !text.isEmpty { return text }
  }
  return ""
}

func walk(_ element: AXUIElement, depth: Int = 0, _ visit: (AXUIElement, Int) -> Bool) -> Bool {
  if depth > 60 { return true }
  if !visit(element, depth) { return false }
  var children = attribute(element, kAXChildrenAttribute as String) as? [AXUIElement] ?? []
  if depth == 0, let extras = attribute(element, kAXExtrasMenuBarAttribute as String) {
    children.append(extras as! AXUIElement)
  }
  for child in children where !walk(child, depth: depth + 1, visit) { return false }
  return true
}

func elements(of pid: pid_t) -> AXUIElement {
  let app = AXUIElementCreateApplication(pid)
  AXUIElementSetMessagingTimeout(app, 5)
  return app
}

func answers(_ app: AXUIElement) -> Bool { attribute(app, kAXRoleAttribute as String) != nil }

func read(_ pid: pid_t) {
  let app = elements(of: pid)
  guard answers(app) else { exit(1) }
  _ = walk(app) { element, depth in
    let text = words(element)
    if !text.isEmpty || depth < 3 {
      let place = frame(of: element) ?? .zero
      say([
        "depth": depth, "role": attribute(element, kAXRoleAttribute as String) as? String ?? "", "text": text,
        "x": Int(place.midX), "y": Int(place.midY),
      ])
    }
    return true
  }
  guard answers(app) else { exit(1) }
}

func find(_ pid: pid_t, _ role: String, _ wanted: String) -> AXUIElement? {
  var found: AXUIElement?
  _ = walk(elements(of: pid)) { element, _ in
    if attribute(element, kAXRoleAttribute as String) as? String == role, words(element) == wanted {
      found = element
      return false
    }
    return true
  }
  return found
}

func frame(of element: AXUIElement) -> CGRect? {
  guard let place = attribute(element, kAXPositionAttribute as String),
    let size = attribute(element, kAXSizeAttribute as String)
  else { return nil }
  var origin = CGPoint.zero
  var extent = CGSize.zero
  AXValueGetValue(place as! AXValue, .cgPoint, &origin)
  AXValueGetValue(size as! AXValue, .cgSize, &extent)
  return CGRect(origin: origin, size: extent)
}

func click(_ point: CGPoint) {
  for type in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] {
    CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: point, mouseButton: .left)?
      .post(tap: .cghidEventTap)
    usleep(60_000)
  }
}

func sweep(_ pid: pid_t, by distance: Double, overMs: Double) -> Bool {
  guard
    let window = (attribute(elements(of: pid), kAXWindowsAttribute as String) as? [AXUIElement])?.first,
    let place = attribute(window, kAXPositionAttribute as String)
  else { return false }
  var start = CGPoint.zero
  AXValueGetValue(place as! AXValue, .cgPoint, &start)
  let began = Date()
  while true {
    let part = min(1, Date().timeIntervalSince(began) * 1000 / overMs)
    var next = CGPoint(x: start.x + distance * sin(part * .pi * 2), y: start.y)
    AXUIElementSetAttributeValue(window, kAXPositionAttribute as CFString, AXValueCreate(.cgPoint, &next)!)
    if part == 1 { return true }
    usleep(12_000)
  }
}

let arguments = CommandLine.arguments
func number(_ index: Int) -> Int {
  guard arguments.count > index, let value = Int(arguments[index]) else {
    fputs("expected a number\n", stderr)
    exit(2)
  }
  return value
}

switch arguments.count > 1 ? arguments[1] : "" {
case "watch": watch(everyMs: number(2))
case "trusted": say(["accessibility": AXIsProcessTrusted(), "screen": CGPreflightScreenCaptureAccess()])
case "read": read(pid_t(number(2)))
case "press":
  guard let target = find(pid_t(number(2)), arguments[3], arguments[4]) else { exit(1) }
  exit(AXUIElementPerformAction(target, kAXPressAction as CFString) == .success ? 0 : 1)
case "front": print(NSWorkspace.shared.frontmostApplication?.processIdentifier ?? 0)
case "click": click(CGPoint(x: number(2), y: number(3)))
case "sweep": exit(sweep(pid_t(number(2)), by: Double(number(3)), overMs: Double(number(4))) ? 0 : 1)
default:
  fputs("hands watch <ms> | trusted | read <pid> | front | press <pid> <role> <words> | click <x> <y> | sweep <pid> <points> <ms>\n", stderr)
  exit(2)
}
