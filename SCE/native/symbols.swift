// Strata — SF Symbols renderer (build-time helper, not part of the Rust build).
//
// egui cannot draw SF Symbols directly. This tiny Swift CLI renders the symbols
// the GUI needs to PNG files under assets/symbols/, which the Rust side loads as
// textures. Run it once (or as a build phase):
//
//   swift native/symbols.swift            # writes ./assets/symbols/*.png
//
// The Rust `gui::icons` module has a vector fallback, so the app still works if
// these PNGs are absent (e.g. non-macOS dev builds).

import AppKit
import Foundation

struct SymbolSpec {
    let name: String       // SF Symbol name, e.g. "plus"
    let file: String       // output file stem, e.g. "new_chat"
}

let specs: [SymbolSpec] = [
    SymbolSpec(name: "plus", file: "new_chat"),
    SymbolSpec(name: "bubble.left", file: "chat"),
    SymbolSpec(name: "bolt", file: "activity"),
    SymbolSpec(name: "internaldrive", file: "memory"),
    SymbolSpec(name: "cube", file: "models"),
    SymbolSpec(name: "gear", file: "settings"),
    SymbolSpec(name: "circle.lefthalf.filled", file: "theme"),
    SymbolSpec(name: "arrow.up", file: "send"),
    SymbolSpec(name: "checkmark.seal", file: "verify"),
]

func render(name: String, size: CGFloat, tint: NSColor) -> NSImage? {
    let config = NSImage.SymbolConfiguration(pointSize: size * 0.7, weight: .semibold)
    guard let base = NSImage(systemSymbolName: name, accessibilityDescription: nil)?
        .withSymbolConfiguration(config) else { return nil }
    base.lockFocus()
    tint.setFill()
    let dst = NSRect(x: 0, y: 0, width: size, height: size)
    base.draw(in: dst, from: .zero, operation: .sourceOver, fraction: 1.0)
    base.unlockFocus()
    return base
}

func writePNG(_ image: NSImage, to path: String) -> Bool {
    guard let tiff = image.tiffRepresentation,
          let rep = NSBitmapImageRep(data: tiff),
          let png = rep.representation(using: .png, properties: [:]) else { return false }
    do { try png.write(to: URL(fileURLWithPath: path)); return true } catch { return false }
}

let outDir = FileManager.default.currentDirectoryPath + "/assets/symbols"
try? FileManager.default.createDirectory(atPath: outDir, withIntermediateDirectories: true)

for spec in specs {
    // Render dark tint; the GUI recolors via egui tint at draw time.
    if let img = render(name: spec.name, size: 64, tint: .labelColor) {
        let path = "\(outDir)/\(spec.file).png"
        if writePNG(img, to: path) {
            print("wrote \(path)")
        } else {
            print("failed to encode \(spec.file)")
        }
    } else {
        print("missing symbol: \(spec.name)")
    }
}