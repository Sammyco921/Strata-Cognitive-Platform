import SwiftUI

struct DashboardView: View {
    @ObservedObject var bridge: BridgeClient
    let chatCount: Int

    var body: some View {
        VStack(spacing: 0) {
            HStack {
                Text("Activity")
                    .font(.headline)
                Spacer()
            }
            .padding(.horizontal)
            .padding(.vertical, 8)
            Divider()

            ScrollView {
                VStack(alignment: .leading, spacing: 12) {
                    section("Account") {
                        infoRow("Status:", bridge.isConnected ? "Connected" : "Disconnected")
                        infoRow("Chats:", "\(chatCount)")
                    }

                    section("About") {
                        infoRow("Version:", "0.23.0")
                        infoRow("Build:", "M10")
                        infoRow("System:", "macOS (ARM64)")
                    }
                }
                .padding()
            }
        }
    }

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
                .frame(width: 80, alignment: .trailing)
            Text(value)
        }
    }
}
