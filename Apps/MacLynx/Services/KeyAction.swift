import LynxKit
import Foundation
#if os(macOS)
import Carbon.HIToolbox
#endif

/// What a key does.
enum KeyAction: String, CaseIterable, Identifiable, Codable {
    case up, down, left, right, a, b, option1, option2, pause
    var id: String { rawValue }
    var button: PadButtons { PadButtons(name: rawValue)! }
    var name: String {
        switch self {
        case .up, .down, .left, .right: "D-pad \(rawValue)"
        case .a, .b: "Button \(rawValue.uppercased())"
        case .option1: "Option 1"
        case .option2: "Option 2"
        case .pause: "Pause"
        }
    }

    static let standard: [UInt16: KeyAction] = {
        let l: [(Int, KeyAction)] = [
            (kVK_UpArrow, .up), (kVK_DownArrow, .down), (kVK_LeftArrow, .left), (kVK_RightArrow, .right), (kVK_ANSI_X, .a), (kVK_ANSI_Z, .b),
            (kVK_ANSI_A, .option1), (kVK_ANSI_S, .option2), (kVK_Return, .pause),
        ]
        return Dictionary(uniqueKeysWithValues: l.map { (UInt16($0.0), $0.1) })
    }()

    static func load() -> [UInt16: KeyAction] {
        guard let d = AppSettings.store.data(forKey: "keyMap"), let m = try? JSONDecoder().decode([UInt16: KeyAction].self, from: d) else { return standard }
        return m
    }
    static func save(_ m: [UInt16: KeyAction]) { AppSettings.store.set(try? JSONEncoder().encode(m), forKey: "keyMap") }
}
