import Foundation
import LynxKit
import Observation

/// What Settings remembers.
@MainActor @Observable
final class AppSettings {
    static let shared = AppSettings()
    /// Self-tests keep their settings (and files) apart from the user's.
    nonisolated static let selfTestFolder: URL? = ProcessInfo.processInfo.environment["MACLYNX_SELFTEST"].map { URL(fileURLWithPath: $0) }
    nonisolated static var isSelfTest: Bool { selfTestFolder != nil }
    nonisolated(unsafe) static let store: UserDefaults = {
        #if os(Linux)
        guard isSelfTest else { return KeptDefaults(suiteName: nil)! }
        #else
        guard isSelfTest else { return .standard }
        #endif
        let d = UserDefaults(suiteName: "com.accidentalfish.maclynx.selftest")!
        d.removePersistentDomain(forName: "com.accidentalfish.maclynx.selftest")
        return d
    }()
    /// Application Support/MacLynx.
    nonisolated static let folder: URL = {
        let base = selfTestFolder?.appendingPathComponent("Support")
            ?? URL.applicationSupportDirectory.appendingPathComponent("MacLynx")
        try? FileManager.default.createDirectory(at: base, withIntermediateDirectories: true)
        return base
    }()
    nonisolated static func folder(_ name: String) -> URL {
        let u = folder.appendingPathComponent(name)
        try? FileManager.default.createDirectory(at: u, withIntermediateDirectories: true)
        return u
    }

    private static func get<T>(_ key: String, _ or: T) -> T { store.object(forKey: key) as? T ?? or }
    private static func set(_ key: String, _ v: Any?) { store.set(v, forKey: key) }

    var displayStyle = DisplayStyle(rawValue: get("displayStyle", "")) ?? .lcd { didSet { Self.set("displayStyle", displayStyle.rawValue) } }
    /// Colours as pale as its own screen's, and not as the game mixed them.
    var paleColours = get("paleColours", false) { didSet { Self.set("paleColours", paleColours) } }
    var volume = get("volume", 0.8) { didSet { Self.set("volume", volume) } }
    var muted = get("muted", false) { didSet { Self.set("muted", muted) } }
    /// Which console it is, and which way it's turned: "auto" goes by the game.
    var console = get("console", "auto") { didSet { Self.set("console", console) } }
    var turn = get("turn", "auto") { didSet { Self.set("turn", turn) } }
    /// Whether to use the user's own boot ROM, if they've added one.
    var usesBootRom = get("usesBootRom", true) { didSet { Self.set("usesBootRom", usesBootRom) } }
    var setup: Setup { Setup(console: console, turn: turn, boot: usesBootRom ? bootRom?.path : nil) }
    var rewindEnabled = get("rewind", true) { didSet { Self.set("rewind", rewindEnabled) } }
    var pauseInBackground = get("pauseInBackground", false) { didSet { Self.set("pauseInBackground", pauseInBackground) } }
    var servesAgents = get("servesAgents", true) { didSet { Self.set("servesAgents", servesAgents) } }
    var recentGames: [String] = get("recentGames", []) { didSet { Self.set("recentGames", recentGames) } }
    var keyMap: [UInt16: KeyAction] = KeyAction.load() { didSet { KeyAction.save(keyMap) } }

    func remember(_ game: URL) {
        recentGames = Array(([game.path] + recentGames.filter { $0 != game.path }).prefix(12))
    }

    // MARK: The boot ROM

    private static var bootFile: URL { folder("Boot ROM").appendingPathComponent("lynxboot.img") }
    /// The user's own, if they've added it.
    var bootRom: URL? { FileManager.default.fileExists(atPath: Self.bootFile.path) ? Self.bootFile : nil }
    /// What the core makes of a file: its "name", whether it's "known", and whether it's "valid" at all.
    static func look(_ u: URL) throws -> JSON {
        guard let r = try Lynx.command("system", ["path": u.path]) as? JSON, r["valid"] as? Bool == true else { throw LynxError("“\(u.lastPathComponent)” isn’t a Lynx boot ROM: it’s 512 bytes.") }
        return r
    }
    /// Keeps a copy of a boot ROM, and uses it.
    func addBootRom(_ u: URL) throws {
        _ = try Self.look(u)
        try Data(contentsOf: u).write(to: Self.bootFile, options: .atomic)
        usesBootRom = true
    }
    func removeBootRom() { try? FileManager.default.removeItem(at: Self.bootFile) }

    /// Something that comes with the app: in its Resources, or in the source tree's.
    nonisolated static func resource(_ name: String) -> URL? {
        #if os(Linux)
        Files.shared(name, source: "resources/" + name)
        #else
        [Bundle.main.resourceURL, URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../../resources").standardized]
            .compactMap { $0?.appendingPathComponent(name) }.first { FileManager.default.fileExists(atPath: $0.path) }
        #endif
    }
}

enum DisplayStyle: String, CaseIterable, Identifiable {
    case sharp, smooth, lcd
    var id: Self { self }
    var name: String {
        switch self {
        case .sharp: "Sharp Pixels"
        case .smooth: "Smooth"
        case .lcd: "LCD"
        }
    }
}
