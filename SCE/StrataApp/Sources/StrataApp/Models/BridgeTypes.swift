import Foundation

// MARK: - Message

struct Message: Identifiable, Codable, Equatable {
    let id: UUID
    let role: String  // "user" or "assistant"
    var content: String
    let timestamp: String

    init(id: UUID = UUID(), role: String, content: String, timestamp: String) {
        self.id = id
        self.role = role
        self.content = content
        self.timestamp = timestamp
    }

    init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        id = try container.decodeIfPresent(UUID.self, forKey: .id) ?? UUID()
        role = try container.decode(String.self, forKey: .role)
        content = try container.decode(String.self, forKey: .content)
        timestamp = try container.decode(String.self, forKey: .timestamp)
    }

    var isUser: Bool { role == "user" }
    var isAssistant: Bool { role == "assistant" }
}

// MARK: - ChatSession

struct ChatSession: Identifiable, Codable, Equatable {
    let id: Int
    var title: String
    var messageCount: Int
    var messages: [Message]

    enum CodingKeys: String, CodingKey {
        case id, title, messageCount = "message_count", messages
    }
}

// MARK: - API Response types

struct ChatsResponse: Codable {
    let ok: Bool
    let error: String?
    let chats: [ChatSummary]?
}

struct ChatSummary: Codable, Identifiable {
    let id: Int
    let title: String
    let messageCount: Int

    enum CodingKeys: String, CodingKey {
        case id, title, messageCount = "message_count"
    }
}

struct ChatDetailResponse: Codable {
    let ok: Bool
    let error: String?
    let id: Int?
    let title: String?
    let messages: [Message]?
}

struct StatusResponse: Codable {
    let ok: Bool
    let status: String?
    let activeModel: String?
    let version: String?
    let authenticated: Bool?

    enum CodingKeys: String, CodingKey {
        case ok, status, version, authenticated
        case activeModel = "active_model"
    }
}

struct SettingsResponse: Codable {
    let ok: Bool
    let theme: String?
    let activeModel: String?
    let language: String?
    let displayName: String?

    enum CodingKeys: String, CodingKey {
        case ok, theme, language
        case activeModel = "active_model"
        case displayName = "display_name"
    }
}

struct GenericOkResponse: Codable {
    let ok: Bool
    let error: String?
    let chatId: Int?
    let state: String?

    enum CodingKeys: String, CodingKey {
        case ok, error, state
        case chatId = "chat_id"
    }
}

struct OnboardingResponse: Codable {
    let ok: Bool
    let error: String?
    let state: String?
    let firstRun: Bool?

    enum CodingKeys: String, CodingKey {
        case ok, error, state
        case firstRun = "first_run"
    }
}

// MARK: - Activity

struct ActivityEntry: Codable, Identifiable {
    let id: String
    let eventType: String
    let summary: String
    let details: String
    let outcome: String
    let timestamp: String

    enum CodingKeys: String, CodingKey {
        case id, summary, details, outcome, timestamp
        case eventType = "event_type"
    }
}

struct ActivityResponse: Codable {
    let ok: Bool
    let entries: [ActivityEntry]?
}

// MARK: - Example Task

struct ExampleTask: Identifiable {
    let id = UUID()
    let label: String
    let description: String
    let prompt: String

    static let all: [ExampleTask] = [
        ExampleTask(label: "Check system status", description: "View CPU, memory, and disk usage", prompt: "Check my system status"),
        ExampleTask(label: "List running applications", description: "See what's currently running on your computer", prompt: "List running applications"),
        ExampleTask(label: "Show memory usage", description: "Check memory consumption", prompt: "Show my memory usage"),
    ]
}

// MARK: - Thinking & Result Types

enum ThinkingStage: String, CaseIterable {
    case thinking = "Strata is thinking…"
    case checking = "Checking system…"
    case executing = "Executing task…"
    case finalizing = "Finalizing result…"

    static func text(for elapsed: TimeInterval) -> String {
        switch elapsed {
        case ..<2: return Self.thinking.rawValue
        case ..<4: return Self.checking.rawValue
        case ..<8: return Self.executing.rawValue
        default:  return Self.finalizing.rawValue
        }
    }
}

enum ResultType: String {
    case completed = "Completed"
    case couldNotComplete = "Couldn't complete"
    case partiallyCompleted = "Partially completed"
}

func classifyResult(_ content: String) -> ResultType {
    let lower = content.lowercased()
    if lower.contains("couldn't complete") || lower.contains("error:") || lower.contains(" failed") || lower.contains("unable to") {
        return .couldNotComplete
    }
    if lower.contains("partially") || lower.contains("partial") {
        return .partiallyCompleted
    }
    return .completed
}
