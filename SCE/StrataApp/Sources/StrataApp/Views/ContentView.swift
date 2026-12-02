import SwiftUI

struct ContentView: View {
    @ObservedObject var bridge: BridgeClient
    @State private var chats: [ChatSummary] = []
    @State private var selectedChatId: Int?
    @State private var chatMessages: [Int: [Message]] = [:]
    @State private var showSettings = false

    private static let timeFormatter: DateFormatter = {
        let f = DateFormatter()
        f.dateFormat = "h:mm a"
        return f
    }()

    var body: some View {
        NavigationSplitView {
            ChatListView(
                bridge: bridge,
                chats: $chats,
                selectedChatId: $selectedChatId,
                onSelect: { id in selectChat(id) },
                onCreateNew: { createNewChat() }
            )
            .frame(minWidth: 220)
        } content: {
            if let id = selectedChatId {
                ChatView(
                    bridge: bridge,
                    chatId: id,
                    title: titleForChat(id),
                    messages: chatMessages[id] ?? [],
                    onSend: { text in sendMessage(chatId: id, text: text) },
                    onSettings: { showSettings = true }
                )
            } else {
                emptySelectionView
            }
        } detail: {
            DashboardView(bridge: bridge, chatCount: chats.count)
                .frame(minWidth: 180, maxWidth: 220)
        }
        .navigationTitle("Strata")
        .sheet(isPresented: $showSettings) {
            SettingsView(bridge: bridge, isPresented: $showSettings)
        }
        .task {
            await loadChats()
        }
    }

    private var emptySelectionView: some View {
        VStack(spacing: 20) {
            Text("Ask Strata anything")
                .font(.largeTitle)
                .fontWeight(.bold)
            Button("New Chat") {
                createNewChat()
            }
            .buttonStyle(.borderedProminent)
            .controlSize(.large)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private func titleForChat(_ id: Int) -> String {
        chats.first(where: { $0.id == id })?.title ?? "Chat"
    }

    private func loadChats() async {
        do {
            chats = try await bridge.getChats()
            if let first = chats.first, selectedChatId == nil {
                selectedChatId = first.id
                await loadMessages(for: first.id)
            }
        } catch {}
    }

    private func selectChat(_ id: Int) {
        selectedChatId = id
        if chatMessages[id] == nil {
            Task { await loadMessages(for: id) }
        }
    }

    private func loadMessages(for chatId: Int) async {
        do {
            let resp = try await bridge.getChat(id: chatId)
            if let msgs = resp.messages {
                chatMessages[chatId] = msgs
            }
        } catch {}
    }

    private func createNewChat() {
        Task {
            do {
                let resp = try await bridge.createChat(title: "New Conversation")
                if resp.ok, let id = resp.chatId {
                    chats = try await bridge.getChats()
                    selectedChatId = id
                    chatMessages[id] = []
                }
            } catch {}
        }
    }

    private func sendMessage(chatId: Int, text: String) {
        let now = Date()
        let ts = Self.timeFormatter.string(from: now)

        let userMsg = Message(role: "user", content: text, timestamp: ts)
        chatMessages[chatId, default: []].append(userMsg)

        let thinkId = UUID()
        let thinkMsg = Message(id: thinkId, role: "assistant", content: ThinkingStage.thinking.rawValue, timestamp: "")
        chatMessages[chatId, default: []].append(thinkMsg)

        Task {
            let updateTask = Task {
                while !Task.isCancelled {
                    try? await Task.sleep(nanoseconds: 500_000_000)
                    if Task.isCancelled { break }
                    let elapsed = Date().timeIntervalSince(now)
                    let stageText = ThinkingStage.text(for: elapsed)
                    if let idx = chatMessages[chatId]?.firstIndex(where: { $0.id == thinkId }) {
                        chatMessages[chatId]?[idx].content = stageText
                    }
                }
            }

            defer { updateTask.cancel() }

            do {
                let resp = try await bridge.sendMessage(chatId: chatId, text: text)
                if resp.ok {
                    let detail = try await bridge.getChat(id: chatId)
                    if let msgs = detail.messages {
                        if let lastAssistant = msgs.filter({ $0.role == "assistant" }).last {
                            if let idx = chatMessages[chatId]?.firstIndex(where: { $0.id == thinkId }) {
                                chatMessages[chatId]?[idx] = lastAssistant
                            }
                        }
                    }
                    chats = try await bridge.getChats()
                }
            } catch {
                if let idx = chatMessages[chatId]?.firstIndex(where: { $0.id == thinkId }) {
                    chatMessages[chatId]?[idx] = Message(
                        id: thinkId,
                        role: "assistant",
                        content: "Couldn't complete: \(error.localizedDescription)",
                        timestamp: Self.timeFormatter.string(from: Date())
                    )
                }
            }
        }
    }
}
