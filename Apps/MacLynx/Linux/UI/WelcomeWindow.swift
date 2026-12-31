import LynxKit
import CGtk
import Foundation

/// The first thing MacLynx shows (unless Preferences says otherwise): its
/// three parts, the console, the Game Library and the debugger, and things
/// worth trying.
@MainActor
enum WelcomeWindow {
    private static var m: Machine { .shared }
    private static func go(_ run: () -> Void) { run(); Windows.dismiss(.welcome) }
    private static func play(_ n: Int) { if let u = Included.all[n].url { m.open(u) } }

    static func make() -> Window {
        let hero = Box(.horizontal, spacing: 32) {
            Box(.vertical, spacing: 12) {
                Label("Welcome to", style: "title-2", "dim-label").xalign(0)
                title()
                Label("The Atari Lynx, on your computer. Open a game and play, look through your library, or take the whole machine apart while it runs.", style: "title-4", "dim-label").xalign(0).wrap().maxWidthChars(44)
                LittleButtons.make(20).align(horizontal: GTK_ALIGN_START)
            }.expand(horizontal: true).align(vertical: GTK_ALIGN_CENTER)
            Handheld.make().align(vertical: GTK_ALIGN_CENTER)
        }
        let cards = Box(.horizontal, spacing: 18) {
            card("first", "input-gaming-symbolic", "The Console", "Either Lynx, with sprites that grow and shrink as they please, and the picture turned for games that are held on their end. Use a controller or the keyboard. Rewind when it goes wrong.", Art.scaling()) {
                if let g = GameLibrary.shared.recent.first { action("media-playback-start-symbolic", "Continue \(g.title)") { go { m.open(g.url, resume: m.hasResume(g.url)) } }.tooltip("Pick up where you left off") }
                action("video-display-symbolic", "Try a Demo") { go { play(0) } }.tooltip("One of the programs that come with \(App.name)")
                action("document-open-symbolic", "Open a Game…") { m.openGame() }.style("first").tooltip("A cartridge or a program: LNX, LYX or O, zipped or not. Or 65C02 source")
            }
            card("second", "view-grid-symbolic", "Game Library", "Drag in your games, or a whole folder of them, and they’re sorted, named and ready. With the Lynx Classics, a Top 25 to look out on your shelves.", Art.covers()) {
                action("input-gaming-symbolic", "Browse Games") { go { Windows.open(.library) } }.style("second")
            }
            card("third", "applications-engineering-symbolic", "The Debugger", "Step forwards, or backwards. Watch memory, see every sprite in the last picture, silence a channel, patch code as it runs, and find which routine is eating the frame.", Art.code()) {
                action("view-app-grid-symbolic", "Look at the Sprites") { go { Windows.open(.console); Windows.open(.video) } }
                action("applications-engineering-symbolic", "Open the Debugger") { go { Windows.open(.console); Windows.open(.debugger) } }.style("third")
            }
        }.homogeneous()
        let explore = Box(.horizontal, spacing: 12) {
            tile("network-server-symbolic", Look.sage, "Let an AI drive", "Connect an agent with MCP") { Windows.open(.agentSetup) }
            tile("weather-windy-symbolic", Look.amber, "Go for a glide", "Rings, clouds and scaled sprites") { go { play(1) } }
            tile("document-edit-symbolic", Look.ember, "Write something", "Open its source, and it runs") { go { play(2); Windows.open(.debugger) } }
            tile("starred-symbolic", Look.amber, "What’s new in \(WhatsNew.version)", "Everything in this version", new: WhatsNew.unseen) { Windows.open(.whatsNew) }
        }.homogeneous()
        let all = LaunchScreen.allCases
        let launch = DropDown(all.map(\.title), selected: all.firstIndex(of: LaunchScreen.preference) ?? 0) { AppSettings.store.set(all[$0].rawValue, forKey: LaunchScreen.key) }
        let footer = Box(.horizontal, spacing: 10) {
            Label("When \(App.name) opens, show", style: "dim-label")
            launch
            Spacer()
            Label("Menu ▸ Welcome to \(App.name) brings this back.", style: "dim-label")
        }
        let body = Box(.vertical, spacing: 24) { hero; cards; Label("Things to Try", style: "heading", "dim-label").xalign(0); explore; footer }.margin(top: 0, bottom: 22, start: 36, end: 36)
        let w = toolWindow("Welcome to \(App.name)", 1080, 930, header: HeaderBar(title: Label("")), ScrolledWindow(body, horizontal: GTK_POLICY_NEVER).expand())
        w.style("home")
        // (It's dark whatever the rest of the desktop is.)
        w.minimumSize(width: 900, height: 480)
        body.onDropFiles { u, _, _ in
            guard let f = u.first(where: Machine.canOpen) else { return false }
            go { m.open(f) }
            return true
        }
        // A game chosen from here has gone in.
        let before = m.consoles
        w.track { if m.consoles != before { MainLoop.after(0) { w.close() } } }
        return w
    }

