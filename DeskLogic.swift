import Foundation

/// Heights are kept as the desk sends them: 0.1 mm steps above its lowest position (62 cm).
let heightRange = 0...6500

func centimeters(_ height: Int) -> String { "\(Int((62 + Double(height) / 100).rounded())) cm" }

func parseSample(_ data: Data) -> (height: Int, speed: Int)? {
    let b = [UInt8](data)
    guard b.count == 4 else { return nil }
    return (Int(b[0]) | Int(b[1]) << 8, Int(Int16(bitPattern: UInt16(b[2]) | UInt16(b[3]) << 8)))
}

func targetBytes(_ height: Int) -> Data {
    let h = min(max(height, heightRange.lowerBound), heightRange.upperBound)
    return Data([UInt8(h & 0xFF), UInt8(h >> 8)])
}

/// Decides after each sample whether a move to `target` is over.
struct Move {
    let target: Int
    private var closest = Int.max
    private var idle = 0

    init(target: Int) { self.target = target }

    mutating func isFinished(height: Int, speed: Int) -> Bool {
        let distance = abs(height - target)
        closest = min(closest, distance)
        // The desk backs off when it hits something; never push against that again.
        if distance > closest + 50 { return true }
        idle = speed == 0 ? idle + 1 : 0
        return idle >= (distance < 50 ? 3 : 20)
    }
}

/// Moves the desk to the other position when its height has not changed much for a while.
struct AutoSwitch {
    static let bigChange = 2000 // 20 cm; anything less is a correction
    static let warning: TimeInterval = 60
    static let postponement: TimeInterval = 600
    static let away: TimeInterval = 180

    var sitting = -1
    var standing = -1
    var sitTime: TimeInterval = 45 * 60
    var standTime: TimeInterval = 20 * 60
    private(set) var warningEnds: Date?
    private(set) var canPostpone = true
    private var anchor: Int?
    private var since = Date.distantPast
    private var lastTick = Date.distantPast
    private var postponedUntil: Date?

    func target(for height: Int) -> Int { abs(height - sitting) <= abs(height - standing) ? standing : sitting }

    /// Call about once a second. Returns the height to move to once the warning has run out.
    mutating func update(now: Date, height: Int, idle: TimeInterval) -> Int? {
        defer { lastTick = now }
        guard sitting >= 0, standing >= 0, let anchor, abs(height - anchor) < Self.bigChange, idle < Self.away,
              now.timeIntervalSince(lastTick) < 10 // a gap means the Mac slept or the desk was disconnected
        else {
            restart(now, height)
            return nil
        }
        let target = target(for: height)
        let warnAt = postponedUntil ?? since + (target == standing ? sitTime : standTime) - Self.warning
        guard now >= warnAt else { return nil }
        let ends = warningEnds ?? now + Self.warning
        warningEnds = ends
        guard now >= ends else { return nil }
        restart(now, height)
        return target
    }

    mutating func postpone(now: Date) {
        guard canPostpone, warningEnds != nil else { return }
        canPostpone = false
        warningEnds = nil
        postponedUntil = now + Self.postponement
    }

    mutating func moveNow(now: Date) {
        if warningEnds != nil { warningEnds = now }
    }

    private mutating func restart(_ now: Date, _ height: Int) {
        anchor = height
        since = now
        warningEnds = nil
        canPostpone = true
        postponedUntil = nil
    }
}
