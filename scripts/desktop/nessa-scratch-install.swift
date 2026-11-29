import AppKit
import ApplicationServices
import Darwin

enum CheckFailure: Error, CustomStringConvertible {
    case deadline(String)
    case press(String, AXError)
    case access
    case arguments

    var description: String {
        switch self {
        case .deadline(let phase): "Deadline exceeded: \(phase)"
        case .press(let title, let error): "AXPress failed for \(title): \(error.rawValue)"
        case .access: "Accessibility permission is unavailable; none was requested"
        case .arguments: "Expected probe, button or press <bundle> <button>, text <bundle> <phrase>, or exited <bundle>"
        }
    }
}

func until<T>(_ phase: String, seconds: Double = 120, _ sample: () throws -> T?) throws -> T {
    let deadline = ProcessInfo.processInfo.systemUptime + seconds
    repeat {
        if let value = try sample() { return value }
        Thread.sleep(forTimeInterval: 0.25)
    } while ProcessInfo.processInfo.systemUptime < deadline
    throw CheckFailure.deadline(phase)
}

func running(_ bundle: URL) -> NSRunningApplication? {
    NSRunningApplication.runningApplications(withBundleIdentifier: "so.nessa.app").first {
        !$0.isTerminated && $0.bundleURL?.resolvingSymlinksInPath().path == bundle.path
    }
}

func value(_ element: AXUIElement, _ attribute: String) -> CFTypeRef? {
    var result: CFTypeRef?
    guard AXUIElementCopyAttributeValue(element, attribute as CFString, &result) == .success else {
        return nil
    }
    return result
}

func find(_ bundle: URL, label: String, button: Bool) -> AXUIElement? {
    guard let app = running(bundle) else { return nil }
    let root = AXUIElementCreateApplication(app.processIdentifier)
    AXUIElementSetMessagingTimeout(root, 0.2)
    var pending = value(root, kAXWindowsAttribute) as? [AXUIElement] ?? []
    var visited = Set<AXUIElement>()
    while let item = pending.popLast(), visited.count < 512 {
        guard visited.insert(item).inserted else { continue }
        let matchesRole = !button || (value(item, kAXRoleAttribute) as? String) == kAXButtonRole
        if matchesRole && [kAXTitleAttribute, kAXDescriptionAttribute, kAXValueAttribute].contains(where: {
            (value(item, $0) as? String).map { button ? $0 == label : $0.contains(label) } ?? false
        }) {
            return item
        }
        pending.append(contentsOf: (value(item, kAXChildrenAttribute) as? [AXUIElement]) ?? [])
    }
    return nil
}

do {
    let trusted = AXIsProcessTrusted()
    guard trusted else { throw CheckFailure.access }
    let args = Array(CommandLine.arguments.dropFirst())
    if args == ["probe"] {
        print("accessibility_trusted=true event_post_access=\(CGPreflightPostEventAccess()) screen_capture_access=\(CGPreflightScreenCaptureAccess())")
    } else if args.count == 2 && args[0] == "exited" {
        let bundle = URL(fileURLWithPath: args[1]).resolvingSymlinksInPath()
        _ = try until("app exit", seconds: 20) { running(bundle) == nil ? true : nil }
        print("exit_confirmed=true")
    } else if args.count == 3 && ["button", "press", "text"].contains(args[0]) {
        let bundle = URL(fileURLWithPath: args[1]).resolvingSymlinksInPath()
        let button = args[0] != "text"
        let label = args[2]
        let element = try until(args[0] + ": " + label) {
            guard let element = find(bundle, label: label, button: button) else { return nil as AXUIElement? }
            if button && (value(element, kAXEnabledAttribute) as? Bool) == false { return nil }
            return element
        }
        if args[0] == "press" {
            let result = AXUIElementPerformAction(element, kAXPressAction as CFString)
            guard result == .success else { throw CheckFailure.press(label, result) }
        }
        print("\(args[0])_confirmed=\(label)")
    } else {
        throw CheckFailure.arguments
    }
} catch {
    print("::error::\(error)")
    exit(EXIT_FAILURE)
}
