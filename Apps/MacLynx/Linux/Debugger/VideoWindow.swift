import LynxKit
import CGtk
import Foundation

/// The pictures there are in memory: what's on the screen, what's being
/// drawn, who's where for collisions, every sprite in the last frame, and the colours.
@MainActor
enum VideoWindow {
    enum Tab: String, CaseIterable { case screen = "Screen", collisions = "Collisions", sprites = "Sprites", colours = "Colours" }
    /// The console it last showed.
    fileprivate(set) static weak var answered: EmulatorHost?
    static func make() -> Window { make(.screen) }
    static func make(_ tab: Tab) -> Window { VideoView(tab).window }
}

@MainActor
private final class VideoView {
    enum Which: String, CaseIterable { case shown = "On the screen", drawing = "Being drawn", elsewhere = "Somewhere else" }
    struct Sprite: Equatable, Sendable {
        var id: Int, x: Int, y: Int, address: Int, data: Int, type: String, bits: Int, scale: [Double], stretch: Double, tilt: Double, flips: String, packed: Bool, collides: Bool, collision: Int, pens: [Int]
    }
    struct Info: Sendable { var shown = 0, drawing = 0, hits = 0, colliding = false, ready = false, sprites: [Sprite] = [], colours: [Int] = [], raw: [Int] = [] }
    /// What's asked for: a picture, and which of the sprites.
    struct Asked: Equatable, Sendable { var what: String, with: [String: Int], sprite: Int? }
    private static let columns = 8
    private var m: Machine { .shared }
    private var tab: VideoWindow.Tab { didSet { changed() } }
    private var info = Info(), which = Which.shown, address = 0xC000, across = 160, chosen = 0, selected: Int?, at: (x: Int, y: Int)?
    private let picture = DotView(), one = DotView(), title = WindowTitle("Pictures in Memory"), left = Stack(), right = Stack()
    private let consoleOff = StatusPage(icon: "system-shutdown-symbolic", title: "The console’s off")
    private let notHitting = Label("Collisions are off, so this is only what’s in memory there.", style: "dim-label").align(horizontal: GTK_ALIGN_START, vertical: GTK_ALIGN_END).margin(16).canTarget(false)
    private let from = FactsView(), about = VideoView.note(""), hits = FactsView(), sprites = Table(), spriteFacts = FactsView(), colourFacts = FactsView()
    private let swatches: DrawingArea, pens: DrawingArea, big: DrawingArea, details = Bin(), elsewhere = Box(.vertical, spacing: 8), wide = Label("").xalign(0)
    private let picker = gtk_color_dialog_button_new(gtk_color_dialog_new())!
    private var settingColour = false
    private(set) var window: Window!

    init(_ t: VideoWindow.Tab) {
        tab = t
        weak var me: VideoView?
        swatches = DrawingArea { c, w, h in me?.drawColours(c, w, h) }
        pens = DrawingArea(height: 13) { c, w, h in me?.drawPens(c, w, h) }
        big = DrawingArea(height: 70) { c, w, h in if let me { c.paint(Paint(me.colour)); c.roundedRectangle(0, 0, w, h, radius: 8); c.fill() } }
        me = self
        picture.zoom = 3
        picture.over = { [unowned self] c, dot, _ in over(c, dot) }
        left.add(ScrolledWindow(picture.area.align(horizontal: GTK_ALIGN_START, vertical: GTK_ALIGN_START).margin(16)), name: "picture").add(swatches.margin(20), name: "colours").expand()
        left.style("video-back")
        sides()
        let zooms = [1.0, 2, 3, 4, 6], zoom = DropDown(zooms.map { "\($0.formatted())×" }, selected: 2) { [unowned self] in picture.zoom = zooms[$0] }.tooltip("Zoom")
        let group = ToggleGroup(VideoWindow.Tab.allCases.map(\.rawValue), selected: VideoWindow.Tab.allCases.firstIndex(of: t)!) { [unowned self] in tab = VideoWindow.Tab.allCases[$0] }
        let copy = Button(icon: "edit-copy-symbolic") { [unowned self] in if let i = picture.image?.png { Clipboard.setPNG(i) } }.tooltip("Copy the picture")
        let both = Paned(.horizontal, start: Overlay(left) { notHitting }, end: right.size(width: 330), position: 700).resizes(start: true, end: false)
        let bar = HeaderBar(title: title).start(group).end(copy).end(zoom)
        window = toolWindow("Pictures in Memory", 1040, 700, header: bar, Overlay(both) { consoleOff }.expand())
        window.minimumSize(width: 860, height: 480)
        window.keep(self)

        let motion = MotionController()
        motion.onMotion { [unowned self] x, y in at = picture.dot(x, y); say() }
        motion.onLeave { [unowned self] in at = nil; say() }
        picture.area.add(motion)
        picture.area.onClick { [unowned self] _, x, y in
            guard tab == .sprites, let d = picture.dot(x, y) else { return }
            let n = d.y / cell.1 * Self.columns + d.x / cell.0
            choose(info.sprites.indices.contains(n) ? n : nil)
            sprites.select(selected.map { [$0] } ?? [])
        }
        swatches.onClick { [unowned self] _, x, y in
            if let n = places(Double(swatches.width)).firstIndex(where: { $0.contains(CGPoint(x: x, y: y)) }) { chosen = n; settle() }
        }
        window.track { [unowned self] in
            _ = m.consoles
            (info, selected) = (Info(), nil)
            consoleOff.isVisible = !m.isOn
            picture.show(nil)
            one.show(nil)
            sprites.reload(count: 0)
            settle()
        }
        poll(both, { Machine.shared.paused ? 300 : 100 }, { [unowned self] in
            let a = asked
            return { s in (a, Self.draw(s, a.what, a.with), Self.look(s), a.sprite.flatMap { Self.draw(s, "sprite", ["number": $0]) }) }
        }) { [unowned self] (a: Asked, i: CGImage?, n: Info, sprite: CGImage?) in
            // (Something else may have been asked for since.)
            guard a == asked else { return }
            VideoWindow.answered = m.host
            if tab != .colours { picture.show(i) }
            one.show(sprite)
            let old = info.sprites
            info = n
            if n.sprites != old {
                sprites.reload(count: n.sprites.count)
                if let s = selected, n.sprites.indices.contains(s) { sprites.select([s]) }
            }
            settle()
        }
        changed()
    }