    /// Its name, in the lamp's colours.
    private static func title() -> Widget {
        DrawingArea(width: 420, height: 80) { c, _, h in
            cairo_push_group(c.context)
            c.color(1, 1, 1)
            let font = "Sans Heavy 64px", m = c.measure(App.name, font: font)
            c.text(App.name, x: 0, y: (h - m.height) / 2, font: font)
            let letters = cairo_pop_group(c.context), p = cairo_pattern_create_linear(0, 12, 0, h - 12)
            for (at, k) in [(0.0, Look.amber), (1, Look.ember)] { cairo_pattern_add_color_stop_rgba(p, at, k.r, k.g, k.b, 1) }
            cairo_set_source(c.context, p)
            cairo_mask(c.context, letters)
            cairo_pattern_destroy(p)
            cairo_pattern_destroy(letters)
        }.align(horizontal: GTK_ALIGN_START).canTarget(false).accessibleLabel(App.name)
    }
    private static func action(_ icon: String, _ words: String, _ run: @escaping () -> Void) -> Button {
        Button(child: Box(.horizontal, spacing: 8) { Icon(icon); Label(words).ellipsize() }.align(horizontal: GTK_ALIGN_CENTER), run)
    }
    private static func card(_ style: String, _ icon: String, _ title: String, _ blurb: String, _ art: Widget, @WidgetList _ actions: () -> [Widget]) -> Widget {
        Box(.vertical, spacing: 12) {
            art.size(height: 132)
            Box(.horizontal, spacing: 8) { Icon(icon, size: 18).style("of-card"); Label(title, style: "title-2").xalign(0) }
            Label(blurb, style: "dim-label").xalign(0).wrap().align(vertical: GTK_ALIGN_START).expand(vertical: true)
            Box(.vertical, spacing: 8, actions)
        }.style("home-card", style)
    }
    private static func tile(_ icon: String, _ colour: Paint, _ title: String, _ detail: String, new: Bool = false, _ run: @escaping () -> Void) -> Widget {
        Button(child: Box(.horizontal, spacing: 12) {
            Icon(icon, size: 22).style(colour.r == Look.sage.r ? "sage" : colour.r == Look.ember.r ? "ember" : "amber")
            Box(.vertical, spacing: 2) { Label(title, style: "heading").xalign(0).ellipsize(); Label(detail, style: "caption", "dim-label").xalign(0).ellipsize() }.expand(horizontal: true)
            if new { Label("New", style: "new").align(vertical: GTK_ALIGN_CENTER) }
        }, run).style("explore")
    }
}

/// Something that moves, drawn so many times a second while it can be seen.
@MainActor
func moving(_ width: Int32, _ height: Int32, _ perSecond: Double, _ draw: @escaping @MainActor (Cairo, Double, Double, Double) -> Void) -> DrawingArea {
    let from = Date.now.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 3600), started = CACurrentMediaTime()
    let d = DrawingArea(width: width, height: height) { c, w, h in draw(c, w, h, from + CACurrentMediaTime() - started) }
    var last = 0.0
    d.onTick { _ in
        let t = CACurrentMediaTime()
        if t - last >= 1 / perSecond - 0.004 { last = t; d.queueDraw() }
        return true
    }
    return d.canTarget(false)
}

extension Cairo {
    /// A soft shadow under a rounded shape: a few of them, each a little larger.
    @MainActor func shadow(_ x: Double, _ y: Double, _ w: Double, _ h: Double, radius: Double, blur: Double, _ colour: Paint, _ alpha: Double) {
        let n = 8
        for i in 0..<n {
            let out = blur * (Double(i) / Double(n - 1) * 2 - 1) * 0.6
            roundedRectangle(x - out, y - out, w + out * 2, h + out * 2, radius: max(0, radius + out))
            paint(colour, alpha / Double(n))
            fill()
        }
    }
    func grey(_ v: Double, _ a: Double = 1) { color(v, v, v, a) }
}
private func grey(_ v: Double) -> Paint { Paint(v, v, v) }

