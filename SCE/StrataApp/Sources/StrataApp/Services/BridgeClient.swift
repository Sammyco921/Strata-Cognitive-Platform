import Foundation

enum BridgeError: LocalizedError {
    case notConnected
    case serverError(String)
    case decodingError(String)

    var errorDescription: String? {
        switch self {
        case .notConnected: return "Not connected to Strata backend"
        case .serverError(let msg): return "Server error: \(msg)"
        case .decodingError(let msg): return "Decoding error: \(msg)"
        }
    }
}

@MainActor
class BridgeClient: ObservableObject {
    static let baseURL = "http://127.0.0.1:9876"

    @Published var isConnected = false
    @Published var onboardingState = "not_started"
    @Published var onboardingFirstRun = false

    private let session = URLSession.shared
    private let decoder = JSONDecoder()
    private let encoder = JSONEncoder()

    // MARK: - Connection

    func checkConnection() async -> Bool {
        do {
            let data = try await get("/api/status")
            let resp = try decoder.decode(StatusResponse.self, from: data)
            isConnected = resp.ok
            return resp.ok
        } catch {
            isConnected = false
            return false
        }
    }

    // MARK: - Chats

    func getChats() async throws -> [ChatSummary] {
        let data = try await get("/api/chats")
        let resp = try decoder.decode(ChatsResponse.self, from: data)
        return resp.chats ?? []
    }

    func createChat(title: String) async throws -> GenericOkResponse {
        let body = "{\"title\":\"\(title)\"}"
        let data = try await post("/api/chats", body: body)
        return try decoder.decode(GenericOkResponse.self, from: data)
    }

    func getChat(id: Int) async throws -> ChatDetailResponse {
        let data = try await get("/api/chats/\(id)/messages")
        return try decoder.decode(ChatDetailResponse.self, from: data)
    }

    func sendMessage(chatId: Int, text: String) async throws -> GenericOkResponse {
        let escaped = text.replacingOccurrences(of: "\"", with: "\\\"")
            .replacingOccurrences(of: "\n", with: "\\n")
        let body = "{\"text\":\"\(escaped)\"}"
        let data = try await post("/api/chats/\(chatId)/messages", body: body)
        return try decoder.decode(GenericOkResponse.self, from: data)
    }

    // MARK: - Settings

    func getStatus() async throws -> StatusResponse {
        let data = try await get("/api/status")
        return try decoder.decode(StatusResponse.self, from: data)
    }

    func getSettings() async throws -> SettingsResponse {
        let data = try await get("/api/settings")
        return try decoder.decode(SettingsResponse.self, from: data)
    }

    func updateSettings(theme: String?) async throws {
        var parts: [String] = []
        if let t = theme { parts.append("\"theme\":\"\(t)\"") }
        let body = "{\(parts.joined(separator: ","))}"
        let _ = try await post("/api/settings", body: body)
    }

    // MARK: - Onboarding

    func getOnboardingState() async throws -> OnboardingResponse {
        let data = try await get("/api/onboarding")
        return try decoder.decode(OnboardingResponse.self, from: data)
    }

    func completeOnboarding() async throws {
        let _ = try await post("/api/onboarding/complete", body: "{}")
        onboardingState = "completed"
    }

    func runExample(prompt: String, title: String) async throws -> GenericOkResponse {
        let body = "{\"prompt\":\"\(prompt)\",\"title\":\"\(title)\"}"
        let data = try await post("/api/execution/examples", body: body)
        return try decoder.decode(GenericOkResponse.self, from: data)
    }

    // MARK: - Activity

    func getActivity() async throws -> [ActivityEntry] {
        let data = try await get("/api/activity")
        let resp = try decoder.decode(ActivityResponse.self, from: data)
        return resp.entries ?? []
    }

    // MARK: - HTTP helpers

    private func get(_ path: String) async throws -> Data {
        guard let url = URL(string: "\(Self.baseURL)\(path)") else {
            throw BridgeError.serverError("Invalid URL: \(path)")
        }
        var req = URLRequest(url: url)
        req.timeoutInterval = 30
        let (data, _) = try await session.data(for: req)
        return data
    }

    private func post(_ path: String, body: String) async throws -> Data {
        guard let url = URL(string: "\(Self.baseURL)\(path)") else {
            throw BridgeError.serverError("Invalid URL: \(path)")
        }
        var req = URLRequest(url: url)
        req.httpMethod = "POST"
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.httpBody = body.data(using: .utf8)
        req.timeoutInterval = 120
        let (data, _) = try await session.data(for: req)
        return data
    }
}
