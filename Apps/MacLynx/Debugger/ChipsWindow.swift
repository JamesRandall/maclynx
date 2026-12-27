import LynxKit
import SwiftUI

/// Everything inside: the picture and what changes on its way down, the
/// sound, the timers, and Suzy.
struct ChipsWindow: View {
    enum Tab: String, CaseIterable, Identifiable { case raster = "Raster", sound = "Sound", timers = "Timers", everything = "The Rest"; var id: Self { self } }
    @State private var machine = Machine.shared
    @State private var tab: Tab
    init(tab: Tab = .raster) { _tab = State(initialValue: tab) }
    private var d: DebuggerModel { machine.debugger }

    var body: some View {
        let _ = d.hardwareNumber
        Group {
            switch tab {
            case .raster: RasterView(h: d.hardware)
            case .sound: SoundView(h: d.hardware)
            case .timers: TimersView(h: d.hardware)
            case .everything:
                ScrollView { HStack(alignment: .top, spacing: 40) { VStack(alignment: .leading, spacing: 16) { PictureRows(h: d.hardware) }; VStack(alignment: .leading, spacing: 16) { RestRows(h: d.hardware) } }.padding(20) }
            }
        }
        .frame(minWidth: 760, maxWidth: .infinity, minHeight: 480, maxHeight: .infinity)
        .navigationTitle("Hardware")
        .navigationSubtitle(machine.isOn ? machine.paused ? "Paused" : "Running" : "The console’s off")
        .toolbar { ToolbarItem(placement: .principal) { Picker("Show", selection: $tab) { ForEach(Tab.allCases) { Text($0.rawValue).tag($0) } }.pickerStyle(.segmented) } }
        .onAppear { d.watchers += 1; d.wantsHardware += 1; d.refresh() }
        .onDisappear { d.watchers -= 1; d.wantsHardware -= 1 }
        .disabled(!machine.isOn)
    }
}

/// Asks for something again and again, while it's looked at.
struct Polling<T: Sendable>: ViewModifier {
    let every: Duration
    let ask: @Sendable (Lynx) throws -> T
    let take: (T) -> Void
    func body(content: Content) -> some View {
        content.task(id: Machine.shared.consoles) {
            while !Task.isCancelled {
                if let v = try? await Machine.shared.host?.answer(ask), !Task.isCancelled { take(v) }
                try? await Task.sleep(for: every)
            }
        }
    }
}
extension View {
    func polling<T: Sendable>(_ every: Duration, _ ask: @escaping @Sendable (Lynx) throws -> T, _ take: @escaping (T) -> Void) -> some View { modifier(Polling(every: every, ask: ask, take: take)) }
}

private func part(_ h: JSON, _ k: String) -> JSON { h[k] as? JSON ?? [:] }
private func names(_ v: Any?) -> String { let l = v as? [String] ?? []; return l.isEmpty ? "none" : l.joined(separator: ", ") }
private func yes(_ v: Any?) -> Bool { v as? Bool ?? false }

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
    var colour: Color { switch self { case .colour: .yellow; case .place: .cyan; case .other: .pink } }
}

