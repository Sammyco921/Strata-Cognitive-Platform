import SwiftUI

struct MessageBubbleView: View {
    let message: Message

    private var isUser: Bool { message.isUser }
    private var isThinking: Bool {
        ThinkingStage.allCases.contains(where: { message.content == $0.rawValue })
    }
    private var resultType: ResultType? {
        guard !isUser && !isThinking else { return nil }
        return classifyResult(message.content)
    }

    var body: some View {
        HStack {
            if isUser { Spacer(minLength: 60) }

            if isUser {
                userBubble
            } else if isThinking {
                thinkingBubble
            } else if let type = resultType {
                resultCard(type: type)
            } else {
                textBubble
            }

            if !isUser { Spacer(minLength: 60) }
        }
    }

    private var userBubble: some View {
        VStack(alignment: .trailing, spacing: 4) {
            Text(message.content)
                .font(.body)
                .foregroundColor(.white)
                .fixedSize(horizontal: false, vertical: true)
            Text(message.timestamp)
                .font(.caption2)
                .foregroundColor(.white.opacity(0.7))
        }
        .padding(10)
        .background(Color.accentColor.opacity(0.7))
        .cornerRadius(8)
        .frame(maxWidth: 500, alignment: .trailing)
    }

    private var textBubble: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(message.content)
                .font(.body)
                .foregroundColor(.primary)
                .fixedSize(horizontal: false, vertical: true)
            Text(message.timestamp)
                .font(.caption2)
                .foregroundColor(.secondary)
        }
        .padding(10)
        .background(Color(.controlBackgroundColor))
        .cornerRadius(8)
        .frame(maxWidth: 500, alignment: .leading)
    }

    private var thinkingBubble: some View {
        HStack(spacing: 8) {
            ProgressView()
                .progressViewStyle(.circular)
                .scaleEffect(0.8)
            Text(message.content)
                .font(.body)
                .foregroundColor(.secondary)
        }
        .padding(10)
        .background(Color(.controlBackgroundColor))
        .cornerRadius(8)
        .frame(maxWidth: 500, alignment: .leading)
    }

    private func resultCard(type: ResultType) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 6) {
                Image(systemName: resultIcon(type))
                    .foregroundColor(resultColor(type))
                Text(type.rawValue)
                    .font(.subheadline)
                    .fontWeight(.semibold)
                    .foregroundColor(resultColor(type))
            }

            if !message.content.isEmpty {
                Text(message.content)
                    .font(.body)
                    .foregroundColor(.primary)
                    .fixedSize(horizontal: false, vertical: true)
            }

            Text(message.timestamp)
                .font(.caption2)
                .foregroundColor(.secondary)
        }
        .padding(12)
        .background(resultColor(type).opacity(0.08))
        .cornerRadius(8)
        .overlay(
            RoundedRectangle(cornerRadius: 8)
                .stroke(resultColor(type).opacity(0.3), lineWidth: 1)
        )
        .frame(maxWidth: 500, alignment: .leading)
    }

    private func resultColor(_ type: ResultType) -> Color {
        switch type {
        case .completed: return .green
        case .couldNotComplete: return .red
        case .partiallyCompleted: return .orange
        }
    }

    private func resultIcon(_ type: ResultType) -> String {
        switch type {
        case .completed: return "checkmark.circle.fill"
        case .couldNotComplete: return "xmark.circle.fill"
        case .partiallyCompleted: return "exclamationmark.triangle.fill"
        }
    }
}
