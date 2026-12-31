import LynxKit
import CGtk
import Foundation

/// Everything inside: the picture and what changes on its way down, the
/// sound, the timers, and Suzy.
@MainActor
enum ChipsWindow {
    enum Tab: String, CaseIterable { case raster = "Raster", sound = "Sound", timers = "Timers", everything = "The Rest" }
    private static var m: Machine { .shared }
    private static var d: DebuggerModel { m.debugger }

    static func make() -> Window { make(.raster) }
    static func make(_ tab: Tab) -> Window {
        let tabs = Tabs([(Tab.raster.rawValue, RasterView().widget), (Tab.sound.rawValue, sound()), (Tab.timers.rawValue, timers()), (Tab.everything.rawValue, everything())], selected: Tab.allCases.firstIndex(of: tab)!)
        let title = WindowTitle("Hardware")
        let w = toolWindow("Hardware", 1040, 700, header: HeaderBar(title: title).start(tabs.group), tabs.stack)
        w.minimumSize(width: 820, height: 480)
        w.track { title.subtitle = m.isOn ? m.paused ? "Paused" : "Running" : "The console’s off"; tabs.stack.isEnabled = m.isOn }
        d.watchers += 1
        d.wantsHardware += 1
        d.refresh()
        w.onDestroy { d.watchers -= 1; d.wantsHardware -= 1 }
        return w
    }

    /// The hardware, whenever there's more of it.
    private static func follow(_ w: Widget, _ show: @escaping @MainActor (JSON) -> Void) { w.track { _ = d.hardwareNumber; show(d.hardware) } }
    private static func page(_ w: Widget) -> Widget { ScrolledWindow(w.margin(20)) }

    /// The debugger's, at its side.
    static func little() -> Widget {
        let b = FactsView()
        let box = Box(.vertical, spacing: 16) {
            Button("All the Hardware…").action("app.hardware").align(horizontal: GTK_ALIGN_START)
            pictureRows()
            Box(.vertical, spacing: 5) { Label("Sound", style: "heading").xalign(0); channels(compact: true) }
            b.box
        }
        follow(box) { b.show(interrupts($0)) }
        box.onMap { d.wantsHardware += 1; d.refresh() }
        box.onUnmap { d.wantsHardware -= 1 }
        return ScrolledWindow(box.margin(14), horizontal: GTK_POLICY_NEVER)
    }
    private static func everything() -> Widget {
        let rest = FactsView(), b = Box(.horizontal, spacing: 40) { pictureRows().align(vertical: GTK_ALIGN_START); rest.box.align(vertical: GTK_ALIGN_START) }.homogeneous()
        follow(b) { rest.show(others($0) + interrupts($0)) }
        return page(b)
    }

    // MARK: Facts

    static func part(_ h: JSON, _ k: String) -> JSON { h[k] as? JSON ?? [:] }
    static func names(_ v: Any?) -> String { let l = v as? [String] ?? []; return l.isEmpty ? "none" : l.joined(separator: ", ") }
    static func yes(_ v: Any?) -> Bool { v as? Bool ?? false }
    static func number(_ v: Any?) -> Double { (v as? NSNumber)?.doubleValue ?? 0 }
    private static func whole(_ v: Any?) -> Int { v as? Int ?? 0 }
    private static func hex(_ v: Any?) -> String { Lynx.hex(v) }

