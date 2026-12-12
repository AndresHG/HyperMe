// Issue 848 (spec 671, layer 2): what scripts/rig-app-start.sh reads from the window server.
// Reads only; posts nothing.
//
//   swift scripts/rig-windows.swift list
//       One line per window, tab-separated: number, owner pid, owner name, layer, on screen (1 or
//       0), x, y, width, height (points), name. A window's name is visible only to a process
//       allowed to record the screen: on a hosted runner the job's shell is (the image grants
//       bash), so the names of the app's windows are read.
//   swift scripts/rig-windows.swift colours FILE.png [SKIP_TOP]
//       The number of distinct colours in the image, below its top SKIP_TOP points (a window's
//       title bar; the image's own scale is read from its width against the window's, so give
//       points): a window whose page never drew is one or two flat colours there.
//   swift scripts/rig-windows.swift compare CAPTURE.png APPROVED.png
//       One line for scripts/rig-live-lib.sh's look_verdict (spec 671 AC-31): `diff N TOTAL`, the
//       pixels whose red, green, blue or alpha differ by more than 24 of 255, of all; `size WxH
//       WxH` when the two differ in size; `no-capture` or `no-approved` when one cannot be read.
import CoreGraphics
import Foundation
import ImageIO

func list() {
    let options: CGWindowListOption = [.optionAll]
    guard let windows = CGWindowListCopyWindowInfo(options, kCGNullWindowID) as? [[String: Any]] else {
        FileHandle.standardError.write("the window server gave no list\n".data(using: .utf8)!)
        exit(1)
    }
    for window in windows {
        let number = window[kCGWindowNumber as String] as? Int ?? -1
        let pid = window[kCGWindowOwnerPID as String] as? Int ?? -1
        let owner = (window[kCGWindowOwnerName as String] as? String ?? "").replacingOccurrences(of: "\t", with: " ")
        let layer = window[kCGWindowLayer as String] as? Int ?? 0
        let onScreen = (window[kCGWindowIsOnscreen as String] as? Bool ?? false) ? 1 : 0
        let name = (window[kCGWindowName as String] as? String ?? "").replacingOccurrences(of: "\t", with: " ")
        var x = 0, y = 0, w = 0, h = 0
        if let bounds = window[kCGWindowBounds as String] as? [String: Any],
           let rect = CGRect(dictionaryRepresentation: bounds as CFDictionary) {
            x = Int(rect.origin.x)
            y = Int(rect.origin.y)
            w = Int(rect.width)
            h = Int(rect.height)
        }
        print([String(number), String(pid), owner, String(layer), String(onScreen), String(x), String(y), String(w), String(h), name].joined(separator: "\t"))
    }
}

/// The image's pixels as RGBA bytes, with its width and height; nil if it cannot be read.
func rgba(_ path: String) -> (pixels: [UInt8], width: Int, height: Int)? {
    guard let source = CGImageSourceCreateWithURL(URL(fileURLWithPath: path) as CFURL, nil),
          let image = CGImageSourceCreateImageAtIndex(source, 0, nil) else {
        return nil
    }
    let width = image.width, height = image.height
    var pixels = [UInt8](repeating: 0, count: width * height * 4)
    guard let context = CGContext(data: &pixels, width: width, height: height, bitsPerComponent: 8,
                                  bytesPerRow: width * 4, space: CGColorSpaceCreateDeviceRGB(),
                                  bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else {
        return nil
    }
    context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
    return (pixels, width, height)
}

func compare(_ capture: String, _ approved: String) {
    guard let a = rgba(capture) else { print("no-capture"); return }
    guard let b = rgba(approved) else { print("no-approved"); return }
    guard a.width == b.width, a.height == b.height else {
        print("size \(a.width)x\(a.height) \(b.width)x\(b.height)")
        return
    }
    var differing = 0
    var i = 0
    while i < a.pixels.count {
        for c in 0..<4 where abs(Int(a.pixels[i + c]) - Int(b.pixels[i + c])) > 24 {
            differing += 1
            break
        }
        i += 4
    }
    print("diff \(differing) \(a.width * a.height)")
}

func colours(_ path: String, skipTop: Int) {
    guard let (pixels, width, height) = rgba(path) else {
        FileHandle.standardError.write("cannot read \(path)\n".data(using: .utf8)!)
        exit(1)
    }
    // A capture of a 640-point window is 640 or 1280 pixels wide: its scale in pixels per point.
    let scale = max(1, width / 640)
    var seen = Set<UInt32>()
    var i = min(skipTop * scale, height) * width * 4
    while i < pixels.count {
        seen.insert(UInt32(pixels[i]) << 16 | UInt32(pixels[i + 1]) << 8 | UInt32(pixels[i + 2]))
        i += 4
    }
    print(seen.count)
}

let arguments = CommandLine.arguments
switch arguments.count > 1 ? arguments[1] : "" {
case "list": list()
case "colours" where arguments.count == 3: colours(arguments[2], skipTop: 0)
case "colours" where arguments.count == 4: colours(arguments[2], skipTop: Int(arguments[3]) ?? 0)
case "compare" where arguments.count == 4: compare(arguments[2], arguments[3])
default:
    FileHandle.standardError.write("usage: rig-windows.swift list | colours FILE.png [SKIP_TOP] | compare CAPTURE.png APPROVED.png\n".data(using: .utf8)!)
    exit(2)
}