/// The last frame, with a dot wherever a register was written.
private struct RasterView: View {
    let h: JSON
    struct Write: Identifiable, Sendable { var id: Int, line: Int, dot: Int, x: Int, y: Int, register: Int, name: String, value: Int }
    struct Shot: Sendable { var image: CGImage?, width: Int, lines: Int, writes: [Write], total: Int }
    @State private var shot: Shot?
    @State private var dots = 1.0
    @State private var selection: Int?
    var body: some View {
        HSplitView {
            VStack(spacing: 0) {
                GeometryReader { g in
                    ZStack(alignment: .topLeading) {
                        if let s = shot, let i = s.image {
                            Image(decorative: i, scale: 1).resizable().interpolation(.none)
                            Canvas { c, size in
                                let (x, y) = (size.width / Double(max(1, s.width)), size.height / Double(s.lines))
                                for w in s.writes where (0..<s.lines).contains(w.y) {
                                    // (Those at the sides are between the lines.)
                                    let r = w.id == selection ? 6.0 : 2.5, px = min(max(0, Double(w.x) * x), size.width) - r
                                    c.fill(Path(ellipseIn: CGRect(x: px, y: (Double(w.y) + 0.5) * y - r, width: r * 2, height: r * 2)), with: .color(WriteKind(w.register).colour))
                                }
                            }.opacity(dots)
                        }
                    }.frame(width: g.size.width, height: g.size.height)
                }.aspectRatio(160 / 102, contentMode: .fit).frame(maxWidth: .infinity, maxHeight: .infinity).background(.black)
                HStack {
                    ForEach(WriteKind.allCases, id: \.self) { k in Label { Text(k.rawValue) } icon: { Circle().fill(k.colour).frame(width: 9, height: 9) }.font(.caption) }
                    Spacer()
                    Slider(value: $dots, in: 0...1) { Text("Dots") }.frame(width: 150)
                }.padding(10)
            }.frame(minWidth: 460, maxWidth: .infinity)
            VStack(alignment: .leading, spacing: 0) {
                VStack(alignment: .leading, spacing: 10) {
                    Text("What was written to the display last frame, and where the picture had got to. The way the console sees it, if it’s turned.").font(.callout)
                    Text("\(shot?.total ?? 0) writes").font(.caption).foregroundStyle(.secondary)
                }.padding(12)
                Table(shot?.writes ?? [], selection: $selection) {
                    TableColumn("Line, dot") { w in Text("\(w.line), \(w.dot)").monospacedDigit() }.width(70)
                    TableColumn("Register") { w in Text(w.name) }.width(130)
                    TableColumn("Value") { w in Text(String(format: "$%02X", w.value)).monospaced() }.width(48)
                }
            }.frame(minWidth: 280, idealWidth: 310, maxWidth: 380)
        }
        .polling(.milliseconds(200), { s in
            let l = s.object("picture_log", ["max": 3000]), p = s.picture(of: "screen", ["turned": false])
            let w = (l["changes"] as? [JSON] ?? []).enumerated().map { i, w in
                Write(id: i, line: w["line"] as? Int ?? 0, dot: w["dot"] as? Int ?? 0, x: w["x"] as? Int ?? 0, y: w["y"] as? Int ?? 0, register: w["register"] as? Int ?? 0, name: w["name"] as? String ?? "", value: w["value"] as? Int ?? 0)
            }
            return Shot(image: p.flatMap { CGImage.pixels($0.pixels, width: $0.width, height: $0.height) }, width: 160, lines: 102, writes: w, total: l["total"] as? Int ?? w.count)
        }, { shot = $0 })
        .onDisappear { Machine.shared.host?.send { _ = try? $0.command("options", ["logPicture": false]) } }
    }
}

struct PictureRows: View {
    let h: JSON
    var body: some View {
        let p = part(h, "picture"), z = part(h, "suzy"), sums = part(z, "sums"), offset = z["offset"] as? [Int] ?? [0, 0]
        ChipGroup("The Picture") {
            ChipRow("From", hex(p["address"]) + (yes(p["flipped"]) ? ", backwards" : ""))
            ChipRow("Turned", ["right": "to the right", "left": "to the left", "over": "upside down"][p["turn"] as? String ?? ""] ?? "no")
            ChipRow("Line, dot", "\(p["line"] ?? 0) of \(p["lines"] ?? 0), \(p["dot"] ?? 0)")
            ChipRow("Frame", "\(p["frame"] ?? 0)")
            ChipRow("Frames a second", (p["refresh"] as? Double ?? 0).formatted(.number.precision(.fractionLength(2))))
            ChipRow("Display", yes(p["on"]) ? "on" : "off")
            HStack(spacing: 2) { ForEach(Array((p["colours"] as? [JSON] ?? []).enumerated()), id: \.offset) { n, c in RoundedRectangle(cornerRadius: 2).fill(shade(c["rgb"])).frame(height: 16).help("Pen \(n)") } }
        }
        ChipGroup("Suzy") {
            ChipRow("Now", yes(z["asleep"]) ? "drawing, as the processor sleeps" : yes(z["busy"]) ? "ready to draw" : "idle")
            ChipRow("Sprites", "\(z["sprites"] ?? 0) last frame")
            ChipRow("Drawing at", hex(z["drawing"]))
            ChipRow("Collisions at", yes(z["colliding"]) ? hex(z["collisions"]) : "off")
            ChipRow("Offset", "\(offset[0]), \(offset[1])")
            ChipRow("Last sprite, next", "\(hex(z["sprite"])), \(hex(z["next"]))")
            ChipRow("Sums", yes(sums["busy"]) ? "working" : "\(yes(sums["signed"]) ? "signed" : "unsigned")\(yes(sums["adding"]) ? ", adding up" : "")")
            ChipRow("EFGH, JKLM", String(format: "$%08X, $%08X", u32(sums["efgh"]), u32(sums["jklm"])))
            ChipRow("Pad", yes(z["leftHanded"]) ? "left-handed" : "right-handed")
        }
    }
}
private func hex(_ v: Any?) -> String { Lynx.hex(v) }
/// One of the core's colours.
private func shade(_ v: Any?) -> Color { let c = Int(u32(v)); return colour((c & 0xFF) << 16 | c & 0xFF00 | c >> 16 & 0xFF) }

