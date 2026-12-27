import LynxKit
import SwiftUI

/// The pictures there are in memory: what's on the screen, what's being
/// drawn, who's where for collisions, every sprite in the last frame, and the colours.
struct VideoView: View {
    enum Tab: String, CaseIterable, Identifiable { case screen = "Screen", collisions = "Collisions", sprites = "Sprites", colours = "Colours"; var id: Self { self } }
    enum Which: String, CaseIterable, Identifiable { case shown = "On the screen", drawing = "Being drawn", elsewhere = "Somewhere else"; var id: Self { self } }
    struct Drawn: Sendable { var image: CGImage?, width = 0, height = 0 }
    struct Sprite: Identifiable, Sendable {
        var id: Int, x: Int, y: Int, address: Int, data: Int, type: String, bits: Int, scale: [Double], stretch: Double, tilt: Double, flips: String, packed: Bool, collides: Bool, collision: Int, pens: [Int]
    }
    struct Info: Sendable { var shown = 0, drawing = 0, hits = 0, colliding = false, ready = false, sprites: [Sprite] = [], colours: [Int] = [], raw: [Int] = [] }
    @State private var machine = Machine.shared
    @State private var tab: Tab
    @State private var which = Which.shown
    @State private var drawn = Drawn()
    @State private var one = Drawn()
    @State private var info = Info()
    @State private var address = 0xC000
    @State private var width = 160
    @State private var zoom = 3.0
    @State private var selected: Int?
    @State private var chosen = 0
    @State private var at: CGPoint?
    private static let columns = 8
    /// The console it last showed.
    @MainActor private(set) static weak var answered: EmulatorHost?
    init(tab: Tab = .screen) { _tab = State(initialValue: tab) }

    private var what: (String, [String: any Sendable]) {
        switch tab {
        case .screen: which == .shown ? ("buffer", [:]) : which == .drawing ? ("drawing", [:]) : ("buffer", ["address": address, "width": width, "height": 204])
        case .collisions: ("collisions", [:])
        case .sprites: ("sprites", ["columns": Self.columns])
        case .colours: ("palette", [:])
        }
    }

    var body: some View {
        HSplitView {
            Group { if tab == .colours { colours } else { picture } }
                .frame(minWidth: 460, maxWidth: .infinity, minHeight: 420, maxHeight: .infinity).background(Color(white: 0.12))
            side.frame(minWidth: 300, idealWidth: 330, maxWidth: 400)
        }
        .navigationTitle("Pictures in Memory")
        .navigationSubtitle(subtitle)
        .toolbar {
            ToolbarItem(placement: .principal) { Picker("Show", selection: $tab) { ForEach(Tab.allCases) { Text($0.rawValue).tag($0) } }.pickerStyle(.segmented) }
            ToolbarItem { Picker("Zoom", selection: $zoom) { ForEach([1.0, 2, 3, 4, 6], id: \.self) { Text("\($0.formatted())×").tag($0) } } }
            ToolbarItem { Button { copy() } label: { Label("Copy", systemImage: "doc.on.doc") }.help("Copy the picture") }
        }
        .onChange(of: machine.consoles) { (drawn, one, info, selected) = (Drawn(), Drawn(), Info(), nil) }
        .task(id: "\(machine.consoles) \(tab) \(which) \(address) \(width) \(selected ?? -1)") {
            while !Task.isCancelled {
                let (w, a) = what, n = tab == .sprites ? selected : nil
                let h = machine.host
                if let r = try? await h?.answer({ s in (Self.draw(s, w, a), Self.look(s), n.map { Self.draw(s, "sprite", ["number": $0]) }) }) {
                    if Task.isCancelled { return }
                    Self.answered = h
                    (drawn, info) = (r.0, r.1)
                    one = r.2 ?? Drawn()
                }
                try? await Task.sleep(for: .milliseconds(machine.paused ? 300 : 100))
            }
        }
        .overlay(alignment: .bottomLeading) { if tab == .collisions, info.ready, !hitting { Text("Collisions are off, so this is only what’s in memory there.").font(.callout).foregroundStyle(.secondary).padding(16) } }
        .overlay { if !machine.isOn { ContentUnavailableView("The console’s off", systemImage: "power") } }
    }