/// The console's two options, and its two buttons, as bars and discs with the lamp's light on them.
@MainActor
enum LittleButtons {
    static func make(_ s: Double) -> Widget {
        let gap = s * 0.55
        return DrawingArea(width: Int32(s * 6.8 + gap * 3 + 8), height: Int32(s * 1.5 + 8)) { c, _, h in
            var x = 4.0
            let y = h / 2
            @MainActor func letter(_ l: String, _ at: Double, _ px: Double) {
                let font = "Sans Heavy \(Int(px.rounded()))px", m = c.measure(l, font: font)
                c.paint(Look.amber)
                c.text(l, x: at - m.width / 2, y: y - m.height / 2, font: font)
            }
            for l in ["1", "2"] {
                c.roundedRectangle(x, y - s * 0.4, s * 1.9, s * 0.8, radius: s * 0.4)
                c.shade((0, y - s * 0.4), (0, y + s * 0.4), [(grey(0.36), 1), (grey(0.22), 1)])
                letter(l, x + s * 0.95, s * 0.46)
                x += s * 1.9 + gap
            }
            for l in ["B", "A"] {
                let r = s * 0.75
                c.shadow(x, y - r, r * 2, r * 2, radius: r, blur: s * 0.25, Look.amber, 0.35)
                c.circle(x + r, y, radius: r)
                c.shade((0, y - r), (0, y + r), [(grey(0.34), 1), (grey(0.16), 1)])
                c.circle(x + r, y, radius: r - s * 0.045)
                c.paint(Look.amber, 0.85)
                c.stroke(width: s * 0.09)
                letter(l, x + r, s * 0.62)
                x += r * 2 + gap
            }
        }.align(horizontal: GTK_ALIGN_CENTER).canTarget(false)
    }
}

/// A wide, dark handheld, with its lamp on: a drawing of the idea of one, and nobody's in particular.
@MainActor
enum Handheld {
    static func make() -> Widget {
        // (With room round it for its shadow.)
        moving(540, 280, 30) { c, w, all, t in
            let x0 = 20.0, y0 = 12.0, w = w - 40, h = 236.0, r = h * 0.30
            c.shadow(x0, y0 + 12, w, h, radius: r, blur: 22, grey(0), 0.55)
            c.roundedRectangle(x0, y0, w, h, radius: r)
            c.shade((0, y0), (0, y0 + h), [(grey(0.31), 1), (grey(0.15), 1)])
            c.roundedRectangle(x0 + 0.75, y0 + 0.75, w - 1.5, h - 1.5, radius: r)
            let edge = cairo_pattern_create_linear(0, y0, 0, y0 + h)
            cairo_pattern_add_color_stop_rgba(edge, 0, 1, 1, 1, 0.28)
            cairo_pattern_add_color_stop_rgba(edge, 1, 0, 0, 0, 0.4)
            cairo_set_source(c.context, edge)
            cairo_pattern_destroy(edge)
            cairo_set_line_width(c.context, 1.5)
            cairo_stroke(c.context)

            // The pad, the screen and the buttons, side by side in the middle.
            let side = h * 0.32, gap = h * 0.07, sw = h * 1.16, sh = h * 0.77, left = x0 + (w - side * 2 - gap * 2 - sw) / 2, middle = y0 + h / 2
            pad(c, left + side / 2, middle, side / 2)
            let sx = left + side + gap, sy = middle - sh / 2
            c.shadow(sx, sy, sw, sh, radius: 12, blur: 14, Look.amber, 0.35)
            c.roundedRectangle(sx, sy, sw, sh, radius: 12); c.grey(0.07); c.fill()
            c.save()
            c.roundedRectangle(sx + 9, sy + 9, sw - 18, sh - 18, radius: 5)
            c.clip()
            c.translate(sx + 9, sy + 9)
            canyon(c, sw - 18, sh - 18, t)
            c.restore()
            let bx = sx + sw + gap + side / 2, apart = (42 + h * 0.10) / 2
            button(c, bx + h * 0.045, middle - apart)
            button(c, bx - h * 0.045, middle + apart)
        }.accessibleLabel("A wide handheld console, with a glider over a canyon at dusk on its screen")
    }
    private static func pad(_ c: Cairo, _ x: Double, _ y: Double, _ r: Double) {
        c.circle(x, y, radius: r); c.grey(0.12); c.fill()
        for i in 0..<4 {
            c.save()
            c.translate(x, y)
            cairo_rotate(c.context, Double(i) * .pi / 2)
            // (Round at its outer end only.)
            c.roundedRectangle(-10.5, -32, 21, 20, radius: 7)
            c.rectangle(-10.5, -20, 21, 14)
            cairo_set_fill_rule(c.context, CAIRO_FILL_RULE_WINDING)
            c.shade((0, -32), (0, -6), [(grey(0.40), 1), (grey(0.26), 1)])
            c.roundedRectangle(-4.5, -27, 9, 2.5, radius: 1.25); c.paint(Look.amber, 0.8); c.fill()
            c.restore()
        }
    }
    private static func button(_ c: Cairo, _ x: Double, _ y: Double) {
        c.shadow(x - 21, y - 18, 42, 42, radius: 21, blur: 5, grey(0), 0.5)
        c.circle(x, y, radius: 21)
        c.shade((0, y - 21), (0, y + 21), [(grey(0.42), 1), (grey(0.20), 1)])
        c.circle(x, y, radius: 20); c.paint(Look.amber, 0.85); c.stroke(width: 2)
    }

