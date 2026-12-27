import GameController
import LynxKit
import SwiftUI
import UniformTypeIdentifiers

struct SettingsView: View {
    var body: some View {
        TabView {
            Tab("General", systemImage: "gearshape") { GeneralSettings() }
            Tab("Picture & Sound", systemImage: "display") { PictureSettings() }
            Tab("Controls", systemImage: "gamecontroller") { ControllerSettings() }
            Tab("Boot ROM", systemImage: "memorychip") { BootRomView() }
        }
        .frame(width: 580)
    }
}

private struct GeneralSettings: View {
    @State private var s = AppSettings.shared
    @AppStorage(LaunchScreen.key, store: AppSettings.store) private var launch = LaunchScreen.preference
    var body: some View {
        Form {
            Picker("When MacLynx opens, show", selection: $launch) { ForEach(LaunchScreen.allCases) { Text($0.title).tag($0) } }
            Section("Console") {
                Picker(selection: $s.console) { Text("Whichever suits").tag("auto"); Text("Lynx I").tag("lynx1"); Text("Lynx II").tag("lynx2") } label: { Text("Console"); Text("The second one has stereo sound. They’re otherwise the same to a game.") }
                    .onChange(of: s.console) { Machine.shared.setupChanged() }
                Picker(selection: $s.turn) { Text("As the game says").tag("auto"); Text("Not turned").tag("none"); Text("To the right").tag("right"); Text("To the left").tag("left"); Text("Upside down").tag("over") } label: { Text("Turn the picture"); Text("For games played with the console on its end. The D-pad turns with it. Changing either of these starts the game again.") }
                    .onChange(of: s.turn) { Machine.shared.setupChanged() }
            }
            Section("Running") {
                Toggle(isOn: $s.rewindEnabled) { Text("Rewind"); Text("Keeps the last minute, to go back to and for the debugger’s backwards steps.") }.onChange(of: s.rewindEnabled) { Machine.shared.optionsChanged() }
                Toggle("Pause when MacLynx is in the background", isOn: $s.pauseInBackground)
            }
            Section("AI Agents") {
                Toggle(isOn: $s.servesAgents) { Text("Let agents attach"); Text("Programs on this Mac, run by you, can work the console with MCP. Changes when MacLynx next opens.") }
            }
        }.formStyle(.grouped).fixedSize(horizontal: false, vertical: true)
    }
}

struct PictureSettings: View {
    @State private var s = AppSettings.shared
    var body: some View {
        Form {
            Section("Picture") {
                Picker("Style", selection: $s.displayStyle) { ForEach(DisplayStyle.allCases) { Text($0.name).tag($0) } }.pickerStyle(.segmented)
                Toggle(isOn: $s.paleColours) { Text("Pale colours"); Text("About as washed out as they were on its own screen, with the lamp behind it.") }
            }
            Section("Sound") {
                Slider(value: $s.volume, in: 0...1) { Text("Volume") } minimumValueLabel: { Image(systemName: "speaker") } maximumValueLabel: { Image(systemName: "speaker.wave.3") }
                    .onChange(of: s.volume) { Machine.shared.applyVolume() }
                Toggle("Mute", isOn: $s.muted).onChange(of: s.muted) { Machine.shared.applyVolume() }
            }
        }.formStyle(.grouped).fixedSize(horizontal: false, vertical: true)
    }
}

struct ControllerSettings: View {
    @State private var s = AppSettings.shared
    @State private var waiting: KeyAction?
    @State private var monitor: Any?
    @State private var connected: [String] = []
    private let columns = [GridItem(.flexible(), spacing: 20), GridItem(.flexible())]