    nonisolated private static func draw(_ s: Lynx, _ what: String, _ a: [String: any Sendable]) -> Drawn {
        guard let p = s.picture(of: what, a) else { return Drawn() }
        return Drawn(image: CGImage.pixels(p.pixels, width: p.width, height: p.height, alpha: true), width: p.width, height: p.height)
    }
    nonisolated private static func look(_ s: Lynx) -> Info {
        let h = s.object("hardware"), p = h["picture"] as? JSON ?? [:], z = h["suzy"] as? JSON ?? [:]
        var i = Info(shown: p["address"] as? Int ?? 0, drawing: z["drawing"] as? Int ?? 0, hits: z["collisions"] as? Int ?? 0, colliding: z["colliding"] as? Bool ?? false, ready: true)
        i.sprites = s.list("sprites").prefix(256).map { d in
            let n = { (k: String) in d[k] as? Int ?? 0 }, f = { (k: String) in (d[k] as? NSNumber)?.doubleValue ?? 0 }
            let flips = (d["flipX"] as? Bool == true ? "↔" : "") + (d["flipY"] as? Bool == true ? "↕" : "")
            return Sprite(id: n("number"), x: n("x"), y: n("y"), address: n("address"), data: n("data"), type: d["type"] as? String ?? "", bits: n("bits"), scale: (d["scale"] as? [NSNumber] ?? [1, 1]).map(\.doubleValue),
                          stretch: f("stretch"), tilt: f("tilt"), flips: flips, packed: d["packed"] as? Bool ?? false, collides: d["collides"] as? Bool ?? false, collision: n("collision"), pens: d["pens"] as? [Int] ?? [])
        }
        let c = p["colours"] as? [JSON] ?? []
        i.colours = c.map { let v = Int(u32($0["rgb"])); return (v & 0xFF) << 16 | v & 0xFF00 | v >> 16 & 0xFF }
        i.raw = c.map { ($0["green"] as? Int ?? 0) << 8 | ($0["blue"] as? Int ?? 0) << 4 | ($0["red"] as? Int ?? 0) }
        return i
    }

    /// Where the picture that's showing starts, and how many dots across it is.
    private var start: Int { tab == .collisions ? info.hits : which == .shown ? info.shown : which == .drawing ? info.drawing : address }
    /// Whether anything's being drawn there: Suzy can have it off, and so can each sprite.
    private var hitting: Bool { info.colliding && info.sprites.contains { $0.collides } }
    private var cell: (Int, Int) { (max(1, drawn.width / Self.columns), max(1, drawn.height / max(1, (info.sprites.count + Self.columns - 1) / Self.columns))) }
    private var subtitle: String {
        guard machine.isOn, info.ready else { return "" }
        if tab == .sprites { return "\(info.sprites.count) in the last frame" }
        guard let p = at, tab != .colours else { return tab == .colours ? "16 at once, of 4,096" : "From " + String(format: "$%04X", start) }
        let (x, y) = (Int(p.x), Int(p.y))
        return "\(x), \(y), at " + String(format: "$%04X", start + (y * drawn.width + x) / 2 & 0xFFFF)
    }

    private var picture: some View {
        ScrollView([.horizontal, .vertical]) {
            ZStack(alignment: .topLeading) {
                if let i = drawn.image { Image(decorative: i, scale: 1).resizable().interpolation(.none).frame(width: Double(drawn.width) * zoom, height: Double(drawn.height) * zoom) }
                if tab == .sprites, let n = selected {
                    let (w, h) = (Double(cell.0) * zoom, Double(cell.1) * zoom)
                    Rectangle().strokeBorder(.tint, lineWidth: 2).frame(width: w, height: h).offset(x: Double(n % Self.columns) * w, y: Double(n / Self.columns) * h)
                }
            }
            .background(Color(white: 0.2))
            .contentShape(Rectangle())
            .onContinuousHover { if case .active(let p) = $0 { at = CGPoint(x: p.x / zoom, y: p.y / zoom) } else { at = nil } }
            .onTapGesture { p in
                guard tab == .sprites, drawn.width > 0 else { return }
                let n = Int(p.y / zoom) / cell.1 * Self.columns + Int(p.x / zoom) / cell.0
                selected = info.sprites.indices.contains(n) ? n : nil
            }
            .clipped()
            .padding(16)
        }.defaultScrollAnchor(.topLeading)
    }