    private var asked: Asked {
        let (w, a): (String, [String: Int]) = switch tab {
        case .screen: which == .shown ? ("buffer", [:]) : which == .drawing ? ("drawing", [:]) : ("buffer", ["address": address, "width": across, "height": 204])
        case .collisions: ("collisions", [:])
        case .sprites: ("sprites", ["columns": Self.columns])
        case .colours: ("palette", [:])
        }
        return Asked(what: w, with: a, sprite: tab == .sprites ? selected : nil)
    }
    nonisolated private static func draw(_ s: Lynx, _ what: String, _ a: [String: Int]) -> CGImage? {
        s.picture(of: what, a).flatMap { CGImage.pixels($0.pixels, width: $0.width, height: $0.height, alpha: true) }
    }
    nonisolated private static func look(_ s: Lynx) -> Info {
        let h = s.object("hardware"), p = h["picture"] as? JSON ?? [:], z = h["suzy"] as? JSON ?? [:]
        var i = Info(shown: p["address"] as? Int ?? 0, drawing: z["drawing"] as? Int ?? 0, hits: z["collisions"] as? Int ?? 0, colliding: z["colliding"] as? Bool ?? false, ready: true)
        i.sprites = s.list("sprites").prefix(256).map { d in
            let n = { (k: String) in d[k] as? Int ?? 0 }, f = { (k: String) in (d[k] as? NSNumber)?.doubleValue ?? 0 }
            let flips = (d["flipX"] as? Bool == true ? "↔" : "") + (d["flipY"] as? Bool == true ? "↕" : "")
            let scale = (d["scale"] as? [Any] ?? []).map { ($0 as? NSNumber)?.doubleValue ?? 1 }
            return Sprite(id: n("number"), x: n("x"), y: n("y"), address: n("address"), data: n("data"), type: d["type"] as? String ?? "", bits: n("bits"), scale: scale.count == 2 ? scale : [1, 1],
                          stretch: f("stretch"), tilt: f("tilt"), flips: flips, packed: d["packed"] as? Bool ?? false, collides: d["collides"] as? Bool ?? false, collision: n("collision"), pens: d["pens"] as? [Int] ?? [])
        }
        let c = p["colours"] as? [JSON] ?? []
        i.colours = c.map { let v = Int(u32($0["rgb"])); return (v & 0xFF) << 16 | v & 0xFF00 | v >> 16 & 0xFF }
        i.raw = c.map { ($0["green"] as? Int ?? 0) << 8 | ($0["blue"] as? Int ?? 0) << 4 | ($0["red"] as? Int ?? 0) }
        return i
    }

    /// Where the picture that's showing starts.
    private var start: Int { tab == .collisions ? info.hits : which == .shown ? info.shown : which == .drawing ? info.drawing : address }
    /// Whether anything's being drawn there: Suzy can have it off, and so can each sprite.
    private var hitting: Bool { info.colliding && info.sprites.contains { $0.collides } }
    private var cell: (Int, Int) {
        guard let i = picture.image else { return (1, 1) }
        return (max(1, i.width / Self.columns), max(1, i.height / max(1, (info.sprites.count + Self.columns - 1) / Self.columns)))
    }

