import AppKit
import SwiftUI

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    static let keepDockIconKey = "keepDockIcon"
    var openConsole: (() -> Void)?

    private static var openWindows: Set<String> = []

    static func windowChanged(_ id: String, open: Bool) {
        if open {
            openWindows.insert(id)
        } else {
            openWindows.remove(id)
        }
        updateDockIcon()
    }

    /// The Dock icon is always shown while a window is open; the setting applies once all are closed.
    private static func updateDockIcon() {
        let keep = UserDefaults.standard.object(forKey: keepDockIconKey) as? Bool ?? true
        NSApp.setActivationPolicy(!openWindows.isEmpty || keep ? .regular : .accessory)
    }

    // The bundle is LSUIElement, so a hidden Dock icon never flashes at launch.
    func applicationDidFinishLaunching(_ notification: Notification) {
        Self.updateDockIcon()
    }

    /// Dock icon clicked, or the running app launched again from Finder or Spotlight.
    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows: Bool) -> Bool {
        openConsole?()
        return false
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        false
    }
}

extension OpenWindowAction {
    /// Opens the window, or raises it if already open, in front of other applications.
    @MainActor
    func inFront(_ id: String) {
        self(id: id)
        NSApp.activate(ignoringOtherApps: true)
    }
}

@main
struct RdpTunnelDesktopApp: App {
    @NSApplicationDelegateAdaptor private var appDelegate: AppDelegate
    @Environment(\.openWindow) private var openWindow
    // TunnelStore.init applies the saved appearance before any scene renders.
    @StateObject private var store = TunnelStore()

    var body: some Scene {
        MenuBarExtra {
            MenuBarPopoverView()
                .environmentObject(store)
                .environment(\.t, store.t)
        } label: {
            Image(nsImage: TrayIconRenderer.image(for: store.trayIconState))
                .accessibilityLabel("RDP Tunnel")
                .onAppear {
                    appDelegate.openConsole = { openWindow.inFront("console") }
                }
        }
        .menuBarExtraStyle(.window)

        Window(store.t.consoleTitle, id: "console") {
            ConsoleView()
                .onAppear { AppDelegate.windowChanged("console", open: true) }
                .onDisappear { AppDelegate.windowChanged("console", open: false) }
                .environmentObject(store)
                .environmentObject(store.updater)
                .environment(\.t, store.t)
        }
        .defaultSize(width: 1040, height: 680)
        .windowStyle(.titleBar)
        .commands {
            CommandGroup(replacing: .appSettings) {
                Button(store.t.settings) { openWindow.inFront("settings") }
                    .keyboardShortcut(",")
            }
        }

        // Not the `Settings` scene: opening that from a MenuBarExtra without a Dock icon is unreliable.
        Window(store.t.settings, id: "settings") {
            SettingsView()
                .onAppear { AppDelegate.windowChanged("settings", open: true) }
                .onDisappear { AppDelegate.windowChanged("settings", open: false) }
                .environmentObject(store)
                .environment(\.t, store.t)
        }
        .windowResizability(.contentSize)
        .defaultPosition(.center)
    }
}

@MainActor
private enum TrayIconRenderer {
    private static var cache: [TunnelStore.TrayIconState: NSImage] = [:]

    static func image(for state: TunnelStore.TrayIconState) -> NSImage {
        if let cached = cache[state] {
            return cached
        }
        let img = NSImage(size: NSSize(width: 18, height: 18))
        for scale in [1, 2] {
            if let rep = renderRep(pixelSize: 18 * scale, state: state) {
                img.addRepresentation(rep)
            }
        }
        img.isTemplate = true
        cache[state] = img
        return img
    }

