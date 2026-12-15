import CoreBluetooth
import os

final class Desk: NSObject, ObservableObject, CBCentralManagerDelegate, CBPeripheralDelegate {
    @Published private(set) var height: Int?
    @Published private(set) var status = String(localized: "Starting Bluetooth …") {
        didSet { if status != oldValue { log.notice("\(self.status, privacy: .public)") } }
    }

    private static func uuid(_ id: String) -> CBUUID { CBUUID(string: "99FA\(id)-338A-1024-8A49-009C0215F78A") }
    private let control = uuid("0001"), command = uuid("0002"), dpg = uuid("0011")
    private let position = uuid("0021"), reference = uuid("0031")

    private let log = Logger(subsystem: "io.github.fbnystn.deskshift", category: "desk")
    private var central: CBCentralManager!
    private var peripheral: CBPeripheral?
    private var characteristics: [CBUUID: CBCharacteristic] = [:]
    private var speed = 0
    private var timer: Timer?

    var isReady: Bool { height != nil && characteristics[command] != nil && characteristics[reference] != nil }

    override init() {
        super.init()
        central = CBCentralManager(delegate: self, queue: nil)
    }

    // MARK: Moving

    func move(to target: Int) {
        guard isReady else { return }
        stop()
        write([0xFE, 0x00], to: command) // wake up
        write([0xFF, 0x00], to: command) // the desk only accepts a target height after a stop
        var move = Move(target: target)
        drive(every: 0.1) { [unowned self] in
            guard let height, !move.isFinished(height: height, speed: speed) else { return false }
            write([UInt8](targetBytes(target)), to: reference)
            if let c = characteristics[position] { peripheral?.readValue(for: c) }
            return true
        }
    }

    /// Runs until `stop()`.
    func hold(up: Bool) {
        guard isReady else { return }
        stop()
        drive(every: 0.4) { [unowned self] in
            write([up ? 0x47 : 0x46, 0x00], to: command)
            return true
        }
    }

    func stop() {
        timer?.invalidate()
        timer = nil
        write([0xFF, 0x00], to: command)
        write([0x01, 0x80], to: reference)
    }

    /// The desk halts by itself when commands stop coming, so a crash or lost connection ends the move.
    private func drive(every interval: TimeInterval, _ step: @escaping () -> Bool) {
        let deadline = Date().addingTimeInterval(30) // full travel takes about 20 s
        let timer = Timer(timeInterval: interval, repeats: true) { [weak self] _ in
            if Date() > deadline || !step() { self?.stop() }
        }
        self.timer = timer
        RunLoop.main.add(timer, forMode: .common) // keeps firing while a mouse button is held
        timer.fire()
    }

    private func write(_ bytes: [UInt8], to id: CBUUID) {
        guard let c = characteristics[id] else { return }
        peripheral?.writeValue(Data(bytes), for: c, type: c.properties.contains(.write) ? .withResponse : .withoutResponse)
    }

    // MARK: Connection

    func reconnect() {
        if let peripheral { central.cancelPeripheralConnection(peripheral) }
        reset()
        search()
    }

    private func reset() {
        timer?.invalidate()
        timer = nil
        peripheral = nil
        characteristics = [:]
        height = nil
        speed = 0
    }

    // shortcut: takes the first desk found, remember its identifier if several are in range
    private func search() {
        guard central.state == .poweredOn else { return }
        status = String(localized: "Looking for desk …")
        if let known = central.retrieveConnectedPeripherals(withServices: [control]).first {
            connect(known)
        } else {
            central.scanForPeripherals(withServices: [control])
        }
    }

    private func connect(_ p: CBPeripheral) {
        central.stopScan()
        peripheral = p
        p.delegate = self
        status = String(localized: "Connecting to desk …")
        central.connect(p)
    }

    func centralManagerDidUpdateState(_ central: CBCentralManager) {
        reset()
        switch central.state {
        case .poweredOn: search()
        case .unauthorized: status = String(localized: "Allow Bluetooth in System Settings under Privacy & Security")
        case .poweredOff: status = String(localized: "Bluetooth is turned off")
        default: status = String(localized: "Bluetooth is not available")
        }
    }

    func centralManager(_ central: CBCentralManager, didDiscover p: CBPeripheral, advertisementData: [String: Any], rssi: NSNumber) {
        if peripheral == nil { connect(p) }
    }

    func centralManager(_ central: CBCentralManager, didConnect p: CBPeripheral) {
        p.discoverServices(nil)
    }

    func centralManager(_ central: CBCentralManager, didFailToConnect p: CBPeripheral, error: Error?) { lost(p, error) }
    func centralManager(_ central: CBCentralManager, didDisconnectPeripheral p: CBPeripheral, error: Error?) { lost(p, error) }

    private func lost(_ p: CBPeripheral, _ error: Error?) {
        guard p == peripheral else { return } // already replaced by reconnect()
        log.notice("Disconnected: \(error?.localizedDescription ?? "-", privacy: .public)")
        reset()
        status = String(localized: "Disconnected")
        DispatchQueue.main.asyncAfter(deadline: .now() + 2) { [weak self] in
            if self?.peripheral == nil { self?.search() }
        }
    }

    func peripheral(_ p: CBPeripheral, didDiscoverServices error: Error?) {
        p.services?.forEach { p.discoverCharacteristics(nil, for: $0) }
    }

    func peripheral(_ p: CBPeripheral, didDiscoverCharacteristicsFor service: CBService, error: Error?) {
        for c in service.characteristics ?? [] {
            characteristics[c.uuid] = c
            if c.uuid == position {
                p.setNotifyValue(true, for: c)
                p.readValue(for: c)
            }
            if c.uuid == dpg { // newer Linak controllers ignore commands without this
                write([0x7F, 0x86, 0x00], to: dpg)
                write([0x7F, 0x86, 0x80] + [UInt8](0x01...0x11), to: dpg)
            }
        }
    }

    func peripheral(_ p: CBPeripheral, didUpdateValueFor c: CBCharacteristic, error: Error?) {
        guard c.uuid == position else { return }
        if let error {
            log.error("Read: \(error.localizedDescription, privacy: .public)")
            status = String(localized: "Hold the Bluetooth button on the desk, then reconnect")
        } else if let sample = c.value.flatMap(parseSample) {
            height = sample.height
            speed = sample.speed
            status = String(localized: "Connected")
        }
    }

    func peripheral(_ p: CBPeripheral, didWriteValueFor c: CBCharacteristic, error: Error?) {
        if let error { log.error("Write \(c.uuid, privacy: .public): \(error.localizedDescription, privacy: .public)") }
    }
}
