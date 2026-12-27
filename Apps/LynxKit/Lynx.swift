import CLynx
import Foundation

public typealias JSON = [String: Any]

public struct LynxError: LocalizedError, Sendable {
    public let message: String
    public init(_ message: String) { self.message = message }
    public var errorDescription: String? { message }
}

public struct Picture: Sendable {
    /// 160 by 102; or 102 by 160, for a game that's held upright.
    public var width = 160, height = 102
    /// RGBA, a byte each.
    public var pixels = [UInt32](repeating: 0xFF00_0000, count: 160 * 102)
    public var number: UInt64 = 0
    public init() {}

    /// Its dots are square.
    public var aspect: Double { Double(width) / Double(height) }
}

/// How a console's to be set up. What isn't said is left to whoever's asked.
public struct Setup: Sendable, Equatable {
    /// "auto", "lynx1" or "lynx2"
    public var console: String?
    /// Which way it's turned: "auto", which goes by the game, "none", "right", "left" or "over"
    public var turn: String?
    /// The file of a boot ROM: without one, MacLynx's own is used.
    public var boot: String?
    public init(console: String? = nil, turn: String? = nil, boot: String? = nil) { (self.console, self.turn, self.boot) = (console, turn, boot) }
    /// From an agent's or an editor's arguments.
    public init(_ j: JSON) { self.init(console: j["console"] as? String, turn: j["turn"] as? String, boot: j["boot"] as? String) }
    public func or(_ o: Setup) -> Setup { Setup(console: console ?? o.console, turn: turn ?? o.turn, boot: boot ?? o.boot) }
    var json: JSON {
        var j: JSON = ["console": console ?? "auto", "turn": turn ?? "auto"]
        if let boot { j["boot"] = boot }
        return j
    }
}

/// The console's buttons, as the core numbers them. The pad's are as they are with the picture the right way up.
public struct PadButtons: OptionSet, Sendable, Hashable, Codable {
    public let rawValue: UInt16
    public init(rawValue: UInt16) { self.rawValue = rawValue }
    public static let names = ["up", "right", "down", "left", "a", "b", "option1", "option2", "pause"]
    public init?(name: String) {
        guard let i = Self.names.firstIndex(of: name.lowercased()) else { return nil }
        self.init(rawValue: 1 << UInt16(i))
    }
    public static let up = PadButtons(rawValue: 1), right = PadButtons(rawValue: 2), down = PadButtons(rawValue: 4), left = PadButtons(rawValue: 8)
    public static let a = PadButtons(rawValue: 0x10), b = PadButtons(rawValue: 0x20), option1 = PadButtons(rawValue: 0x40), option2 = PadButtons(rawValue: 0x80), pause = PadButtons(rawValue: 0x100)
}

/// A console with a game in: the Rust core's session. Not thread-safe: use it from one thread at a time.
public final class Lynx: @unchecked Sendable {
    public enum Stop: Int32 { case ran, frame, debugger }
    public static let soundRate = Double(LYNX_SOUND_RATE)
    public static let consoles = ["auto", "lynx1", "lynx2"], turns = ["auto", "none", "right", "left", "over"]

    private let s: OpaquePointer
    /// Its clocks, a second: they're what time's counted in.
    public let hz: Double
    public let refreshRate: Double

    /// A cartridge, a program, or a program's source, which is assembled.
    public init(path: String, setup: Setup = Setup()) throws {
        var error: UnsafeMutablePointer<CChar>?
        let json = String(decoding: try JSONSerialization.data(withJSONObject: setup.json.merging(["path": path]) { $1 }), as: UTF8.self)
        guard let made = lynx_new(json, &error) else { throw LynxError(Self.take(error) ?? "The console couldn’t start.") }
        s = made
        hz = lynx_hz(made)
        refreshRate = lynx_refresh_rate(made)
    }

    deinit { lynx_free(s) }

    private static func take(_ p: UnsafeMutablePointer<CChar>?) -> String? {
        guard let p else { return nil }
        defer { lynx_string_free(p) }
        return String(cString: p)
    }

    public func run(clocks: UInt64) -> Stop { Stop(rawValue: lynx_run(s, clocks)) ?? .ran }
    public var now: UInt64 { lynx_now(s) }
    /// The program's gone wrong: it's running where there's nothing.
    public var isCrashed: Bool { lynx_crashed(s) }

    public func picture() -> Picture {
        var p = Picture(), w: UInt32 = 0, h: UInt32 = 0
        guard let px = lynx_frame(s, &w, &h, &p.number), w > 0, h > 0 else { return p }
        p.width = Int(w); p.height = Int(h)
        p.pixels = Array(UnsafeBufferPointer(start: px, count: p.width * p.height))
        return p
    }

