import LynxKit
import CGtk
import CSDL3
import Foundation
import Observation

/// The keyboard and the computer's game controllers (through SDL), as the console's buttons.
@MainActor @Observable
final class InputCenter {
    static let shared = InputCenter()
    @ObservationIgnored private var keys: Set<UInt16> = []
    @ObservationIgnored private weak var host: EmulatorHost?
    @ObservationIgnored private var pads: [(id: SDL_JoystickID, pad: OpaquePointer)] = []
    /// What the controllers call themselves.
    private(set) var names: [String] = []

    private init() {
        guard SDL.controllers else { return }
        // SDL's events, looked for often enough for a controller.
        g_timeout_add(8, { _ in MainActor.assumeIsolated { InputCenter.shared.look() }; return 1 }, nil)
    }

    private func look() {
        var e = SDL_Event(), changed = false
        while SDL_PollEvent(&e) {
            switch SDL_EventType(rawValue: e.type) {
            case SDL_EVENT_GAMEPAD_ADDED:
                if let p = SDL_OpenGamepad(e.gdevice.which) { pads.append((e.gdevice.which, p)) }
                refresh()
            case SDL_EVENT_GAMEPAD_REMOVED:
                if let i = pads.firstIndex(where: { $0.id == e.gdevice.which }) { SDL_CloseGamepad(pads.remove(at: i).pad) }
                refresh()
            case SDL_EVENT_GAMEPAD_AXIS_MOTION, SDL_EVENT_GAMEPAD_BUTTON_DOWN, SDL_EVENT_GAMEPAD_BUTTON_UP: changed = true
            default: break
            }
        }
        if changed { update() }
    }
    private func refresh() {
        names = pads.map { SDL_GetGamepadName($0.pad).map { String(cString: $0) } ?? "Controller" }
        update()
    }

    func attach(_ h: EmulatorHost?) { host = h; update() }

    func key(_ code: UInt16, down: Bool) -> Bool {
        guard AppSettings.shared.keyMap[code] != nil else { return false }
        if down { keys.insert(code) } else { keys.remove(code) }
        update()
        return true
    }
    func releaseKeys() { keys.removeAll(); update() }

    /// (There's one player to a console, so any controller will do.)
    func update() {
        let map = AppSettings.shared.keyMap
        var b: PadButtons = []
        for k in keys { if let a = map[k] { b.insert(a.button) } }
        for c in pads { b.insert(read(c.pad)) }
        host?.setInput(b)
    }

    private func axis(_ p: OpaquePointer, _ a: SDL_GamepadAxis) -> Double {
        let v = Double(SDL_GetGamepadAxis(p, a)) / 32767
        return abs(v) < 0.12 ? 0 : max(-1, v)
    }
    private func read(_ p: OpaquePointer) -> PadButtons {
        // By where they are, and not what they're called. A's the outer one, as it is on the console.
        let buttons: [(SDL_GamepadButton, PadButtons)] = [
            (SDL_GAMEPAD_BUTTON_SOUTH, .b), (SDL_GAMEPAD_BUTTON_EAST, .a), (SDL_GAMEPAD_BUTTON_WEST, .b), (SDL_GAMEPAD_BUTTON_NORTH, .a),
            (SDL_GAMEPAD_BUTTON_LEFT_SHOULDER, .option1), (SDL_GAMEPAD_BUTTON_RIGHT_SHOULDER, .option2), (SDL_GAMEPAD_BUTTON_START, .pause),
            (SDL_GAMEPAD_BUTTON_DPAD_UP, .up), (SDL_GAMEPAD_BUTTON_DPAD_DOWN, .down), (SDL_GAMEPAD_BUTTON_DPAD_LEFT, .left), (SDL_GAMEPAD_BUTTON_DPAD_RIGHT, .right),
        ]
        var held: PadButtons = []
        for (b, x) in buttons where SDL_GetGamepadButton(p, b) { held.insert(x) }
        if axis(p, SDL_GAMEPAD_AXIS_LEFT_TRIGGER) > 0.5 { held.insert(.option1) }
        if axis(p, SDL_GAMEPAD_AXIS_RIGHT_TRIGGER) > 0.5 { held.insert(.option2) }
        let x = axis(p, SDL_GAMEPAD_AXIS_LEFTX), y = axis(p, SDL_GAMEPAD_AXIS_LEFTY)
        if x < -0.5 { held.insert(.left) }
        if x > 0.5 { held.insert(.right) }
        if y < -0.5 { held.insert(.up) }
        if y > 0.5 { held.insert(.down) }
        return held
    }
}
