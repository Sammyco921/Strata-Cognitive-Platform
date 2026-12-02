import SwiftUI

struct MessageComposerView: View {
    @Binding var text: String
    let onSend: () -> Void
    let onSettings: () -> Void

    var body: some View {
        HStack(alignment: .bottom, spacing: 8) {
            TextField("Ask Strata to do something on your computer...", text: $text, axis: .vertical)
                .textFieldStyle(.roundedBorder)
                .lineLimit(1...6)
                .onSubmit { onSend() }

            Button(action: onSend) {
                Text("Send")
                    .frame(width: 48)
            }
            .buttonStyle(.borderedProminent)
            .disabled(text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)

            Button(action: onSettings) {
                Image(systemName: "gearshape")
                    .font(.title3)
            }
            .buttonStyle(.borderless)
            .help("Settings")
        }
    }
}
