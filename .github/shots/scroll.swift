import CoreGraphics
import Foundation
let a = CommandLine.arguments; let at = CGPoint(x: Double(a[1])!, y: Double(a[2])!); let by = Int32(a[3])!
CGEvent(mouseEventSource: nil, mouseType: .mouseMoved, mouseCursorPosition: at, mouseButton: .left)?.post(tap: .cghidEventTap)
usleep(300_000)
for _ in 0..<12 { let e = CGEvent(scrollWheelEvent2Source: nil, units: .pixel, wheelCount: 1, wheel1: by, wheel2: 0, wheel3: 0)!; e.location = at; e.post(tap: .cghidEventTap); usleep(40_000) }
