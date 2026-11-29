import AppKit
import ApplicationServices
import Darwin
import Foundation

func ax(_ element: AXUIElement, _ attribute: String) -> CFTypeRef? {
    var value: CFTypeRef?
    return AXUIElementCopyAttributeValue(element, attribute as CFString, &value) == .success ? value : nil
}

func find(_ root: AXUIElement, label: String, role: String) -> AXUIElement? {
    var pending = ax(root, kAXWindowsAttribute) as? [AXUIElement] ?? []
    var visited = Set<AXUIElement>()
    while let element = pending.popLast(), visited.count < 180 {
        guard visited.insert(element).inserted else { continue }
        if (ax(element, kAXRoleAttribute) as? String) == role,
           [kAXTitleAttribute, kAXDescriptionAttribute, kAXValueAttribute].contains(where: {
               (ax(element, $0) as? String) == label
           }) {
            return element
        }
        pending.append(contentsOf: (ax(element, kAXChildrenAttribute) as? [AXUIElement]) ?? [])
    }
    return nil
}

func app(_ bundle: URL) -> NSRunningApplication? {
    NSRunningApplication.runningApplications(withBundleIdentifier: "so.nessa.app").first {
        !$0.isTerminated && $0.bundleURL?.resolvingSymlinksInPath().path == bundle.path
    }
}

func windowShowing(_ pid: pid_t) -> Bool {
    guard let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements],
                                                   kCGNullWindowID) as? [[String: Any]] else {
        return false
    }
    return windows.contains {
        ($0[kCGWindowOwnerPID as String] as? Int32) == pid
    }
}

func epochMillis() -> Int64 { Int64(Date().timeIntervalSince1970 * 1000) }

let args = Array(CommandLine.arguments.dropFirst())
guard AXIsProcessTrusted(), CGPreflightScreenCaptureAccess() else {
    print("aqua_observer_capability=unavailable")
    exit(1)
}
if args == ["probe"] {
    print("aqua_observer_capability=present")
    exit(0)
}
guard args.count == 2 && ["window", "picker"].contains(args[0]) else { exit(2) }
let bundle = URL(fileURLWithPath: args[1]).resolvingSymlinksInPath()
let mode = args[0]
let deadline = ProcessInfo.processInfo.systemUptime + (mode == "window" ? 115 : 22)
var firstWindow: Int64?
var pressedAt: Int64?
while ProcessInfo.processInfo.systemUptime < deadline {
    if let running = app(bundle), windowShowing(running.processIdentifier) {
        let root = AXUIElementCreateApplication(running.processIdentifier)
        AXUIElementSetMessagingTimeout(root, 0.15)
        let windows = ax(root, kAXWindowsAttribute) as? [AXUIElement] ?? []
        let setupPresent = windows.contains { (ax($0, kAXTitleAttribute) as? String) == "Welcome to Nessa" }
        if setupPresent && firstWindow == nil { firstWindow = epochMillis() }
        if mode == "window", let firstWindow,
           let button = find(root, label: "Get started", role: kAXButtonRole),
           (ax(button, kAXEnabledAttribute) as? Bool) == true {
            print("aqua_window_epoch_ms=\(firstWindow) aqua_welcome_epoch_ms=\(epochMillis())")
            exit(0)
        }
        if mode == "picker" {
            if let pressedAt,
               find(root, label: "Choose an agent", role: "AXHeading") != nil {
                print("aqua_picker_after_press_ms=\(epochMillis() - pressedAt)")
                exit(0)
            }
            if pressedAt == nil,
               let button = find(root, label: "Get started", role: kAXButtonRole),
               (ax(button, kAXEnabledAttribute) as? Bool) == true {
                let status = AXUIElementPerformAction(button, kAXPressAction as CFString)
                guard status == .success else {
                    print("aqua_get_started_press_error=\(status.rawValue)")
                    exit(1)
                }
                pressedAt = epochMillis()
            }
        }
    }
    Thread.sleep(forTimeInterval: 0.12)
}
if mode == "window", let firstWindow { print("aqua_window_epoch_ms=\(firstWindow)") }
print("aqua_\(mode)_observation=deadline")
exit(1)
