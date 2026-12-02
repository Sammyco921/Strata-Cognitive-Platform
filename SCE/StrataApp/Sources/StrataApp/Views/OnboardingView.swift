import SwiftUI

struct OnboardingView: View {
    @ObservedObject var bridge: BridgeClient
    @Binding var isActive: Bool
    @State private var step = 1
    @State private var isExecuting = false

    var body: some View {
        VStack(spacing: 0) {
            switch step {
            case 1: step1View
            case 2: step2View
            case 3: step3View
            default: step1View
            }
        }
        .frame(minWidth: 500, maxWidth: .infinity, minHeight: 400, maxHeight: .infinity)
    }

    // MARK: - Step 1: Welcome

    private var step1View: some View {
        VStack(spacing: 24) {
            Spacer()

            Text("Welcome to Strata")
                .font(.largeTitle)
                .fontWeight(.bold)

            Text("Strata can run tasks on your Mac.")
                .font(.title3)
                .foregroundColor(.secondary)

            Spacer()

            Button("Continue") {
                step = 2
            }
            .buttonStyle(.borderedProminent)
            .controlSize(.large)

            Spacer()
        }
        .padding()
    }

    // MARK: - Step 2: Examples

    private var step2View: some View {
        VStack(spacing: 20) {
            Spacer()

            Text("Try a Task")
                .font(.largeTitle)
                .fontWeight(.bold)

            Text("Choose a task below to run it on your computer.")
                .foregroundColor(.secondary)

            Spacer()

            VStack(spacing: 12) {
                ForEach(ExampleTask.all) { task in
                    Button(action: { runExample(task) }) {
                        HStack {
                            VStack(alignment: .leading, spacing: 4) {
                                Text(task.label)
                                    .font(.headline)
                                Text(task.description)
                                    .font(.caption)
                                    .foregroundColor(.secondary)
                            }
                            Spacer()
                            Text("Run →")
                                .foregroundColor(.accentColor)
                                .font(.callout)
                        }
                        .padding()
                        .background(Color(.controlBackgroundColor))
                        .cornerRadius(8)
                        .overlay(
                            RoundedRectangle(cornerRadius: 8)
                                .stroke(Color(.separatorColor), lineWidth: 1)
                        )
                    }
                    .buttonStyle(.plain)
                    .frame(maxWidth: 400)
                }
            }

            if isExecuting {
                ProgressView()
                    .progressViewStyle(.circular)
            }

            Spacer()
        }
        .padding()
    }

    // MARK: - Step 3: Complete

    private var step3View: some View {
        VStack(spacing: 24) {
            Spacer()

            Image(systemName: "checkmark.circle.fill")
                .font(.system(size: 64))
                .foregroundColor(.green)

            Text("You ran your first task!")
                .font(.title)
                .fontWeight(.bold)

            Text("Strata is ready to help you with more tasks.")
                .foregroundColor(.secondary)

            Spacer()

            Button("Start Using Strata") {
                Task {
                    try? await bridge.completeOnboarding()
                    isActive = false
                }
            }
            .buttonStyle(.borderedProminent)
            .controlSize(.large)

            Spacer()
        }
        .padding()
    }

    private func runExample(_ task: ExampleTask) {
        isExecuting = true
        Task {
            do {
                let resp = try await bridge.runExample(prompt: task.prompt, title: task.label)
                if resp.ok {
                    step = 3
                }
            } catch {
                // Still advance so user isn't stuck
                step = 3
            }
            isExecuting = false
        }
    }
}