    /// What's in memory as a picture: "buffer", "drawing", "collisions", "sprites", "sprite", "palette" or "screen".
    public func picture(of what: String, _ arguments: JSON = [:]) -> (width: Int, height: Int, pixels: [UInt32])? {
        guard let json = try? JSONSerialization.data(withJSONObject: arguments) else { return nil }
        var w: UInt32 = 0, h: UInt32 = 0, n = 0
        guard let p = lynx_picture(s, what, String(decoding: json, as: UTF8.self), &w, &h, &n) else { return nil }
        defer { lynx_bytes_free(p, n) }
        let px = [UInt32](unsafeUninitializedCapacity: n / 4) { b, count in
            memcpy(b.baseAddress!, p, n / 4 * 4)
            count = n / 4
        }
        return (Int(w), Int(h), px)
    }

    /// 48 kHz, left and right.
    public func takeAudio(_ buffer: inout [Int16]) -> Int {
        buffer.withUnsafeMutableBufferPointer { lynx_audio(s, $0.baseAddress, $0.count) }
    }

    public func input(_ b: PadButtons) { lynx_input(s, b.rawValue) }

    // MARK: Commands

    private static func command(_ s: OpaquePointer?, _ name: String, _ arguments: JSON) throws -> Any {
        let json = try JSONSerialization.data(withJSONObject: arguments)
        let reply = take(lynx_command(s, name, String(decoding: json, as: UTF8.self))) ?? "{}"
        let r = try JSONSerialization.jsonObject(with: Data(reply.utf8)) as? JSON ?? [:]
        if let e = r["error"] as? String { throw LynxError(e) }
        return r["ok"] ?? NSNull()
    }

    @discardableResult
    public func command(_ name: String, _ arguments: JSON = [:]) throws -> Any { try Self.command(s, name, arguments) }
    public func object(_ name: String, _ arguments: JSON = [:]) -> JSON { (try? command(name, arguments)) as? JSON ?? [:] }
    public func list(_ name: String, _ arguments: JSON = [:]) -> [JSON] { (try? command(name, arguments)) as? [JSON] ?? [] }
    /// The few commands that don't need a console: "look", "build", "system", "buttons".
    @discardableResult
    public static func command(_ name: String, _ arguments: JSON = [:]) throws -> Any { try command(nil, name, arguments) }

    /// Memory as the processor sees it, but without setting anything off.
    public func peek(_ address: UInt32, _ count: Int) -> [UInt8] {
        var b = [UInt8](repeating: 0, count: count)
        lynx_peek(s, address, &b, count)
        return b
    }
    @discardableResult
    public func poke(_ address: UInt32, _ bytes: [UInt8]) -> Bool { lynx_poke(s, address, bytes, bytes.count) }

    /// Somewhere in memory as people write it.
    public static func hex(_ v: Any?) -> String { String(format: "$%04X", UInt32(truncatingIfNeeded: (v as? NSNumber)?.int64Value ?? 0)) }

    // MARK: States, and what's kept

    private func data(_ get: (UnsafeMutablePointer<Int>) -> UnsafeMutablePointer<UInt8>?) -> Data {
        var n = 0
        guard let p = get(&n) else { return Data() }
        defer { lynx_bytes_free(p, n) }
        return Data(bytes: p, count: n)
    }
    public func saveState() -> Data { data { lynx_save_state(s, $0) } }
    public func loadState(_ d: Data) throws {
        let e = d.withUnsafeBytes { lynx_load_state(s, $0.bindMemory(to: UInt8.self).baseAddress, $0.count) }
        if let e = Self.take(e) { throw LynxError(e) }
    }
    /// The cartridge's EEPROM, where games are saved: empty if nothing has been.
    public var ram: Data { data { lynx_ram(s, $0) } }
    @discardableResult
    public func loadRAM(_ d: Data) -> Bool {
        d.withUnsafeBytes { lynx_load_ram(s, $0.bindMemory(to: UInt8.self).baseAddress, $0.count) }
    }

    /// A moment there is to go back to, small.
    public func thumbnail(_ index: Int) -> (at: UInt64, width: Int, height: Int, pixels: [UInt32]) {
        var p = [UInt32](repeating: 0, count: Int(LYNX_THUMB_SIZE)), w: UInt32 = 0, h: UInt32 = 0
        let at = lynx_thumbnail(s, index, &p, &w, &h)
        return (at, Int(w), Int(h), p)
    }
}