    var body: some View {
        Form {
            Section {
                LabeledContent("Connected", value: connected.isEmpty ? "None: use the keyboard" : connected.joined(separator: ", "))
            } header: { Text("Controllers") } footer: { Text("Any controller that works with your Mac works here. The shoulders are Option 1 and Option 2, and Menu is Pause. Up is always up, whichever way the console’s held.").foregroundStyle(.secondary) }
            Section {
                LazyVGrid(columns: columns, spacing: 6) {
                    ForEach(KeyAction.allCases) { a in
                        HStack {
                            Text(a.name)
                            Spacer()
                            Button(waiting == a ? "Press a key…" : keys(a)) { wait(a) }.frame(minWidth: 90).foregroundStyle(waiting == a ? Color.accentColor : .primary)
                        }.font(.callout)
                    }
                }
            } header: { HStack { Text("Keyboard"); Spacer(); Button("Restore Defaults") { s.keyMap = KeyAction.standard } } } footer: { Text("Delete clears a key.").foregroundStyle(.secondary) }
        }
        .formStyle(.grouped).frame(height: 470)
        .onAppear { list() }
        .onReceive(NotificationCenter.default.publisher(for: .GCControllerDidConnect)) { _ in list() }
        .onReceive(NotificationCenter.default.publisher(for: .GCControllerDidDisconnect)) { _ in list() }
        .onDisappear { stop() }
    }
    private func list() { connected = GCController.controllers().map { $0.vendorName ?? "Controller" } }
    private func keys(_ a: KeyAction) -> String {
        let k = s.keyMap.filter { $0.value == a }.keys.sorted().map(KeyAction.keyName)
        return k.isEmpty ? "—" : k.joined(separator: ", ")
    }
    private func wait(_ a: KeyAction) {
        stop()
        waiting = a
        monitor = NSEvent.addLocalMonitorForEvents(matching: [.keyDown, .flagsChanged]) { e in
            if e.type == .flagsChanged, e.modifierFlags.isDisjoint(with: [.shift, .control, .option]) { return e }
            var m = s.keyMap.filter { $0.value != a }
            if e.keyCode != 51 { m[e.keyCode] = a }
            if e.keyCode != 53 { s.keyMap = m }
            stop()
            return nil
        }
    }
    private func stop() { if let monitor { NSEvent.removeMonitor(monitor) }; monitor = nil; waiting = nil }
}

/// The console's own boot ROM, for those who have one.
struct BootRomView: View {
    @State private var s = AppSettings.shared
    @State private var name: String?
    @State private var error: String?
    var body: some View {
        Form {
            Section {
                LabeledContent("Yours", value: name ?? "Not added")
                Toggle(isOn: $s.usesBootRom) { Text("Use it"); Text("Otherwise cartridges are started by MacLynx’s own, which can’t read an encrypted start.") }
                    .disabled(name == nil).onChange(of: s.usesBootRom) { Machine.shared.bootRomChanged() }
                HStack {
                    Button(name == nil ? "Add a Boot ROM…" : "Change It…") { Self.choose { error = $0; look() } }
                    if name != nil { Button("Remove") { s.removeBootRom(); look(); Machine.shared.bootRomChanged() } }
                }
                if let error { Text(error).foregroundStyle(.red) }
            } header: { Text("Boot ROM") } footer: {
                Text("A Lynx starts a cartridge with 512 bytes of its own, which decrypt the cartridge’s first few hundred. That ROM is Atari’s, so it isn’t included, and MacLynx’s own doesn’t do its decryption. Every game that was sold needs it, and so does some homebrew made as a cartridge. Homebrew programs (.o files), and cartridges that start with one of the free loaders, don’t.\n\nIf you have a Lynx, you can copy its ROM to a file (it’s usually called lynxboot.img) and add it here. It stays on this Mac. Adding it starts the game again.").foregroundStyle(.secondary)
            }
        }
        .formStyle(.grouped).fixedSize(horizontal: false, vertical: true)
        .onAppear { look() }
        .dropDestination(for: URL.self) { u, _ in if let f = u.first { Self.add(f) { error = $0; look() } }; return true }
    }
    private func look() { name = s.bootRom.flatMap { try? AppSettings.look($0) }?["name"] as? String }
    /// Asks for one, and uses it. Says what's wrong with it, if anything is.
    static func choose(_ done: (String?) -> Void) {
        let p = NSOpenPanel()
        p.message = "Choose your Lynx’s boot ROM: a file of 512 bytes, usually called lynxboot.img"
        if p.runModal() == .OK, let u = p.url { add(u, done) }
    }
    private static func add(_ u: URL, _ done: (String?) -> Void) {
        do { try AppSettings.shared.addBootRom(u); Machine.shared.bootRomChanged(); done(nil) } catch { done(error.localizedDescription) }
    }
}
