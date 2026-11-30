// Inspect only the fixture app's window. A loaded WKWebView can still be hidden
// behind the desktop or positioned outside the slot reserved for it.
import AppKit
import CoreGraphics

let args = CommandLine.arguments
if args[1] == "window" {
    let pid = Int(args[2])!
    let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]]
    guard let window = windows?.first(where: {
        $0[kCGWindowOwnerPID as String] as? Int == pid &&
        $0[kCGWindowLayer as String] as? Int == 0
    }), let id = window[kCGWindowNumber as String] as? Int else { exit(1) }
    print(id)
} else {
    guard let data = try? Data(contentsOf: URL(fileURLWithPath: args[2])),
          let image = NSBitmapImageRep(data: data) else { exit(1) }
    var painted = 0
    for x in stride(from: 0, to: image.pixelsWide, by: 8) {
        for y in stride(from: 0, to: image.pixelsHigh, by: 8) {
            guard let color = image.colorAt(x: x, y: y)?.usingColorSpace(.sRGB) else { continue }
            if abs(color.redComponent - 0.91) < 0.055 &&
               abs(color.greenComponent - 0.96) < 0.055 &&
               abs(color.blueComponent - 0.82) < 0.055 { painted += 1 }
        }
    }
    let area = painted * 64
    let windowArea = image.pixelsWide * image.pixelsHigh
    guard args[1] == "absent" ? area < windowArea / 200 : area > windowArea / 12 else { exit(1) }
}