    /// The picture, with its colours under it, and Suzy.
    private static func pictureRows() -> Widget {
        let a = FactsView(), b = FactsView()
        var colours: [UInt32] = []
        let strip = DrawingArea(width: 160, height: 16) { c, w, h in
            let each = (w + 2) / Double(max(1, colours.count))
            // (The core's have red lowest.)
            for (i, v) in colours.enumerated() { c.color(Double(v & 255) / 255, Double(v >> 8 & 255) / 255, Double(v >> 16 & 255) / 255); c.roundedRectangle(Double(i) * each, 0, each - 2, h, radius: 2); c.fill() }
        }.accessibleLabel("The sixteen pens’ colours")
        let box = Box(.vertical, spacing: 16) { Box(.vertical, spacing: 6) { a.box; strip }; b.box }
        follow(box) { h in
            let p = part(h, "picture"), z = part(h, "suzy"), sums = part(z, "sums"), offset = z["offset"] as? [Int] ?? [0, 0]
            a.show([Facts("The Picture", [
                ("From", hex(p["address"]) + (yes(p["flipped"]) ? ", backwards" : "")),
                ("Turned", ["right": "to the right", "left": "to the left", "over": "upside down"][p["turn"] as? String ?? ""] ?? "no"),
                ("Line, dot", "\(whole(p["line"])) of \(whole(p["lines"])), \(whole(p["dot"]))"),
                ("Frame", "\(whole(p["frame"]))"),
                ("Frames a second", String(format: "%.2f", number(p["refresh"]))),
                ("Display", yes(p["on"]) ? "on" : "off")])])
            b.show([Facts("Suzy", [
                ("Now", yes(z["asleep"]) ? "drawing, as the processor sleeps" : yes(z["busy"]) ? "ready to draw" : "idle"),
                ("Sprites", "\(whole(z["sprites"])) last frame"),
                ("Drawing at", hex(z["drawing"])),
                ("Collisions at", yes(z["colliding"]) ? hex(z["collisions"]) : "off"),
                ("Offset", "\(offset[0]), \(offset[1])"),
                ("Last sprite, next", "\(hex(z["sprite"])), \(hex(z["next"]))"),
                ("Sums", yes(sums["busy"]) ? "working" : "\(yes(sums["signed"]) ? "signed" : "unsigned")\(yes(sums["adding"]) ? ", adding up" : "")"),
                ("EFGH, JKLM", String(format: "$%08X, $%08X", u32(sums["efgh"]), u32(sums["jklm"]))),
                ("Pad", yes(z["leftHanded"]) ? "left-handed" : "right-handed")])])
            colours = (p["colours"] as? [JSON] ?? []).map { u32($0["rgb"]) }
            strip.queueDraw()
        }
        return box
    }
    private static func interrupts(_ h: JSON) -> [Facts?] {
        [Facts("Interrupts", (part(h, "interrupts")["list"] as? [JSON] ?? []).map { i in
            let what = i["what"] as? String ?? "", name = i["name"] as? String ?? ""
            return (what.isEmpty || what == name ? name : "\(name), \(what.lowercased())", "\(yes(i["disabled"]) ? "off" : "on")\(yes(i["asking"]) ? ", waiting" : "")")
        })]
    }
    private static func others(_ h: JSON) -> [Facts?] {
        let c = part(h, "cartridge"), s = part(h, "serial"), m = part(h, "memory"), baud = number(s["baud"])
        return [Facts("What the Processor Sees", [("$FC00", yes(m["suzy"]) ? "Suzy" : "RAM"), ("$FD00", yes(m["mikey"]) ? "Mikey" : "RAM"), ("$FE00", yes(m["rom"]) ? "Boot ROM" : "RAM"),
                                                  ("$FFFA", yes(m["vectors"]) ? "Boot ROM’s vectors" : "RAM")]),
                Facts("The Cartridge", [("Block, and byte in it", "\(whole(c["block"])), \(whole(c["offset"]))"), ("EEPROM", c["eeprom"] as? String ?? "none")]),
                Facts("Buttons", [("Held", names(((h["pads"] as? [JSON])?.first)?["buttons"]))]),
                Facts("Serial Port", [("Speed", baud > 0 ? "\(Int(baud)) baud" : "off"), ("Control, status", String(format: "$%02X, $%02X", whole(s["control"]), whole(s["status"])))])]
    }

    // MARK: Sound

