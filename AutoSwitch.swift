import AppKit
import SwiftUI

/// Runs `AutoSwitch` once a second and shows its warning.
final class AutoController: ObservableObject {
    let desk = Desk()
    @Published private(set) var countdown: Int?
    @Published private(set) var canPostpone = true
    @Published private(set) var targetName = ""
    private var state = AutoSwitch()
    private var timer: Timer?
    private var panel: NSPanel?

    init() {
        UserDefaults.standard.register(defaults: ["auto": true, "sitMinuten": 45, "stehMinuten": 20, "sitzen": -1, "stehen": -1])
        let timer = Timer(timeInterval: 1, repeats: true) { [weak self] _ in self?.tick() }
        RunLoop.main.add(timer, forMode: .common)
        self.timer = timer
    }

    func postpone() {
        state.postpone(now: Date())
        tick()
    }

    func moveNow() {
        state.moveNow(now: Date())
        tick()
    }

    private func tick() {
        let defaults = UserDefaults.standard
        let enabled = defaults.bool(forKey: "auto") && desk.isReady
        if !enabled { state = AutoSwitch() }
        state.sitting = defaults.integer(forKey: "sitzen")
        state.standing = defaults.integer(forKey: "stehen")
        state.sitTime = Double(defaults.integer(forKey: "sitMinuten")) * 60
        state.standTime = Double(defaults.integer(forKey: "stehMinuten")) * 60

        let now = Date()
        if enabled, let height = desk.height {
            let idle = CGEventSource.secondsSinceLastEventType(.combinedSessionState, eventType: CGEventType(rawValue: ~0)!) // any input
            if let target = state.update(now: now, height: height, idle: idle) { desk.move(to: target) }
            let target = state.target(for: height)
            targetName = (target == state.standing ? String(localized: "Stand") : String(localized: "Sit")) + " (\(centimeters(target)))"
        }
        countdown = state.warningEnds.map { max(0, Int($0.timeIntervalSince(now).rounded(.up))) }
        canPostpone = state.canPostpone
        showWarning(countdown != nil)
    }

    private func showWarning(_ visible: Bool) {
        guard visible else {
            panel?.orderOut(nil)
            return
        }
        let panel = panel ?? makePanel()
        self.panel = panel
        guard !panel.isVisible else { return }
        if let screen = NSScreen.main?.visibleFrame {
            panel.setFrameTopLeftPoint(NSPoint(x: screen.maxX - panel.frame.width - 16, y: screen.maxY - 16))
        }
        panel.orderFrontRegardless()
        NSAccessibility.post(element: panel, notification: .announcementRequested, userInfo: [
            .announcement: String(localized: "The desk will move to \(targetName) shortly"),
            .priority: NSAccessibilityPriorityLevel.high.rawValue,
        ])
    }

    /// Floats above full-screen apps without taking focus, so typing or presenting goes on.
    private func makePanel() -> NSPanel {
        let panel = NSPanel(contentRect: .zero, styleMask: [.nonactivatingPanel, .titled, .fullSizeContentView], backing: .buffered, defer: true)
        panel.titleVisibility = .hidden
        panel.titlebarAppearsTransparent = true
        [.closeButton, .miniaturizeButton, .zoomButton].forEach { panel.standardWindowButton($0)?.isHidden = true }
        panel.level = .statusBar
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary]
        panel.hidesOnDeactivate = false // this app is never the active one
        panel.isMovableByWindowBackground = true
        panel.contentView = FirstClickHostingView(rootView: Warning(auto: self))
        panel.setContentSize(panel.contentView!.fittingSize)
        return panel
    }
}

/// Lets the first click on a button work although the panel is not focused.
final class FirstClickHostingView<Content: View>: NSHostingView<Content> {
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
}

struct Warning: View {
    @ObservedObject var auto: AutoController

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Label("Desk moves to \(auto.targetName) in \(auto.countdown ?? 0) s", systemImage: "arrow.up.arrow.down")
                .font(.headline.monospacedDigit())
            HStack {
                Button("Move now") { auto.moveNow() }
                if auto.canPostpone {
                    Button("Move later") { auto.postpone() }
                } else {
                    Text("Can’t postpone again").foregroundStyle(.secondary)
                }
            }
            .controlSize(.large)
        }
        .padding(16)
        .frame(width: 360, alignment: .leading)
    }
}
