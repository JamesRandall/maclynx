import LynxKit
import CGtk
import Foundation

@MainActor
enum SettingsWindow {
    private static var s: AppSettings { .shared }
    private static var m: Machine { .shared }
    private(set) static var open: Dialog?

    static func show() { show("general") }
    static func show(_ page: String) {
        if open != nil { return }
        let pages = ViewStack().add(general(), name: "general", title: "General", icon: "preferences-system-symbolic")
            .add(picture(), name: "picture", title: "Picture & Sound", icon: "video-display-symbolic")
            .add(controllers(), name: "controls", title: "Controls", icon: "input-gaming-symbolic").add(BootRom.page(), name: "boot", title: "Boot ROM", icon: "application-x-firmware-symbolic")
        pages.visible = page
        let d = Dialog(title: "Preferences", content: ToolbarView(content: pages).top(HeaderBar(title: pages.switcher(narrow: true))), width: 740, height: 620)
        open = d
        d.onClosed { open = nil }
        d.present(over: Ask.parent)
    }

    /// A switch for a setting, that follows it wherever it's changed.
    static func toggle(_ title: String, _ about: String? = nil, _ path: ReferenceWritableKeyPath<AppSettings, Bool>, _ then: @escaping () -> Void = {}) -> SwitchRow {
        let r = SwitchRow(title, subtitle: about, isOn: s[keyPath: path]) { if s[keyPath: path] != $0 { s[keyPath: path] = $0; then() } }
        r.track { r.isOn = s[keyPath: path] }
        return r
    }
    static func pick<T: Equatable>(_ title: String, _ about: String? = nil, _ all: [(T, String)], _ path: ReferenceWritableKeyPath<AppSettings, T>, _ then: @escaping () -> Void = {}) -> ComboRow {
        let r = ComboRow(title, subtitle: about, items: all.map(\.1), selected: all.firstIndex { $0.0 == s[keyPath: path] } ?? 0) { if s[keyPath: path] != all[$0].0 { s[keyPath: path] = all[$0].0; then() } }
        linux_preferences_combo_row_full_labels(cast(r.widget))
        r.track { r.selected = all.firstIndex { $0.0 == s[keyPath: path] } ?? 0 }
        return r
    }
    private static func general() -> Widget {
        let all = LaunchScreen.allCases
        return PreferencesPage {
            PreferencesGroup {
                ComboRow("When \(App.name) opens, show", items: all.map(\.title), selected: all.firstIndex(of: LaunchScreen.preference) ?? 0) { AppSettings.store.set(all[$0].rawValue, forKey: LaunchScreen.key) }
                Updates.row()
            }
            PreferencesGroup(title: "Console") {
                pick("Console", "The second one has stereo sound. They’re otherwise the same to a game.", consoles, \.console) { m.setupChanged() }
                pick("Turn the picture", "For games played with the console on its end. The D-pad turns with it. Changing either of these starts the game again.", turns, \.turn) { m.setupChanged() }
            }
            PreferencesGroup(title: "Running") {
                toggle("Rewind", "Keeps the last minute, to go back to and for the debugger’s backwards steps.", \.rewindEnabled) { m.optionsChanged() }
                toggle("Pause when \(App.name) is in the background", nil, \.pauseInBackground)
            }
            PreferencesGroup(title: "AI Agents") {
                toggle("Let agents attach", "Programs on this computer, run by you, can work the console with MCP. Changes when \(App.name) next opens.", \.servesAgents)
            }
        }
    }

    static let consoles = [("auto", "Whichever suits"), ("lynx1", "Lynx I"), ("lynx2", "Lynx II")]
    static let turns = [("auto", "As the game says"), ("none", "Not turned"), ("right", "To the right"), ("left", "To the left"), ("over", "Upside down")]

    private static func picture() -> Widget {
        let volume = Scale(value: s.volume, range: 0...1, step: 0.05) { s.volume = $0; m.applyVolume() }.drawValue(false).size(width: 240).accessibleLabel("Volume")
        return PreferencesPage {
            PreferencesGroup(title: "Picture") {
                pick("Style", nil, DisplayStyle.allCases.map { ($0, $0.name) }, \.displayStyle)
                toggle("Pale colours", "About as washed out as they were on its own screen, with the lamp behind it.", \.paleColours)
            }
            PreferencesGroup(title: "Sound") {
                ActionRow("Volume").suffix(volume)
                toggle("Mute", nil, \.muted) { m.applyVolume() }
            }
        }
    }

