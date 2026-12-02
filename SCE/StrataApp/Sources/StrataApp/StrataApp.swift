import SwiftUI
import AppKit

@main
struct StrataApp: App {
    @StateObject private var bridge = BridgeClient()
    @State private var showOnboarding = false
    @State private var bridgeProcess: Process?

    var body: some Scene {
        WindowGroup {
            RootView(
                bridge: bridge,
                showOnboarding: $showOnboarding,
                bridgeProcess: $bridgeProcess
            )
        }
        .windowStyle(.titleBar)
        .windowResizability(.contentSize)
    }
}

struct RootView: View {
    @ObservedObject var bridge: BridgeClient
    @Binding var showOnboarding: Bool
    @Binding var bridgeProcess: Process?

    // Aligned with the egui desktop app: there is no login gate and onboarding
    // is not forced. The app opens straight to the chat home surface.
    var body: some View {
        ContentView(bridge: bridge)
            .frame(minWidth: 900, minHeight: 600)
            .onReceive(NotificationCenter.default.publisher(for: NSApplication.willTerminateNotification)) { _ in
                bridgeProcess?.terminate()
                bridgeProcess = nil
            }
    }
}
