import SwiftUI

struct ChatListView: View {
    @ObservedObject var bridge: BridgeClient
    @Binding var chats: [ChatSummary]
    @Binding var selectedChatId: Int?
    let onSelect: (Int) -> Void
    let onCreateNew: () -> Void

    var body: some View {
        VStack(spacing: 0) {
            // Header
            HStack {
                Text("Strata")
                    .font(.headline)
                Spacer()
            }
            .padding(.horizontal)
            .padding(.vertical, 12)

            // New Chat button
            Button(action: onCreateNew) {
                Label("+ New Chat", systemImage: "plus.message")
                    .frame(maxWidth: .infinity)
            }
            .buttonStyle(.bordered)
            .padding(.horizontal)
            .padding(.bottom, 8)

            // Chat list
            List(chats) { chat in
                ChatRow(
                    chat: chat,
                    isSelected: selectedChatId == chat.id,
                    action: { onSelect(chat.id) }
                )
            }
            .listStyle(.plain)
        }
    }
}

struct ChatRow: View {
    let chat: ChatSummary
    let isSelected: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack {
                Text(chat.title)
                    .fontWeight(isSelected ? .bold : .regular)
                    .lineLimit(1)
                Spacer()
            }
            .padding(.vertical, 4)
            .background(isSelected ? Color.blue.opacity(0.15) : Color.clear)
            .cornerRadius(4)
        }
        .buttonStyle(.plain)
    }
}
