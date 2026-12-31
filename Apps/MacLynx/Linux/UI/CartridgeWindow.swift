import LynxKit
import CGtk
import Foundation

/// What's in the console: what sort of thing it is, what's on it, and what's been saved.
@MainActor
enum CartridgeWindow {
    private static var m: Machine { .shared }

    static func make() -> Window {
        let bin = Bin()
        let bar = HeaderBar().end(Button(icon: "folder-symbolic") { Platform.open(Machine.savesFolder) }.tooltip("Show every game’s saves in Files"))
        let w = toolWindow("Game", 560, 720, header: bar, bin.expand())
        w.minimumSize(width: 460, height: 420)
        w.track {
            w.title = m.isOn ? m.title : "Game"
            bin.child = m.cartridge.map(page) ?? StatusPage(icon: "input-gaming-symbolic", title: "Nothing in it", description: "Open a game, and this is where to see what’s inside it.")
        }
        return w
    }

    private static func fact(_ n: String, _ v: String) -> ActionRow { ActionRow(n, subtitle: v).property().subtitleSelectable() }

    private static func page(_ c: Machine.Cartridge) -> Widget {
        let j = c.json, program = j["start"] as? String == "program"
        return PreferencesPage {
            PreferencesGroup(title: program ? "Program" : "Cartridge") {
                fact("Title", words(j["title"]).isEmpty ? "It doesn’t say" : words(j["title"]))
                if !words(j["maker"]).isEmpty { fact("Maker", words(j["maker"])) }
                fact("Kind", words(j["kind"]))
                fact("Size", size(j["romSize"] as? Int ?? 0))
                for (i, b) in (j["banks"] as? [JSON] ?? []).enumerated() { fact("Bank \(i)", "\(b["blocks"] as? Int ?? 0) blocks of \(size(b["block"] as? Int ?? 0))") }
                fact("Held", ["right": "Upright, turned to the right", "left": "Upright, turned to the left", "over": "Upside down"][words(j["turn"])] ?? "The usual way")
                fact("CRC", words(j["crc"]).uppercased())
                fact("File", c.url.lastPathComponent).suffix(Button(icon: "folder-open-symbolic") { Platform.reveal(c.url) }.style("flat").align(vertical: GTK_ALIGN_CENTER).tooltip("Show in Files"))
            }
            PreferencesGroup(title: "Starting", description: m.isStuck ? "Only the Lynx’s own boot ROM can read this one’s start. If you have it, add it in Preferences ▸ Boot ROM." : nil) {
                fact("Its start", program ? "Put straight in memory" : c.needsBootRom ? "Encrypted" : words(j["loader"]).isEmpty ? "Plain" : "By \(words(j["loader"]))")
                fact("Started by", m.hasRealBoot ? "Your boot ROM" : m.isStuck ? "Nothing yet" : "\(App.name)’s own")
            }
            if let e = j["eeprom"] as? JSON {
                PreferencesGroup(title: "Saved Games", description: "On the cartridge there’s a \(words(e["name"])), an EEPROM of \(size(e["size"] as? Int ?? 0)). It’s written as the game does it, and put back when it’s next played. The files are .sav: a plain copy of it.") {
                    fact("Kept in", m.ramURL(c.url).lastPathComponent)
                    ButtonRow("Save a Copy…") { m.exportRAM() }
                    ButtonRow("Load…") { m.importRAM() }
                    ButtonRow("Clear…") {
                        Ask.confirm("Clear what this game has saved?", "Everything it’s saved is lost, and it’s switched off and on. This can’t be undone.", "_Clear") { m.clearRAM() }
                    }.style("destructive-action")
                }
            }
        }
    }
    private static func words(_ v: Any?) -> String { (v as? String ?? "").trimmingCharacters(in: .whitespaces) }
    static func size(_ n: Int) -> String { n >= 1 << 20 ? "\((Double(n) / Double(1 << 20)).formatted(.number.precision(.fractionLength(0...1)))) MB" : n >= 1024 ? "\((Double(n) / 1024).formatted(.number.precision(.fractionLength(0...1)))) KB" : "\(n) bytes" }
}