    /// The four channels, to look at and to silence.
    static func channels(compact: Bool) -> Widget {
        let row = Box(.horizontal, spacing: compact ? 6 : 18).homogeneous()
        var bars: [(area: DrawingArea, label: Label, button: Button)] = [], levels: [(level: Double, muted: Bool, colour: Paint)] = [], names: [String] = []
        follow(row) { h in
            let l = part(h, "sound")["voices"] as? [JSON] ?? [], new = l.map { $0["name"] as? String ?? "" }
            levels = l.map { v in
                let kind = v["kind"] as? String ?? ""
                return (min(1, max(0, Double(whole(v["level"])) / 1023)), yes(v["muted"]), kind == "noise" ? Look.sage : kind == "tone" ? Look.ember : Look.amber)
            }
            if new != names {
                names = new
                row.removeAll()
                bars = new.enumerated().map { n, name in
                    let area = DrawingArea(width: 36, height: compact ? 40 : 120) { c, w, h in
                        guard levels.indices.contains(n) else { return }
                        c.color(0.5, 0.5, 0.5, 0.2); c.roundedRectangle(0, 0, w, h, radius: 4); c.fill()
                        let up = h * levels[n].level
                        if up > 0 { if levels[n].muted { c.color(0.5, 0.5, 0.5) } else { c.paint(levels[n].colour) }; c.roundedRectangle(0, h - up, w, up, radius: min(4, up / 2)); c.fill() }
                    }
                    let label = Label(compact ? "\(n)" : name, style: "caption-heading")
                    let b = Button(child: Box(.vertical, spacing: 3) { area; label }) { m.mute(voices: levels.enumerated().reduce(0) { $0 | ($1.element.muted ? 1 << $1.offset : 0) } ^ 1 << n) }.style("flat").tooltip(name)
                    row.append(b)
                    return (area, label, b)
                }
            }
            for (n, b) in bars.enumerated() { b.area.queueDraw(); b.label.setStyle("off", levels[n].muted); b.button.accessibleLabel(names[n] + (levels[n].muted ? ", silenced" : "")) }
        }
        return Box(.vertical, spacing: 6) {
            Label(compact ? "Click a channel to silence it." : "Four alike, each a shift register that makes tones, buzzes or noise by what’s fed back; or plays samples. Click one to silence it.", style: "caption", "dim-label").xalign(0).wrap()
            row
        }
    }

    private static func sound() -> Widget {
        var bits: [(shift: Int, taps: Int, on: Bool)] = []
        // A shift register's twelve bits: those fed back are ringed.
        let table = DrawnTable(["Channel", "Now", "Register, and what’s fed back", "Pitch", "Step", "Loudness", "Left, right"], drawn: 2, width: 154, height: 16) { c, n, _, h in
            guard bits.indices.contains(n) else { return }
            for i in 0..<12 {
                let x = Double(11 - i) * 13, b = bits[n]
                if b.shift >> i & 1 == 1 { if b.on { c.paint(Look.amber) } else { c.color(0.5, 0.5, 0.5) } } else { c.color(0.5, 0.5, 0.5, 0.18) }
                c.roundedRectangle(x, 0, 11, h, radius: 2); c.fill()
                if b.taps >> i & 1 == 1 { c.paint(Look.ember); c.roundedRectangle(x + 0.75, 0.75, 9.5, h - 1.5, radius: 2); c.stroke(width: 1.5) }
            }
        }
        let stereo = Label("", style: "numeric").xalign(0)
        let b = Box(.vertical, spacing: 18) {
            channels(compact: false)
            table.grid
            Box(.horizontal, spacing: 24) { Label("Stereo", style: "dim-label"); stereo }
        }
        follow(b) { h in
            let s = part(h, "sound"), all = s["voices"] as? [JSON] ?? []
            bits = all.map { (whole($0["shift"]), whole($0["feedback"]), $0["phase"] as? String == "on") }
            table.show(all.map { v in
                let kind = v["kind"] as? String ?? "", on = v["phase"] as? String == "on", side = v["volume"] as? [Int] ?? [0, 0], hz = number(v["hz"])
                return [v["name"] as? String ?? "", kind == "direct" ? "samples, or off" : !on ? "off" : ["tone": "a tone", "integrated": "a softer tone", "noise": "noise"][kind] ?? kind, "",
                        hz > 0 && on ? "\(Int(hz)) Hz" : "", v["step"] as? String ?? "", "\(whole(v["loudness"]))", "\(side[0]), \(side[1])"]
            })
            stereo.text = yes(s["stereo"]) ? String(format: "yes: panning $%02X, silenced $%02X", whole(s["panning"]), whole(s["silenced"])) : "no: only the Lynx II has it"
        }
        return page(b)
    }