    private var colours: some View {
        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 6), count: 4), spacing: 6) {
            ForEach(Array(info.colours.enumerated()), id: \.offset) { n, c in
                RoundedRectangle(cornerRadius: 6).fill(colour(c)).aspectRatio(1.6, contentMode: .fit)
                    .overlay(alignment: .bottomLeading) { Text(String(format: "%X", n)).font(.callout.bold().monospaced()).foregroundStyle(.white).shadow(color: .black, radius: 2).padding(7) }
                    .overlay { if n == chosen { RoundedRectangle(cornerRadius: 6).strokeBorder(.white, lineWidth: 2.5) } }
                    .onTapGesture { chosen = n }.accessibilityLabel("Pen \(n)")
            }
        }.padding(20)
    }

    @ViewBuilder private var side: some View {
        switch tab {
        case .screen:
            Form {
                Section {
                    Picker("Which", selection: $which) { ForEach(Which.allCases) { Text($0.rawValue).tag($0) } }
                    LabeledContent("From", value: String(format: "$%04X", start))
                    if which == .elsewhere {
                        Stepper("A page of 256", value: $address, in: 0...0xFF00, step: 256)
                        Stepper("A line", value: $address, in: 0...0xFFFF, step: width / 2)
                        Stepper("Width: \(width)", value: $width, in: 8...320, step: 8)
                    }
                }
                Section { Text(which == .shown ? "The display reads its 8,160 bytes from here, two dots to a byte. Most programs have two of these, and swap them each frame." : which == .drawing ? "Where Suzy’s been told to draw. It’s the next frame, if the program has two." : "Any memory, as if it were a picture.").foregroundStyle(.secondary) }
            }.formStyle(.grouped)
        case .collisions:
            Form {
                Section { LabeledContent("From", value: String(format: "$%04X", info.hits)); LabeledContent("Now", value: hitting ? "on" : "off") }
                Section { Text("Suzy can draw a second picture, that’s never seen: each sprite’s own number, from 1 to 15, where it’s been. When another’s drawn over it, that’s how it knows what it’s hit. Each number’s in a colour of its own here.").foregroundStyle(.secondary) }
            }.formStyle(.grouped)
        case .sprites:
            VStack(spacing: 0) {
                Table(info.sprites, selection: $selected) {
                    TableColumn("") { s in Text("\(s.id)") }.width(28)
                    TableColumn("Where") { s in Text("\(s.x), \(s.y)") }.width(66)
                    TableColumn("Scale") { s in Text(s.scale[0] == s.scale[1] ? "\(s.scale[0].formatted(.number.precision(.fractionLength(0...2))))" : s.scale.map { $0.formatted(.number.precision(.fractionLength(0...1))) }.joined(separator: "×")) }.width(74)
                    TableColumn("Bits") { s in Text("\(s.bits)") }.width(26)
                    TableColumn("At") { s in Text(String(format: "$%04X", s.data)).monospaced() }.width(48)
                }.monospacedDigit()
                if let n = selected, info.sprites.indices.contains(n) { Divider(); details(info.sprites[n]) }
            }
        case .colours:
            Form {
                Section("Pen \(chosen)") {
                    let c = info.colours.indices.contains(chosen) ? info.colours[chosen] : 0, k = info.raw.indices.contains(chosen) ? info.raw[chosen] : 0
                    RoundedRectangle(cornerRadius: 8).fill(colour(c)).frame(height: 70)
                    LabeledContent("Red, green, blue", value: "\(k & 15), \(k >> 8 & 15), \(k >> 4 & 15)")
                    LabeledContent("GREEN, BLUERED", value: String(format: "$%02X, $%02X", k >> 8, k & 255))
                    ColorPicker("Change it", selection: Binding(get: { colour(c) }, set: { change($0) }), supportsOpacity: false)
                }
                Section { Text("Sixteen at once, but a program can change them on the way down, and many do. Each sprite has a list of its own that says which of its colours is which of these.").foregroundStyle(.secondary) }
            }.formStyle(.grouped)
        }
    }

    private func details(_ s: Sprite) -> some View {
        VStack(alignment: .leading, spacing: 5) {
            if let i = one.image {
                Image(decorative: i, scale: 1).resizable().interpolation(.none).aspectRatio(contentMode: .fit).frame(maxWidth: .infinity).frame(height: 110).background(Color(white: 0.2), in: RoundedRectangle(cornerRadius: 6))
            }
            ChipRow("Type", s.type)
            ChipRow("Its block, its picture", String(format: "$%04X, $%04X", s.address, s.data))
            ChipRow("Picture", "\(one.width) × \(one.height), \(s.bits) bit\(s.bits == 1 ? "" : "s"), \(s.packed ? "packed" : "plain")")
            ChipRow("Stretch, tilt", "\(s.stretch.formatted()), \(s.tilt.formatted())\(s.flips.isEmpty ? "" : ", flipped \(s.flips)")")
            ChipRow("Collides as", s.collides ? "\(s.collision)" : "nothing")
            HStack(spacing: 2) { ForEach(Array(s.pens.prefix(1 << s.bits).enumerated()), id: \.offset) { _, p in RoundedRectangle(cornerRadius: 2).fill(info.colours.indices.contains(p) ? colour(info.colours[p]) : .clear).frame(height: 13) } }
        }.padding(12)
    }

    private func change(_ c: Color) {
        guard let n = NSColor(c).usingColorSpace(.sRGB) else { return }
        let v = [n.redComponent, n.greenComponent, n.blueComponent].map { Int(($0 * 15).rounded()) }
        machine.debugger.run("poke", ["space": "palette", "address": chosen, "value": v[1], "size": 1])
        machine.debugger.run("poke", ["space": "palette", "address": chosen + 16, "value": v[2] << 4 | v[0], "size": 1])
    }
    private func copy() {
        guard let i = drawn.image else { return }
        NSPasteboard.general.clearContents()
        NSPasteboard.general.writeObjects([NSImage(cgImage: i, size: .zero)])
    }
}

func colour(_ rgb: Int) -> Color { Color(red: Double(rgb >> 16 & 255) / 255, green: Double(rgb >> 8 & 255) / 255, blue: Double(rgb & 255) / 255) }
