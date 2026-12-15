import SwiftUI

@main struct DeskShiftApp: App {
    @StateObject private var auto = AutoController()

    var body: some Scene {
        MenuBarExtra {
            Panel(desk: auto.desk)
        } label: {
            MenuLabel(auto: auto, desk: auto.desk)
        }
        .menuBarExtraStyle(.window)
    }
}

struct MenuLabel: View {
    @ObservedObject var auto: AutoController
    @ObservedObject var desk: Desk

    var body: some View {
        Text("↕ " + (auto.countdown.map { "\($0 / 60):" + String(format: "%02d", $0 % 60) } ?? desk.height.map(centimeters) ?? "–"))
    }
}

struct Panel: View {
    @ObservedObject var desk: Desk
    @AppStorage("sitzen") private var sitting = -1
    @AppStorage("stehen") private var standing = -1
    @AppStorage("auto") private var autoOn = true
    @AppStorage("sitMinuten") private var sitMinutes = 45
    @AppStorage("stehMinuten") private var standMinutes = 20

    var body: some View {
        VStack(spacing: 10) {
            Text(desk.height.map(centimeters) ?? "–").font(.title.monospacedDigit())
            if !desk.isReady {
                Text(desk.status).font(.callout).foregroundStyle(.secondary).multilineTextAlignment(.center)
                Button("Reconnect") { desk.reconnect() }
            }
            Group {
                preset(String(localized: "Sit"), $sitting)
                preset(String(localized: "Stand"), $standing)
                HStack {
                    holdButton("Up", "chevron.up", up: true)
                    holdButton("Down", "chevron.down", up: false)
                }
                Button { desk.stop() } label: { Label("Stopp", systemImage: "stop.fill").frame(maxWidth: .infinity) }
                    .tint(.red)
                    .buttonStyle(.borderedProminent)
            }
            .disabled(!desk.isReady)
            Divider()
            Toggle("Automatic switching", isOn: $autoOn).toggleStyle(.switch)
            if autoOn {
                Stepper("Sitting: \(sitMinutes) min", value: $sitMinutes, in: 5...180, step: 5)
                Stepper("Standing: \(standMinutes) min", value: $standMinutes, in: 5...120, step: 5)
                if sitting < 0 || standing < 0 {
                    Text("Save a sitting and a standing height first").font(.callout).foregroundStyle(.secondary)
                }
            }
            Divider()
            Button("Quit") { desk.stop(); NSApp.terminate(nil) }.buttonStyle(.plain)
        }
        .controlSize(.large)
        .padding()
        .frame(width: 240)
    }

    private func preset(_ name: String, _ saved: Binding<Int>) -> some View {
        HStack {
            Button { desk.move(to: saved.wrappedValue) } label: {
                HStack {
                    Text(name)
                    Spacer()
                    Text(saved.wrappedValue < 0 ? "–" : centimeters(saved.wrappedValue)).foregroundStyle(.secondary)
                }
            }
            .disabled(saved.wrappedValue < 0)
            Button { if let h = desk.height { saved.wrappedValue = h } } label: { Image(systemName: "square.and.arrow.down") }
                .help("Save current height as “\(name)”")
                .accessibilityLabel("Save current height as \(name)")
        }
    }

    private func holdButton(_ name: LocalizedStringKey, _ icon: String, up: Bool) -> some View {
        Button {} label: { Label(name, systemImage: icon) }
            .buttonStyle(HoldStyle { $0 ? desk.hold(up: up) : desk.stop() })
            .help("Press and hold")
            // VoiceOver cannot hold a button, so it moves 1 cm instead.
            .accessibilityAction { if let h = desk.height { desk.move(to: h + (up ? 100 : -100)) } }
    }
}

struct HoldStyle: ButtonStyle {
    let onPress: (Bool) -> Void
    @Environment(\.isEnabled) private var isEnabled

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .frame(maxWidth: .infinity)
            .padding(.vertical, 7)
            .background(.quaternary.opacity(configuration.isPressed ? 1 : 0.5), in: .rect(cornerRadius: 7))
            .opacity(isEnabled ? 1 : 0.4)
            .contentShape(.rect)
            .onChange(of: configuration.isPressed) { _, pressed in onPress(pressed) }
    }
}
