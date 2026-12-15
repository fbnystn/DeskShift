import Foundation

@main struct Tests {
    static func check(_ ok: Bool, _ name: String) {
        if !ok { print("FEHLER: \(name)"); exit(1) }
    }
    static func main() {
        check(centimeters(0) == "62 cm" && centimeters(6500) == "127 cm", "Höhe in cm")
        let s = parseSample(Data([0xB0, 0x04, 0x9C, 0xFF]))
        check(s?.height == 1200 && s?.speed == -100, "Messwert lesen")
        check(parseSample(Data([1, 2])) == nil, "kaputter Messwert")
        check(targetBytes(1200) == Data([0xB0, 0x04]), "Zielhöhe")
        check(targetBytes(9999) == targetBytes(6500) && targetBytes(-5) == targetBytes(0), "Grenzen")

        var arrive = Move(target: 1000)
        check(!arrive.isFinished(height: 0, speed: 0), "Anlaufen")
        check(!arrive.isFinished(height: 500, speed: 300), "Fahren")
        check(!arrive.isFinished(height: 998, speed: 0), "kurz still")
        check(!arrive.isFinished(height: 998, speed: 0), "kurz still")
        check(arrive.isFinished(height: 998, speed: 0), "angekommen")

        var blocked = Move(target: 0)
        check(!blocked.isFinished(height: 3000, speed: -300), "fährt runter")
        check(blocked.isFinished(height: 3100, speed: 300), "Hindernis: Tisch weicht zurück")

        var stuck = Move(target: 5000)
        let ticks = (1...30).first { _ in stuck.isFinished(height: 100, speed: 0) }
        check(ticks == 20, "bewegt sich nicht")
        autoSwitchTests()
        print("Tests OK")
    }

    static func t(_ s: Int) -> Date { Date(timeIntervalSince1970: Double(s)) }

    static func auto() -> AutoSwitch {
        var a = AutoSwitch()
        a.sitting = 1200 // 74 cm
        a.standing = 5000 // 112 cm
        return a
    }

    /// Ticks once a second; returns when and where the desk would move.
    static func run(_ a: inout AutoSwitch, _ times: ClosedRange<Int>, height: Int = 1200, idle: Double = 0) -> (Int, Int)? {
        for s in times {
            if let target = a.update(now: t(s), height: height, idle: idle) { return (s, target) }
        }
        return nil
    }

    static func autoSwitchTests() {
        var sit = auto()
        check(run(&sit, 0...2639) == nil && sit.warningEnds == nil, "noch keine Warnung")
        check(run(&sit, 2640...2640) == nil && sit.warningEnds == t(2700), "Warnung 60 s vorher")
        let up = run(&sit, 2641...4000)
        check(up?.0 == 2700 && up?.1 == 5000, "nach 45 min auf Stehen")
        check(sit.warningEnds == nil, "Warnung weg nach Fahrt")

        var stand = auto()
        let down = run(&stand, 0...3000, height: 5000)
        check(down?.0 == 1200 && down?.1 == 1200, "nach 20 min auf Sitzen")

        var small = auto()
        _ = run(&small, 0...1000)
        check(run(&small, 1001...2700, height: 2900)?.0 == 2700, "17 cm sind nur Korrektur")

        var big = auto()
        _ = run(&big, 0...1000)
        let moved = run(&big, 1001...4000, height: 3300)
        check(moved?.0 == 2201 && moved?.1 == 1200, "große Änderung startet Timer neu")

        var away = auto()
        _ = run(&away, 0...999)
        check(run(&away, 1000...1000, idle: 200) == nil, "abwesend")
        check(run(&away, 1001...5000)?.0 == 3700, "abwesend: Timer neu")

        var gap = auto()
        _ = run(&gap, 0...100)
        check(run(&gap, 5000...5000) == nil, "Lücke: nicht sofort fahren")
        check(run(&gap, 5001...9000)?.0 == 7700, "Lücke: Timer neu")

        var later = auto()
        _ = run(&later, 0...2650)
        check(later.canPostpone, "verschieben erlaubt")
        later.postpone(now: t(2650))
        check(!later.canPostpone && later.warningEnds == nil, "verschoben")
        check(run(&later, 2651...3249) == nil && later.warningEnds == nil, "10 min Ruhe")
        check(run(&later, 3250...3250) == nil && later.warningEnds == t(3310), "zweite Warnung")
        later.postpone(now: t(3260))
        check(later.warningEnds == t(3310), "kein zweites Verschieben")
        check(run(&later, 3251...4000)?.0 == 3310, "fährt nach dem Verschieben")
        check(later.canPostpone, "nächste Runde darf wieder verschieben")

        var now = auto()
        _ = run(&now, 0...2650)
        now.moveNow(now: t(2650))
        check(run(&now, 2651...2651)?.1 == 5000, "jetzt fahren")

        var none = auto()
        none.standing = -1
        check(run(&none, 0...9000) == nil, "ohne Positionen nie")
    }
}