    /// What the console was good at: things coming at you, larger and larger.
    private static func canyon(_ c: Cairo, _ width: Double, _ height: Double, _ t: Double) {
        let across = 80, px = width / Double(across), down = Int(height / px) + 1, horizon = down * 5 / 9
        func dot(_ x: Int, _ y: Int, _ w: Int, _ h: Int, _ p: Paint) { c.paint(p); c.rectangle(Double(x) * px, Double(y) * px, Double(w) * px + 0.5, Double(h) * px + 0.5); c.fill() }
        // Dusk, two lines to a colour
        for y in stride(from: 0, to: horizon, by: 2) {
            let f = Double(y) / Double(horizon)
            dot(0, y, across, 2, Paint(0.16 + f * 0.82, 0.18 + f * 0.42, 0.36 - f * 0.14))
        }
        let sun = (x: 52, r: 7)
        for y in 0...sun.r { let w = Int(Double(sun.r * sun.r - y * y).squareRoot() + 0.5); dot(sun.x - w, horizon - y - 1, w * 2, 1, Paint(1, 0.88, 0.55)) }
        // Mesas on the skyline
        for (x, w, h) in [(2, 12, 5), (18, 7, 8), (31, 14, 4), (61, 9, 7), (72, 12, 5)] { dot(x, horizon - h, w, h, Paint(0.48, 0.22, 0.22)); dot(x - 1, horizon - h / 2, w + 2, h / 2, Paint(0.40, 0.18, 0.20)) }
        // The floor, in bands that come nearer
        for y in horizon..<down {
            let near = Double(y - horizon) + 1.2, band = Int(floor(30 / near + t * 2.4)) & 1
            dot(0, y, across, 1, band == 0 ? Paint(0.52, 0.27, 0.17) : Paint(0.42, 0.20, 0.15))
        }
        // Rings, each on its way
        for i in (0..<4).map({ i in (i, (t * 0.28 + Double(i) / 4).truncatingRemainder(dividingBy: 1)) }).sorted(by: { $0.1 < $1.1 }) {
            let z = 1 / (1.06 - i.1), turn = floor(t * 0.28 + Double(i.0) / 4), r = 0.9 * z
            let x = 40 + sin(turn * 2.1 + Double(i.0) * 1.7) * z * 1.7, y = Double(horizon) - 3 + cos(turn * 1.3 + Double(i.0)) * z * 0.9
            for a in 0..<28 { let k = Double(a) / 28 * 2 * .pi, w = max(1, Int(z / 5)); dot(Int(x + cos(k) * r), Int(y + sin(k) * r), w, w, a % 7 < 2 ? grey(1) : Look.amber) }
        }
        // The glider, from behind, leaning as it goes
        let lean = sin(t * 0.9), x = 38 + Int(lean * 8), y = down * 11 / 16 + Int(sin(t * 1.4) * 2)
        for n in -13...13 { dot(x + n, y + Int((Double(n) * lean * 0.28).rounded()), 1, abs(n) < 5 ? 2 : 1, n % 13 == 0 ? Look.ember : grey(abs(n) < 9 ? 0.96 : 0.82)) }
        dot(x - 1, y - 1, 3, 4, grey(0.72)); dot(x, y - 5, 1, 5, grey(0.9)); dot(x - 2, y - 5, 5, 1, grey(1))
    }
}