    private static func controllers() -> Widget {
        let connected = ActionRow("Connected")
        connected.track { let n = InputCenter.shared.names; connected.subtitle = n.isEmpty ? "None: use the keyboard" : n.joined(separator: ", ") }
        return PreferencesPage {
            PreferencesGroup(title: "Controllers", description: "Any controller that works with your computer works here. The shoulders are Option 1 and Option 2, and Start is Pause. Up is always up, whichever way the console’s held.") { connected }
            PreferencesGroup(title: "Keyboard", description: "Click a key to change it. Backspace clears it, and Esc leaves it as it was.") { KeyRows.make(KeyAction.allCases) }.headerSuffix(Button("Restore Defaults") { s.keyMap = KeyAction.standard }.style("flat"))
        }
    }
}

/// Which keys do what, to change.
@MainActor
enum KeyRows {
    private static var s: AppSettings { .shared }
    static func make(_ all: [KeyAction]) -> [Widget] { all.map(row) }
    private static func row(_ a: KeyAction) -> Widget {
        let b = Button().align(vertical: GTK_ALIGN_CENTER).size(width: 130)
        var waiting = false
        func label() {
            let k = s.keyMap.filter { $0.value == a }.keys.sorted().map(KeyAction.keyName)
            b.label = waiting ? "Press a key…" : k.isEmpty ? "—" : k.joined(separator: ", ")
        }
        b.track { label() }
        b.onClicked { waiting = true; b.grabFocus(); label() }
        let keys = KeyController()
        keys.phase(GTK_PHASE_CAPTURE)
        keys.onPressed { _, code, _ in
            guard waiting, let k = PCKeys.macCode(code) else { return false }
            waiting = false
            var m = s.keyMap.filter { $0.value != a }
            if k != 51 { m[k] = a }
            if k != 53 { s.keyMap = m }
            label()
            return true
        }
        b.add(keys)
        let focus = FocusController()
        focus.onLeave { waiting = false; label() }
        b.add(focus)
        return ActionRow(a.name).suffix(b)
    }
}

/// The console's own boot ROM, for those who have one.
@MainActor
enum BootRom {
    private static var s: AppSettings { .shared }
    static func page() -> Widget {
        let yours = ActionRow("Yours"), wrong = Label("", style: "error").xalign(0).wrap().margin(top: 8)
        let use = SettingsWindow.toggle("Use it", "Otherwise cartridges are started by \(App.name)’s own, which can’t read an encrypted start.", \.usesBootRom) { Machine.shared.bootRomChanged() }
        let change = Button("").align(vertical: GTK_ALIGN_CENTER), remove = Button("Remove").align(vertical: GTK_ALIGN_CENTER)
        func look() {
            let name = s.bootRom.flatMap { try? AppSettings.look($0) }?["name"] as? String
            yours.subtitle = name ?? "Not added"
            change.label = name == nil ? "Add a Boot ROM…" : "Change It…"
            use.isEnabled = name != nil
            remove.isVisible = name != nil
        }
        func done(_ e: String?) { wrong.isVisible = e != nil; wrong.text = e ?? ""; look() }
        change.onClicked { choose(done) }
        remove.onClicked { s.removeBootRom(); done(nil); Machine.shared.bootRomChanged() }
        done(nil)
        let about = "A Lynx starts a cartridge with 512 bytes of its own, which decrypt the cartridge’s first few hundred. That ROM is Atari’s, so it isn’t included, and \(App.name)’s own doesn’t do its decryption. Every game that was sold needs it, and so does some homebrew made as a cartridge. Homebrew programs (.o files), and cartridges that start with one of the free loaders, don’t.\n\nIf you have a Lynx, you can copy its ROM to a file (it’s usually called lynxboot.img) and add it here. It stays on this computer. Adding it starts the game again."
        let page = PreferencesPage {
            PreferencesGroup(title: "Boot ROM") { yours.suffix(remove).suffix(change); use; wrong }
            PreferencesGroup { Label(about, style: "dim-label").xalign(0).wrap() }
        }
        page.onDropFiles { u, _, _ in if let f = u.first { add(f, done) }; return true }
        return page
    }
    /// Asks for one, and uses it. Says what's wrong with it, if anything is.
    static func choose(_ done: @escaping @MainActor (String?) -> Void) {
        Platform.choose([], "Choose your Lynx’s boot ROM: a file of 512 bytes, usually called lynxboot.img") { add($0, done) }
    }
    private static func add(_ u: URL, _ done: (String?) -> Void) {
        do { try s.addBootRom(u); Machine.shared.bootRomChanged(); done(nil) } catch { done(error.localizedDescription) }
    }
}