struct InterruptRows: View {
    let h: JSON
    var body: some View {
        ChipGroup("Interrupts") {
            ForEach(Array((part(h, "interrupts")["list"] as? [JSON] ?? []).enumerated()), id: \.offset) { _, i in
                let what = i["what"] as? String ?? "", name = i["name"] as? String ?? ""
                ChipRow(what.isEmpty || what == name ? name : "\(name), \(what.lowercased())", "\(yes(i["disabled"]) ? "off" : "on")\(yes(i["asking"]) ? ", waiting" : "")")
            }
        }
    }
}

private struct RestRows: View {
    let h: JSON
    var body: some View {
        let c = part(h, "cartridge"), s = part(h, "serial"), m = part(h, "memory")
        ChipGroup("What the Processor Sees") {
            ChipRow("$FC00", yes(m["suzy"]) ? "Suzy" : "RAM")
            ChipRow("$FD00", yes(m["mikey"]) ? "Mikey" : "RAM")
            ChipRow("$FE00", yes(m["rom"]) ? "Boot ROM" : "RAM")
            ChipRow("$FFFA", yes(m["vectors"]) ? "Boot ROM’s vectors" : "RAM")
        }
        ChipGroup("The Cartridge") {
            ChipRow("Block, and byte in it", "\(c["block"] ?? 0), \(c["offset"] ?? 0)")
            ChipRow("EEPROM", c["eeprom"] as? String ?? "none")
        }
        ChipGroup("Buttons") { ChipRow("Held", names(((h["pads"] as? [JSON])?.first)?["buttons"])) }
        ChipGroup("Serial Port") {
            let baud = s["baud"] as? Double ?? 0
            ChipRow("Speed", baud > 0 ? "\(Int(baud)) baud" : "off")
            ChipRow("Control, status", String(format: "$%02X, $%02X", s["control"] as? Int ?? 0, s["status"] as? Int ?? 0))
        }
        InterruptRows(h: h)
    }
}

private struct TimersView: View {
    let h: JSON
    var body: some View {
        let l = h["timers"] as? [JSON] ?? []
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                Text("Eight that count down, and can be linked so one counts another’s. Two of them make the picture’s lines and frames, and one’s the serial port’s.").font(.callout).foregroundStyle(.secondary)
                Grid(alignment: .leading, horizontalSpacing: 26, verticalSpacing: 9) {
                    GridRow { ForEach(["Timer", "For", "Now", "From", "Counting", "Again", "Interrupt", "Rate"], id: \.self) { Text($0).foregroundStyle(.secondary) } }
                    Divider()
                    ForEach(Array(l.enumerated()), id: \.offset) { n, t in
                        let on = yes(t["on"]), hz = t["hz"] as? Double ?? 0
                        GridRow {
                            Text("\(n)").bold()
                            Text(t["what"] as? String ?? "")
                            ZStack(alignment: .leading) {
                                RoundedRectangle(cornerRadius: 3).fill(.quaternary).frame(width: 128, height: 14)
                                RoundedRectangle(cornerRadius: 3).fill(on ? Theme.amber : .secondary).frame(width: 128 * Double(t["count"] as? Int ?? 0) / Double(max(1, t["reload"] as? Int ?? 0)), height: 14)
                            }.frame(width: 128, alignment: .leading).clipped()
                            Text("\(t["reload"] as? Int ?? 0)")
                            Text(!on ? "off" : t["step"] as? String == "Linked" ? "the one before" : "each \(t["step"] as? String ?? "")")
                            Text(yes(t["repeats"]) ? "yes" : "once")
                            Text(yes(t["interrupt"]) ? "yes" : "no")
                            Text(hz > 0 ? "\(hz.formatted(.number.precision(.fractionLength(hz < 1000 ? 2 : 0)))) Hz" : "")
                        }.font(.callout).monospacedDigit().foregroundStyle(on ? .primary : .secondary)
                    }
                }
            }.padding(20).frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}