    // MARK: Timers

    private static func timers() -> Widget {
        var left: [(Double, Bool)] = []
        let table = DrawnTable(["Timer", "For", "Now", "From", "Counting", "Again", "Interrupt", "Rate"], drawn: 2, width: 128, height: 14) { c, n, w, h in
            guard left.indices.contains(n) else { return }
            c.color(0.5, 0.5, 0.5, 0.2); c.roundedRectangle(0, 0, w, h, radius: 3); c.fill()
            let across = w * left[n].0
            if across > 0 { if left[n].1 { c.paint(Look.amber) } else { c.color(0.5, 0.5, 0.5) }; c.roundedRectangle(0, 0, across, h, radius: min(3, across / 2)); c.fill() }
        }
        let b = Box(.vertical, spacing: 14) {
            Label("Eight that count down, and can be linked so one counts another’s. Two of them make the picture’s lines and frames, and one’s the serial port’s.", style: "dim-label").xalign(0).wrap()
            table.grid
        }
        follow(b) { h in
            let l = h["timers"] as? [JSON] ?? []
            left = l.map { t in (min(1, Double(whole(t["count"])) / Double(max(1, whole(t["reload"])))), yes(t["on"])) }
            table.show(l.enumerated().map { n, t in
                let on = yes(t["on"]), hz = number(t["hz"]), step = t["step"] as? String ?? ""
                return ["\(n)", t["what"] as? String ?? "", "", "\(whole(t["reload"]))", !on ? "off" : step == "Linked" ? "the one before" : "each \(step)", yes(t["repeats"]) ? "yes" : "once",
                        yes(t["interrupt"]) ? "yes" : "no", hz > 0 ? String(format: hz < 1000 ? "%.2f Hz" : "%.0f Hz", hz) : ""]
            }, dim: l.map { !yes($0["on"]) })
        }
        return page(b)
    }
}

/// A small table that's always the same size, with a column that's drawn: so only what's changed is.
@MainActor
final class DrawnTable {
    let grid = Grid(rowSpacing: 9, columnSpacing: 24)
    private let heads: [String], drawn: Int, size: (Int32, Int32), draw: @MainActor (Cairo, Int, Double, Double) -> Void
    private var cells: [[Label?]] = [], areas: [DrawingArea] = []
    init(_ heads: [String], drawn: Int, width: Int32, height: Int32, _ draw: @escaping @MainActor (Cairo, Int, Double, Double) -> Void) {
        (self.heads, self.drawn, size, self.draw) = (heads, drawn, (width, height), draw)
    }
    func show(_ rows: [[String]], dim: [Bool] = []) {
        if rows.count != cells.count {
            grid.removeAll()
            areas = []
            for (x, h) in heads.enumerated() { grid.attach(Label(h, style: "dim-label").xalign(0), column: Int32(x), row: 0) }
            grid.attach(Separator(), column: 0, row: 1, width: Int32(heads.count))
            cells = rows.indices.map { y in heads.indices.map { x in
                if x == drawn {
                    let draw = draw, a = DrawingArea(width: size.0, height: size.1) { c, w, h in draw(c, y, w, h) }.align(horizontal: GTK_ALIGN_START, vertical: GTK_ALIGN_CENTER)
                    areas.append(a)
                    grid.attach(a, column: Int32(x), row: Int32(y + 2))
                    return nil
                }
                let l = Label("", style: "numeric").xalign(0)
                grid.attach(l, column: Int32(x), row: Int32(y + 2))
                return l
            } }
        }
        for (y, r) in rows.enumerated() { for (x, t) in r.enumerated() {
            guard let l = cells[y][x] else { continue }
            if l.text != t { l.text = t }
            if dim.indices.contains(y) { l.setStyle("dim-label", dim[y]) }
        } }
        areas.forEach { $0.queueDraw() }
    }
}