@MainActor
private enum Art {
    private static func back(_ c: Cairo, _ w: Double, _ h: Double, _ to: (Double, Double), _ a: (Paint, Double), _ b: (Paint, Double)) {
        c.roundedRectangle(0, 0, w, h, radius: 12)
        c.clip()
        c.rectangle(0, 0, w, h)
        c.shade((0, 0), to, [a, b])
    }
    /// One small picture at every size, coming nearer: what the console did that others couldn't.
    private static let moth = ["..a......a..", "...a....a...", "bbb.a..a.bbb", "bcbb.dd.bbcb", "bccbbddbbccb", ".bcbbddbbcb.", "..bbbddbbb..", ".bcb.dd.bcb.", ".bb..dd..bb.", "......d....."]
    private static let shades: [Character: Paint] = ["a": grey(0.75), "b": Look.amber, "c": Look.ember, "d": Paint(0.36, 0.22, 0.16)]
    static func scaling() -> Widget {
        moving(200, 132, 30) { c, w, h, t in
            back(c, w, h, (0, h), (Paint(0.10, 0.17, 0.24), 1), (Paint(0.20, 0.27, 0.29), 1))
            for i in (0..<7).map({ i in (i, (t * 0.22 + Double(i) / 7).truncatingRemainder(dividingBy: 1)) }).sorted(by: { $0.1 < $1.1 }) {
                // Each on its own line out from the middle.
                let near = pow(i.1, 2.2), dot = 0.6 + near * 9, angle = Double(i.0) * 2.4 + floor(t * 0.22 + Double(i.0) / 7) * 1.9
                let x = w / 2 + cos(angle) * near * w * 0.62, y = h / 2 + sin(angle) * near * h * 0.62, alpha = min(1, i.1 * 5) * min(1, (1 - i.1) * 6)
                // (A colour at a time, so that dots that touch are one shape and their edges don't show.)
                for (k, shade) in shades {
                    for (r, row) in moth.enumerated() { for (n, ch) in row.enumerated() where ch == k { c.rectangle(x + (Double(n) - 6) * dot, y + (Double(r) - 5) * dot, dot + 0.4, dot + 0.4) } }
                    c.paint(shade, alpha)
                    c.fill()
                }
            }
        }
    }
    /// Some covers, fanned out: the user's own, or the Classics'.
    static func covers() -> Widget {
        let l = GameLibrary.shared, mine = l.games.filter { l.cover($0) != nil }.prefix(5)
        let all: [Cover.What] = mine.count >= 5 ? mine.map { .of($0) } : [7, 2, 1, 3, 15].map { .of(Classic.all[$0]) }
        return DrawingArea(width: 200, height: 132) { c, w, h in
            back(c, w, h, (w, h), (Look.sage, 0.42), (Look.slate, 0.5))
            for i in [0, 4, 1, 3, 2] {
                let place = Double(i) - 2
                c.save()
                c.translate(w / 2 + place * 42, h / 2 + 48 + abs(place) * 7)
                cairo_rotate(c.context, place * 9 * .pi / 180)
                c.translate(-42, -84)
                c.shadow(0, 3, 84, 84, radius: 5, blur: 6, grey(0), 0.5)
                c.roundedRectangle(0, 0, 84, 84, radius: 5)
                c.clip()
                Cover.draw(c, all[i], 84, 84)
                c.restore()
            }
        }.canTarget(false)
    }
    /// Code scrolling past a breakpoint.
    private static let lines = ["lda     #<Rings", "sta     SCBNEXTL", "lda     #>Rings", "sta     SCBNEXTH", "lda     #1", "sta     SPRGO", "stz     CPUSLEEP", "bit     SPRSYS", "bmi     wait", "jsr     MoveRings", "inc     Ticks", "bra     Loop"]
    private static let places = [2, 3, 2, 3, 2, 3, 3, 3, 2, 3, 2, 2].reduce(into: [0x061A]) { $0.append($0.last! + $1) }
    static func code() -> Widget {
        moving(200, 132, 4) { c, w, h, t in
            back(c, w, h, (w, h), (Paint(0.24, 0.19, 0.13), 1), (Paint(0.09, 0.08, 0.07), 1))
            for row in 0..<7 {
                let i = (Int(t / 0.8) + row) % lines.count, y = h / 2 + (Double(row) - 3.5) * 18, font = "Monospace 12px"
                if row == 3 { c.paint(Look.amber); c.rectangle(0, y, w, 18); c.fill() }
                if i == 5 { c.paint(Look.ember); c.circle(16, y + 9, radius: 4); c.fill() }
                c.color(1, 1, 1, 0.35); c.text(String(format: "$%04X", places[i]), x: 28, y: y + 1, font: font)
                if row == 3 { c.color(0, 0, 0) } else { c.color(1, 1, 1, 0.85) }
                c.text(lines[i], x: 76, y: y + 1, font: font)
            }
        }
    }
}