    /// Another tab, or another thing in it.
    private func changed() {
        at = nil
        left.visible = tab == .colours ? "colours" : "picture"
        right.visible = tab.rawValue
        picture.show(nil)
        settle()
    }
    private func choose(_ n: Int?) {
        guard selected != n else { return }
        selected = n
        one.show(nil)
        settle()
    }
    private func say() {
        let s: String
        if !m.isOn || !info.ready { s = "" }
        else if tab == .sprites { s = "\(info.sprites.count) in the last frame" }
        else if tab == .colours { s = "16 at once, of 4,096" }
        else if let p = at, let i = picture.image { s = "\(p.x), \(p.y), at " + String(format: "$%04X", start + (p.y * i.width + p.x) / 2 & 0xFFFF) }
        else { s = "From " + String(format: "$%04X", start) }
        title.subtitle = s
    }
    /// Brings everything at the side up to date.
    private func settle() {
        say()
        picture.area.queueDraw()
        notHitting.isVisible = tab == .collisions && info.ready && !hitting
        switch tab {
        case .screen:
            from.show([Facts("The Picture", [("From", String(format: "$%04X", start))])])
            elsewhere.isVisible = which == .elsewhere
            wide.text = "Width: \(across)"
            about.text = which == .shown ? "The display reads its 8,160 bytes from here, two dots to a byte. Most programs have two of these, and swap them each frame."
                : which == .drawing ? "Where Suzy’s been told to draw. It’s the next frame, if the program has two." : "Any memory, as if it were a picture."
        case .collisions: hits.show([Facts("Collisions", [("From", String(format: "$%04X", info.hits)), ("Now", hitting ? "on" : "off")])])
        case .sprites:
            details.isVisible = selected.map(info.sprites.indices.contains) ?? false
            if let n = selected, info.sprites.indices.contains(n) {
                let s = info.sprites[n]
                spriteFacts.show([Facts("Sprite \(s.id)", [
                    ("Type", s.type),
                    ("Its block, its picture", String(format: "$%04X, $%04X", s.address, s.data)),
                    ("Picture", "\(one.image?.width ?? 0) × \(one.image?.height ?? 0), \(s.bits) bit\(s.bits == 1 ? "" : "s"), \(s.packed ? "packed" : "plain")"),
                    ("Stretch, tilt", "\(s.stretch.formatted()), \(s.tilt.formatted())\(s.flips.isEmpty ? "" : ", flipped \(s.flips)")"),
                    ("Collides as", s.collides ? "\(s.collision)" : "nothing")])])
                pens.queueDraw()
            }
        case .colours:
            let c = colour, k = info.raw.indices.contains(chosen) ? info.raw[chosen] : 0
            colourFacts.show([Facts("Pen \(chosen)", [("Red, green, blue", "\(k & 15), \(k >> 8 & 15), \(k >> 4 & 15)"), ("GREEN, BLUERED", String(format: "$%02X, $%02X", k >> 8, k & 255))])])
            var v = GdkRGBA(red: Float(c >> 16 & 255) / 255, green: Float(c >> 8 & 255) / 255, blue: Float(c & 255) / 255, alpha: 1)
            settingColour = true
            if let now = gtk_color_dialog_button_get_rgba(cast(picker)), gdk_rgba_equal(now, &v) == 0 { gtk_color_dialog_button_set_rgba(cast(picker), &v) }
            settingColour = false
            swatches.queueDraw()
            big.queueDraw()
        }
    }

    /// Round the sprite that's chosen.
    private func over(_ c: Cairo, _ dot: Double) {
        guard tab == .sprites, let n = selected, info.sprites.indices.contains(n) else { return }
        let w = Double(cell.0) * dot, h = Double(cell.1) * dot
        c.accent()
        c.rectangle(Double(n % Self.columns) * w + 1, Double(n / Self.columns) * h + 1, w - 2, h - 2)
        c.stroke(width: 2)
    }

    // MARK: Colours

    private var colour: Int { info.colours.indices.contains(chosen) ? info.colours[chosen] : 0 }
    private func places(_ w: Double) -> [CGRect] {
        let each = (w - 18) / 4, high = each / 1.6
        return info.colours.indices.map { CGRect(x: Double($0 % 4) * (each + 6), y: Double($0 / 4) * (high + 6), width: each, height: high) }
    }
    private func drawColours(_ c: Cairo, _ w: Double, _ h: Double) {
        for (n, r) in places(w).enumerated() {
            c.paint(Paint(info.colours[n]))
            c.roundedRectangle(r.minX, r.minY, r.width, r.height, radius: 6)
            c.fill()
            let name = String(format: "%X", n), font = "Monospace Bold 11", y = r.maxY - 26
            c.color(0, 0, 0, 0.7); c.text(name, x: r.minX + 9, y: y + 1, font: font)
            c.color(1, 1, 1); c.text(name, x: r.minX + 8, y: y, font: font)
            if n == chosen { c.roundedRectangle(r.minX + 1.25, r.minY + 1.25, r.width - 2.5, r.height - 2.5, radius: 6); c.stroke(width: 2.5) }
        }
    }
    private func drawPens(_ c: Cairo, _ w: Double, _ h: Double) {
        guard let n = selected, info.sprites.indices.contains(n) else { return }
        let s = info.sprites[n], l = Array(s.pens.prefix(1 << s.bits)), each = (w + 2) / Double(max(1, l.count))
        for (i, p) in l.enumerated() where info.colours.indices.contains(p) { c.paint(Paint(info.colours[p])); c.roundedRectangle(Double(i) * each, 0, each - 2, h, radius: 2); c.fill() }
    }