/// What a write to the display's registers changes.
private enum WriteKind: String, CaseIterable {
    case colour = "Colours", place = "Where the picture is", other = "The rest"
    init(_ r: Int) {
        self = switch r {
        case 0xFDA0...0xFDBF: .colour
        case 0xFD94, 0xFD95: .place
        default: .other
        }
    }
    var paint: Paint { switch self { case .colour: Paint(1, 0.84, 0.04); case .place: Ink.cyan; case .other: Ink.pink } }
}

/// The last frame, with a dot wherever a register was written.
@MainActor
private final class RasterView {
    struct Write: Equatable, Sendable { var line: Int, dot: Int, x: Int, y: Int, register: Int, name: String, value: Int }
    struct Shot: Sendable { var image: CGImage?, writes: [Write], total: Int }
    private var writes: [Write] = [], selected: Int?, strength = 1.0
    private let picture = DotView(), table = Table(), total = Label("", style: "caption", "dim-label").xalign(0).wrap()
    private(set) var widget: Widget!

    init() {
        picture.area.expand()
        picture.over = { [unowned self] c, x, y in
            for (i, w) in writes.enumerated() where (0..<102).contains(w.y) {
                // (Those at the sides are between the lines.)
                c.paint(WriteKind(w.register).paint, strength)
                c.circle(Double(min(max(w.x, 0), 160)) * x, (Double(w.y) + 0.5) * y, radius: i == selected ? 6 : 2.5)
                c.fill()
            }
        }
        let key = WrapBox(spacing: 12)
        for k in WriteKind.allCases {
            key.append(Box(.horizontal, spacing: 5) { DrawingArea(width: 9, height: 9) { c, _, _ in c.color(0, 0, 0, 0.4); c.circle(4.5, 4.5, radius: 4.5); c.fill(); c.paint(k.paint); c.circle(4.5, 4.5, radius: 3.7); c.fill() }.align(vertical: GTK_ALIGN_CENTER); Label(k.rawValue, style: "caption") })
        }
        let dots = Scale(value: 1, range: 0...1, step: 0.05) { [unowned self] in strength = $0; picture.area.queueDraw() }.drawValue(false).size(width: 130).tooltip("Dots")
        table.column("Line, dot", width: 90) { [unowned self] in "\(writes[$0].line), \(writes[$0].dot)" }
        table.column("Register", expand: true) { [unowned self] in writes[$0].name }
        table.column("Value", width: 60, monospace: true) { [unowned self] in String(format: "$%02X", writes[$0].value) }
        table.onSelectionChanged { [unowned self] in selected = $0.first; picture.area.queueDraw() }
        let left = Box(.vertical) { picture.area.style("screen"); Box(.horizontal, spacing: 12) { key.expand(horizontal: true); dots }.margin(10) }
        let right = Box(.vertical) { Box(.vertical, spacing: 10) { Label("What was written to the display last frame, and where the picture had got to. The way the console sees it, if it’s turned.").xalign(0).wrap(); total }.margin(12); ScrolledWindow(table).expand() }.size(width: 310)
        widget = Paned(.horizontal, start: left, end: right, position: 700).resizes(start: true, end: false).keep(self)
        poll(widget, { 200 }, { { s in
            let l = s.object("picture_log", ["max": 3000]), p = s.picture(of: "screen", ["turned": false])
            let w = (l["changes"] as? [JSON] ?? []).map { w in Write(line: w["line"] as? Int ?? 0, dot: w["dot"] as? Int ?? 0, x: w["x"] as? Int ?? 0, y: w["y"] as? Int ?? 0, register: w["register"] as? Int ?? 0, name: w["name"] as? String ?? "", value: w["value"] as? Int ?? 0) }
            return Shot(image: p.flatMap { CGImage.pixels($0.pixels, width: $0.width, height: $0.height) }, writes: w, total: l["total"] as? Int ?? w.count)
        } }) { [unowned self] (s: Shot) in
            total.text = "\(s.total) writes"
            if s.writes != writes { writes = s.writes; table.reload(count: writes.count) }
            picture.show(s.image)
        }
        widget.onUnmap { Machine.shared.host?.send { _ = try? $0.command("options", ["logPicture": false]) } }
    }
}