    private static func renderRep(pixelSize: Int, state: TunnelStore.TrayIconState) -> NSBitmapImageRep? {
        let colorSpace = CGColorSpaceCreateDeviceRGB()
        guard let ctx = CGContext(
            data: nil,
            width: pixelSize,
            height: pixelSize,
            bitsPerComponent: 8,
            bytesPerRow: 0,
            space: colorSpace,
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        ) else {
            return nil
        }
        ctx.setShouldAntialias(true)
        ctx.setAllowsAntialiasing(true)

        let scale = CGFloat(pixelSize) / 18.0
        ctx.translateBy(x: 0, y: CGFloat(pixelSize))
        ctx.scaleBy(x: scale, y: -scale)

        let black = CGColor(gray: 0.0, alpha: 1.0)
        let innerArchColor = CGColor(gray: 0.0, alpha: 0.72)

        // Outer concentric tunnel squircle (mirrors design/app-icon.svg)
        let outerRect = CGRect(x: 2.0, y: 2.0, width: 14.0, height: 14.0)
        let outerPath = CGPath(roundedRect: outerRect, cornerWidth: 3.4, cornerHeight: 3.4, transform: nil)
        ctx.setStrokeColor(black)
        ctx.setLineWidth(1.5)
        ctx.addPath(outerPath)
        ctx.strokePath()

        // Inner perspective tunnel arch
        let innerRect = CGRect(x: 4.8, y: 4.8, width: 8.4, height: 8.4)
        let innerPath = CGPath(roundedRect: innerRect, cornerWidth: 1.9, cornerHeight: 1.9, transform: nil)
        ctx.setStrokeColor(innerArchColor)
        ctx.setLineWidth(1.1)
        ctx.addPath(innerPath)
        ctx.strokePath()

        // Clear channel slot so the horizontal conduit beam bridges cleanly across the arches
        ctx.saveGState()
        ctx.setBlendMode(.clear)
        let slotPath = CGPath(
            roundedRect: CGRect(x: 0.5, y: 6.9, width: 17.0, height: 4.2),
            cornerWidth: 2.1,
            cornerHeight: 2.1,
            transform: nil
        )
        ctx.addPath(slotPath)
        ctx.fillPath()
        ctx.restoreGState()

        // Bidirectional conduit core bar
        let barPath = CGPath(
            roundedRect: CGRect(x: 1.1, y: 7.6, width: 15.8, height: 2.8),
            cornerWidth: 1.4,
            cornerHeight: 1.4,
            transform: nil
        )
        ctx.setFillColor(black)
        ctx.addPath(barPath)
        ctx.fillPath()

        // Crisp knockout chevrons + center node inside conduit
        ctx.saveGState()
        ctx.setBlendMode(.clear)
        ctx.setLineWidth(0.85)
        ctx.setLineCap(.round)
        ctx.setLineJoin(.round)
        ctx.move(to: CGPoint(x: 3.8, y: 8.2))
        ctx.addLine(to: CGPoint(x: 2.5, y: 9.0))
        ctx.addLine(to: CGPoint(x: 3.8, y: 9.8))
        ctx.move(to: CGPoint(x: 14.2, y: 8.2))
        ctx.addLine(to: CGPoint(x: 15.5, y: 9.0))
        ctx.addLine(to: CGPoint(x: 14.2, y: 9.8))
        ctx.strokePath()
        ctx.fillEllipse(in: CGRect(x: 8.4, y: 8.4, width: 1.2, height: 1.2))
        ctx.restoreGState()

        // Top-right live endpoint status indicator matching design/app-icon.svg (748, 276)
        let dotCenter = CGPoint(x: 14.3, y: 3.7)
        switch state {
        case .idle:
            break
        case .connected:
            clearCircle(ctx, center: dotCenter, radius: 2.75)
            ctx.setFillColor(black)
            ctx.fillEllipse(in: CGRect(x: dotCenter.x - 1.85, y: dotCenter.y - 1.85, width: 3.7, height: 3.7))
        case .connecting:
            clearCircle(ctx, center: dotCenter, radius: 2.75)
            ctx.setStrokeColor(black)
            ctx.setLineWidth(1.05)
            ctx.strokeEllipse(in: CGRect(x: dotCenter.x - 1.55, y: dotCenter.y - 1.55, width: 3.1, height: 3.1))
        case .yielded:
            ctx.saveGState()
            ctx.setBlendMode(.clear)
            ctx.addPath(CGPath(roundedRect: CGRect(x: 11.4, y: 1.1, width: 5.6, height: 5.0), cornerWidth: 1.4, cornerHeight: 1.4, transform: nil))
            ctx.fillPath()
            ctx.restoreGState()
            ctx.setFillColor(black)
            ctx.fill(CGRect(x: 12.6, y: 1.85, width: 1.15, height: 3.45))
            ctx.fill(CGRect(x: 14.7, y: 1.85, width: 1.15, height: 3.45))
        case .error:
            clearCircle(ctx, center: dotCenter, radius: 3.0)
            ctx.setFillColor(black)
            ctx.fill(CGRect(x: dotCenter.x - 0.65, y: dotCenter.y - 2.25, width: 1.3, height: 2.65))
            ctx.fillEllipse(in: CGRect(x: dotCenter.x - 0.65, y: dotCenter.y + 0.95, width: 1.3, height: 1.3))
        }

        guard let cgImage = ctx.makeImage() else {
            return nil
        }
        let rep = NSBitmapImageRep(cgImage: cgImage)
        rep.size = NSSize(width: 18, height: 18)
        return rep
    }

    private static func clearCircle(_ ctx: CGContext, center: CGPoint, radius: CGFloat) {
        ctx.saveGState()
        ctx.setBlendMode(.clear)
        ctx.fillEllipse(in: CGRect(
            x: center.x - radius,
            y: center.y - radius,
            width: radius * 2,
            height: radius * 2
        ))
        ctx.restoreGState()
    }
}