/// The four channels, to look at and to silence.
struct VoicesView: View {
    let h: JSON
    var compact = false
    var body: some View {
        let l = part(h, "sound")["voices"] as? [JSON] ?? []
        Text(compact ? "Click a channel to silence it." : "Four alike, each a shift register that makes tones, buzzes or noise by what’s fed back; or plays samples. Click one to silence it.").font(.caption).foregroundStyle(.secondary)
        HStack(spacing: compact ? 6 : 18) {
            ForEach(Array(l.enumerated()), id: \.offset) { n, v in
                let muted = yes(v["muted"]), kind = v["kind"] as? String ?? "", name = v["name"] as? String ?? ""
                let level = Double(v["level"] as? Int ?? 0) / 1023
                Button { Machine.shared.mute(voices: l.enumerated().reduce(0) { $0 | (yes($1.element["muted"]) ? 1 << $1.offset : 0) } ^ 1 << n) } label: {
                    VStack(spacing: 3) {
                        ZStack(alignment: .bottom) {
                            RoundedRectangle(cornerRadius: 4).fill(.quaternary)
                            RoundedRectangle(cornerRadius: 4).fill(muted ? Color.gray : kind == "noise" ? Theme.sage : kind == "tone" ? Theme.ember : Theme.amber).frame(height: (compact ? 40 : 120) * min(1, max(0, level)))
                        }.frame(height: compact ? 40 : 120)
                        Text(compact ? "\(n)" : name).font(.caption.bold()).lineLimit(1).strikethrough(muted).foregroundStyle(muted ? .red : .primary)
                    }.contentShape(Rectangle())
                }.buttonStyle(.plain).help(name).accessibilityLabel("\(name)\(muted ? ", silenced" : "")")
            }
        }
    }
}

/// A shift register's twelve bits: those fed back are ringed.
private struct ShiftBits: View {
    let shift: Int, taps: Int, on: Bool
    var body: some View {
        HStack(spacing: 2) {
            ForEach((0..<12).reversed(), id: \.self) { i in
                RoundedRectangle(cornerRadius: 2).fill(shift >> i & 1 == 1 ? on ? Theme.amber : .secondary : Color.primary.opacity(0.08)).frame(width: 11, height: 16)
                    .overlay { if taps >> i & 1 == 1 { RoundedRectangle(cornerRadius: 2).strokeBorder(Theme.ember, lineWidth: 1.5) } }
            }
        }
    }
}

private struct SoundView: View {
    let h: JSON
    var body: some View {
        let s = part(h, "sound"), all = s["voices"] as? [JSON] ?? []
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                VoicesView(h: h)
                Grid(alignment: .leading, horizontalSpacing: 22, verticalSpacing: 9) {
                    GridRow { ForEach(["Channel", "Now", "Register, and what’s fed back", "Pitch", "Step", "Loudness", "Left, right"], id: \.self) { Text($0).foregroundStyle(.secondary) } }
                    Divider()
                    ForEach(Array(all.enumerated()), id: \.offset) { _, v in
                        let kind = v["kind"] as? String ?? "", on = v["phase"] as? String == "on", side = v["volume"] as? [Int] ?? [0, 0], hz = v["hz"] as? Double ?? 0
                        GridRow {
                            Text(v["name"] as? String ?? "")
                            Text(kind == "direct" ? "samples, or off" : !on ? "off" : ["tone": "a tone", "integrated": "a softer tone", "noise": "noise"][kind] ?? kind)
                            ShiftBits(shift: v["shift"] as? Int ?? 0, taps: v["feedback"] as? Int ?? 0, on: on)
                            Text(hz > 0 && on ? "\(Int(hz)) Hz" : "")
                            Text(v["step"] as? String ?? "")
                            Text("\(v["loudness"] as? Int ?? 0)")
                            Text("\(side[0]), \(side[1])")
                        }.font(.callout).monospacedDigit()
                    }
                }
                ChipRow("Stereo", yes(s["stereo"]) ? String(format: "yes: panning $%02X, silenced $%02X", s["panning"] as? Int ?? 0, s["silenced"] as? Int ?? 0) : "no: only the Lynx II has it").frame(maxWidth: 420)
            }.padding(20)
        }
    }
}