    // MARK: The side

    private static func note(_ s: String) -> Label { Label(s, style: "dim-label").xalign(0).wrap() }
    private func sides() {
        func page(_ w: [Widget]) -> Widget { ScrolledWindow(Box(.vertical, spacing: 14) { w }.margin(16), horizontal: GTK_POLICY_NEVER) }
        func line(_ n: Widget, _ w: Widget) -> Widget { Box(.horizontal, spacing: 8) { n.expand(horizontal: true); w } }
        func step(_ n: Label, _ by: @escaping @MainActor (Int) -> Void) -> Widget {
            line(n, Box(.horizontal) { Button(icon: "list-remove-symbolic") { by(-1) }.tooltip("Less"); Button(icon: "list-add-symbolic") { by(1) }.tooltip("More") }.linked())
        }
        elsewhere.append(step(Label("A page of 256").xalign(0)) { [unowned self] in address = min(0xFF00, max(0, address + $0 * 256)); settle() })
        elsewhere.append(step(Label("A line").xalign(0)) { [unowned self] in address = min(0xFFFF, max(0, address + $0 * across / 2)); settle() })
        elsewhere.append(step(wide) { [unowned self] in across = min(320, max(8, across + $0 * 8)); settle() })
        right.add(page([line(Label("Which").xalign(0), DropDown(Which.allCases.map(\.rawValue)) { [unowned self] in which = Which.allCases[$0]; changed() }), from.box, elsewhere, about]), name: "Screen")
        right.add(page([hits.box, Self.note("Suzy can draw a second picture, that’s never seen: each sprite’s own number, from 1 to 15, where it’s been. When another’s drawn over it, that’s how it knows what it’s hit. Each number’s in a colour of its own here.")]), name: "Collisions")

        let none = Sprite(id: 0, x: 0, y: 0, address: 0, data: 0, type: "", bits: 0, scale: [1, 1], stretch: 0, tilt: 0, flips: "", packed: false, collides: false, collision: 0, pens: [])
        let s = { [unowned self] (n: Int) in info.sprites.indices.contains(n) ? info.sprites[n] : none }
        sprites.column("", width: 34) { "\(s($0).id)" }
        sprites.column("Where", width: 76) { "\(s($0).x), \(s($0).y)" }
        sprites.column("Scale", width: 84) {
            let v = s($0).scale
            return v[0] == v[1] ? v[0].formatted(.number.precision(.fractionLength(0...2))) : v.map { $0.formatted(.number.precision(.fractionLength(0...1))) }.joined(separator: "×")
        }
        sprites.column("Bits", width: 44) { "\(s($0).bits)" }
        sprites.column("At", width: 64, monospace: true) { String(format: "$%04X", s($0).data) }
        sprites.onSelectionChanged { [unowned self] in if let n = $0.first { choose(n) } }
        one.area.size(height: 110)
        one.area.style("sprite-back")
        details.child = Box(.vertical, spacing: 8) { Separator(); Box(.vertical, spacing: 8) { one.area; spriteFacts.box; pens }.margin(12) }
        right.add(Box(.vertical) { ScrolledWindow(sprites).expand(); details }, name: "Sprites")

        GObjectRef(picker).onChange("rgba") { [unowned self] in
            guard !settingColour, let c = gtk_color_dialog_button_get_rgba(cast(picker))?.pointee else { return }
            let v = [c.red, c.green, c.blue].map { Int(($0 * 15).rounded()) }
            m.debugger.run("poke", ["space": "palette", "address": chosen, "value": v[1], "size": 1])
            m.debugger.run("poke", ["space": "palette", "address": chosen + 16, "value": v[2] << 4 | v[0], "size": 1])
        }
        right.add(page([big, colourFacts.box, line(Label("Change it").xalign(0), Widget(cast(picker) as WidgetPointer).tooltip("Change it")),
                        Self.note("Sixteen at once, but a program can change them on the way down, and many do. Each sprite has a list of its own that says which of its colours is which of these.")]), name: "Colours")
    }
}
