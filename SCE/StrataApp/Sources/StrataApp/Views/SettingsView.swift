import SwiftUI

struct SettingsView: View {
    @ObservedObject var bridge: BridgeClient
    @Binding var isPresented: Bool
    @State private var selectedTab = "Account"
    @State private var status: StatusResponse?

    private let tabs = ["Account", "Models", "Approvals", "About"]

    var body: some View {
        VStack(spacing: 0) {
            HStack {
                Text("Settings")
                    .font(.title2)
                    .fontWeight(.bold)
                Spacer()
                Button("Done") { isPresented = false }
                    .keyboardShortcut(.escape)
            }
            .padding()

            Divider()

            Picker("Tab", selection: $selectedTab) {
                ForEach(tabs, id: \.self) { tab in
                    Text(tab).tag(tab)
                }
            }
            .pickerStyle(.segmented)
            .padding(.horizontal)
            .padding(.vertical, 8)

            Divider()

            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    switch selectedTab {
                    case "Account": accountTab
                    case "Models": modelsTab
                    case "Approvals": approvalsTab
                    case "About": aboutTab
                    default: accountTab
                    }
                }
                .padding()
            }
        }
        .frame(width: 500, height: 500)
        .task {
            status = try? await bridge.getStatus()
        }
    }

    // MARK: - Account Tab

    private var accountTab: some View {
        VStack(alignment: .leading, spacing: 12) {
            section("Account") {
                infoRow("Status:", bridge.isConnected ? "Connected" : "Disconnected")
            }
        }
    }

    // MARK: - Models Tab

    private var modelsTab: some View {
        VStack(alignment: .leading, spacing: 12) {
            if let s = status {
                section("Active Model") {
                    infoRow("Model:", s.activeModel ?? "None")
                }
            }

            section("Available Providers") {
                Text("OpenAI — Not Configured")
                    .foregroundColor(.secondary)
                Text("Anthropic — Not Configured")
                    .foregroundColor(.secondary)
                Text("Ollama — Not Configured")
                    .foregroundColor(.secondary)
            }
        }
    }

    // MARK: - Approvals Tab

    private var approvalsTab: some View {
        VStack(alignment: .leading, spacing: 12) {
            section("Approval Mode") {
                Text("Choose how Strata handles action approvals:")
                    .foregroundColor(.secondary)
                VStack(alignment: .leading, spacing: 4) {
                    Text("• Automatic — Allow safe actions automatically.")
                    Text("• Ask Before Action — Confirm each action before execution.")
                    Text("• Manual Approval — Require approval for all actions.")
                }
                .font(.callout)
                .foregroundColor(.secondary)
            }

            section("System Access") {
                VStack(alignment: .leading, spacing: 4) {
                    Label("File System: Allowed", systemImage: "checkmark.circle.fill")
                        .foregroundColor(.green)
                    Label("Network: Allowed", systemImage: "checkmark.circle.fill")
                        .foregroundColor(.green)
                    Label("Process: Allowed", systemImage: "checkmark.circle.fill")
                        .foregroundColor(.green)
                }
            }
        }
    }

    // MARK: - About Tab

    private var aboutTab: some View {
        VStack(alignment: .leading, spacing: 12) {
            section("About Strata") {
                infoRow("Version:", "0.23.0")
                infoRow("Build:", "M10")
                infoRow("System:", "macOS (ARM64)")
            }

            section("License") {
                Text("Proprietary")
                    .foregroundColor(.secondary)
            }
        }
    }

    // MARK: - Helpers

    private func section(_ title: String, @ViewBuilder content: () -> some View) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title)
                .font(.headline)
            Divider()
            content()
        }
    }

    private func infoRow(_ label: String, _ value: String) -> some View {
        HStack {
            Text(label)
                .foregroundColor(.secondary)
            Text(value)
        }
    }
}
