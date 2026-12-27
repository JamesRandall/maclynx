import SwiftUI

/// The first thing MacLynx shows (unless Settings says otherwise): its
/// three parts, the console, the Game Library and the debugger, and things
/// worth trying. (After MacBeeb's and MacArch's.)
struct WelcomeScreen: View {
    static let title = "Welcome to MacLynx"
    @AppStorage(LaunchScreen.key, store: AppSettings.store) private var launch = LaunchScreen.preference
    @State private var library = GameLibrary.shared
    @State private var unseen = WhatsNew.unseen

    var body: some View {
        VStack(alignment: .leading, spacing: 26) {
            hero
            HStack(alignment: .top, spacing: 18) { consoleCard; gamesCard; debugCard }
                .fixedSize(horizontal: false, vertical: true)
            explore
            footer
        }
        .padding(.horizontal, 36).padding(.top, 30).padding(.bottom, 22)
        .frame(width: 1060)
        .background(HomeBackground())
        .preferredColorScheme(.dark)
        .dropDestination(for: URL.self) { urls, _ in
            guard let u = urls.first(where: Machine.canOpen) else { return false }
            go { Machine.shared.open(u) }
            return true
        }
    }

    private func go(_ action: () -> Void) {
        action()
        Windows.dismiss?(id: Windows.ID.welcome.rawValue)
    }

    // MARK: Hero

    private var hero: some View {
        HStack(alignment: .center, spacing: 32) {
            VStack(alignment: .leading, spacing: 12) {
                Text("Welcome to").font(.title2.weight(.medium)).foregroundStyle(.secondary)
                Text("MacLynx")
                    .font(.system(size: 64, weight: .heavy, design: .rounded))
                    .foregroundStyle(LinearGradient(colors: [Theme.amber, Theme.ember], startPoint: .top, endPoint: .bottom))
                Text("The Atari Lynx, on your Mac. Open a game and play, look through your library, or take the whole machine apart while it runs.")
                    .font(.title3).foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: 420, alignment: .leading)
                ButtonRow().padding(.top, 4)
            }
            Spacer(minLength: 0)
            HandheldArt().frame(width: 500, height: 236)
        }
    }

    // MARK: The three parts

    private var consoleCard: some View {
        WelcomeCard(colour: Theme.amber, symbol: "gamecontroller", title: "The Console",
                    blurb: "Either Lynx, with sprites that grow and shrink as they please, and the picture turned for games that are held on their end. Use a controller or the keyboard. Rewind when it goes wrong.") {
            ScalingArt()
        } actions: {
            if let g = library.recent.first {
                Button { go { Machine.shared.open(g.url, resume: Machine.shared.hasResume(g.url)) } } label: {
                    Label("Continue \(g.title)", systemImage: "play.fill").lineLimit(1).frame(maxWidth: .infinity)
                }
                .buttonStyle(.bordered).controlSize(.large)
                .help("Pick up where you left off")
            }
            Button { if let u = Included.all[0].url { go { Machine.shared.open(u) } } } label: { Label("Try a Demo", systemImage: "sparkles.tv").frame(maxWidth: .infinity) }
                .buttonStyle(.bordered).controlSize(.large)
                .help("One of the programs that come with MacLynx")
            Button { let m = Machine.shared; m.openGame(); if m.isOn { go {} } } label: { Label("Open a Game…", systemImage: "square.and.arrow.down").frame(maxWidth: .infinity) }
                .buttonStyle(.borderedProminent).tint(Theme.ember).controlSize(.large)
                .help("A cartridge or a program: LNX, LYX or O, zipped or not. Or 65C02 source")
        }
    }

    private var gamesCard: some View {
        WelcomeCard(colour: Theme.sage, symbol: "books.vertical", title: "Game Library",
                    blurb: "Drag in your games, or a whole folder of them, and they’re sorted, named and ready. With the Lynx Classics, a Top 25 to look out on your shelves.") {
            CoverFan()
        } actions: {
            Button { go { Windows.open(.library) } } label: { Label("Browse Games", systemImage: "gamecontroller").frame(maxWidth: .infinity) }
                .buttonStyle(.borderedProminent).tint(Color(red: 0.20, green: 0.48, blue: 0.36)).controlSize(.large)
        }
    }

    private var debugCard: some View {
        WelcomeCard(colour: Theme.ember, symbol: "ladybug", title: "The Debugger",
                    blurb: "Step forwards, or backwards. Watch memory, see every sprite in the last picture, silence a channel, patch code as it runs, and find which routine is eating the frame.") {
            CodeArt()
        } actions: {
            Button { go { Windows.open(.console); Windows.open(.video) } } label: { Label("Look at the Sprites", systemImage: "square.grid.3x3.square").frame(maxWidth: .infinity) }
                .buttonStyle(.bordered).controlSize(.large)
            Button { go { Windows.open(.console); Windows.open(.debugger) } } label: { Label("Open the Debugger", systemImage: "hammer").frame(maxWidth: .infinity) }
                .buttonStyle(.borderedProminent).tint(Theme.ember).controlSize(.large)
        }
    }

    // MARK: Explore

    private var explore: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("Things to Try").font(.headline).foregroundStyle(.secondary)
            HStack(spacing: 12) {
                ExploreTile(symbol: "brain", colour: Theme.sage, title: "Let an AI drive", detail: "Connect an agent with MCP") { Windows.open(.agentSetup) }
                ExploreTile(symbol: "wind", colour: Theme.amber, title: "Go for a glide", detail: "Rings, clouds and scaled sprites") { if let u = Included.all[1].url { go { Machine.shared.open(u) } } }
                ExploreTile(symbol: "hammer", colour: Theme.ember, title: "Write something", detail: "Open its source, and it runs") {
                    if let u = Included.all[2].url { go { Machine.shared.open(u); Windows.open(.debugger) } }
                }
                ExploreTile(symbol: "gift", colour: Theme.amber, title: "What’s new in \(WhatsNew.version)", detail: "Everything in this version", badge: unseen ? "New" : nil) {
                    unseen = false
                    Windows.open(.whatsNew)
                }
            }
        }
    }

    private var footer: some View {
        HStack(spacing: 10) {
            Text("When MacLynx opens, show").foregroundStyle(.secondary)
            Picker("When MacLynx opens, show", selection: $launch) { ForEach(LaunchScreen.allCases) { Text($0.title).tag($0) } }.labelsHidden().fixedSize()
            Spacer()
            Text("Window ▸ Welcome to MacLynx brings this back.").font(.callout).foregroundStyle(.tertiary)
        }
    }
}

// MARK: - Pieces

private struct WelcomeCard<Art: View, Actions: View>: View {
    let colour: Color
    let symbol: String
    var fallback: String?
    let title: String
    let blurb: String
    @ViewBuilder var art: Art
    @ViewBuilder var actions: Actions
    @State private var hovering = false

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            art.frame(height: 132).frame(maxWidth: .infinity).clipShape(RoundedRectangle(cornerRadius: 12))
            HStack(spacing: 8) {
                Image(systemName: NSImage(systemSymbolName: symbol, accessibilityDescription: nil) == nil ? fallback ?? "square" : symbol).foregroundStyle(colour)
                Text(title).font(.title2.weight(.bold))
            }
            Text(blurb).font(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
            VStack(spacing: 8) { actions }
        }
        .padding(16)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background { RoundedRectangle(cornerRadius: 18).fill(.white.opacity(hovering ? 0.10 : 0.06)) }
        .overlay {
            RoundedRectangle(cornerRadius: 18)
                .strokeBorder(LinearGradient(colors: [colour.opacity(hovering ? 0.9 : 0.4), Color.white.opacity(0.06)], startPoint: .top, endPoint: .bottom), lineWidth: 1.5)
        }
        .shadow(color: Color.black.opacity(hovering ? 0.45 : 0.25), radius: hovering ? 22 : 10, y: 4)
        .scaleEffect(hovering ? 1.012 : 1)
        .animation(.snappy(duration: 0.2), value: hovering)
        .onHover { hovering = $0 }
    }
}

private struct ExploreTile: View {
    let symbol: String, colour: Color, title: String, detail: String
    var badge: String?
    let action: () -> Void
    @State private var hovering = false

    var body: some View {
        Button(action: action) {
            HStack(spacing: 12) {
                Image(systemName: symbol).font(.title2).foregroundStyle(colour).frame(width: 30)
                VStack(alignment: .leading, spacing: 2) {
                    Text(title).font(.callout.weight(.semibold)).lineLimit(1)
                    Text(detail).font(.caption).foregroundStyle(.secondary).lineLimit(1)
                }
                Spacer(minLength: 0)
                if let badge { Text(badge).font(.caption.weight(.bold)).padding(.horizontal, 7).padding(.vertical, 3).foregroundStyle(.white).background(colour, in: Capsule()) }
            }
            .padding(12)
            .frame(maxWidth: .infinity)
            .background(.white.opacity(hovering ? 0.11 : 0.06), in: RoundedRectangle(cornerRadius: 12))
            .overlay { RoundedRectangle(cornerRadius: 12).strokeBorder(hovering ? colour.opacity(0.7) : Color.white.opacity(0.08), lineWidth: 1.5) }
            .contentShape(RoundedRectangle(cornerRadius: 12))
        }
        .buttonStyle(.plain)
        .onHover { hovering = $0 }
        .animation(.snappy(duration: 0.15), value: hovering)
    }
}

private struct HomeBackground: View {
    var body: some View {
        ZStack {
            LinearGradient(colors: [Color(red: 0.17, green: 0.175, blue: 0.195), Theme.coal], startPoint: .top, endPoint: .bottom)
            RadialGradient(colors: [Theme.amber.opacity(0.20), .clear], center: UnitPoint(x: 0.76, y: 0.16), startRadius: 0, endRadius: 560)
            RadialGradient(colors: [Theme.sage.opacity(0.07), .clear], center: UnitPoint(x: 0, y: 1), startRadius: 0, endRadius: 600)
        }
        .ignoresSafeArea()
    }
}

/// The console's two buttons, and the two options, as bars and discs of amber light.
struct ButtonRow: View {
    var size = 20.0
    var body: some View {
        HStack(spacing: size * 0.55) {
            ForEach(["1", "2"], id: \.self) { l in
                Capsule().fill(LinearGradient(colors: [Color(white: 0.36), Color(white: 0.22)], startPoint: .top, endPoint: .bottom)).frame(width: size * 1.9, height: size * 0.8)
                    .overlay { Text(l).font(.system(size: size * 0.46, weight: .bold, design: .rounded)).foregroundStyle(Theme.amber) }
            }
            ForEach(["B", "A"], id: \.self) { l in
                Circle().fill(LinearGradient(colors: [Color(white: 0.34), Color(white: 0.16)], startPoint: .top, endPoint: .bottom))
                    .frame(width: size * 1.5, height: size * 1.5)
                    .overlay { Circle().strokeBorder(Theme.amber.opacity(0.85), lineWidth: size * 0.09) }
                    .overlay { Text(l).font(.system(size: size * 0.62, weight: .heavy, design: .rounded)).foregroundStyle(Theme.amber) }
                    .shadow(color: Theme.amber.opacity(0.35), radius: size * 0.2)
            }
        }
        .accessibilityHidden(true)
    }
}

/// One small picture at every size, coming nearer: what the console did that others couldn't.
private struct ScalingArt: View {
    private static let moth = ["..a......a..", "...a....a...", "bbb.a..a.bbb", "bcbb.dd.bbcb", "bccbbddbbccb", ".bcbbddbbcb.", "..bbbddbbb..", ".bcb.dd.bcb.", ".bb..dd..bb.", "......d....."]
    private static let shades: [Character: Color] = ["a": Color(white: 0.75), "b": Theme.amber, "c": Theme.ember, "d": Color(red: 0.36, green: 0.22, blue: 0.16)]
    var body: some View {
        TimelineView(.animation(minimumInterval: 1 / 30)) { c in
            let t = c.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 3600)
            Canvas { g, size in
                g.fill(Path(CGRect(origin: .zero, size: size)), with: .linearGradient(Gradient(colors: [Color(red: 0.10, green: 0.17, blue: 0.24), Color(red: 0.20, green: 0.27, blue: 0.29)]), startPoint: .zero, endPoint: CGPoint(x: 0, y: size.height)))
                for i in (0..<7).map({ i in (i, (t * 0.22 + Double(i) / 7).truncatingRemainder(dividingBy: 1)) }).sorted(by: { $0.1 < $1.1 }) {
                    // Each on its own line out from the middle.
                    let near = pow(i.1, 2.2), dot = 0.6 + near * 9, angle = Double(i.0) * 2.4 + floor(t * 0.22 + Double(i.0) / 7) * 1.9
                    let x = size.width / 2 + cos(angle) * near * size.width * 0.62, y = size.height / 2 + sin(angle) * near * size.height * 0.62
                    for (r, row) in Self.moth.enumerated() {
                        for (n, ch) in row.enumerated() {
                            guard let s = Self.shades[ch] else { continue }
                            g.fill(Path(CGRect(x: x + (Double(n) - 6) * dot, y: y + (Double(r) - 5) * dot, width: dot + 0.4, height: dot + 0.4)), with: .color(s.opacity(min(1, i.1 * 5) * min(1, (1 - i.1) * 6))))
                        }
                    }
                }
            }
        }
        .accessibilityHidden(true)
    }
}

/// Some covers, fanned out: the user's own, or the Classics'.
private struct CoverFan: View {
    @State private var library = GameLibrary.shared
    var body: some View {
        ZStack {
            LinearGradient(colors: [Theme.sage.opacity(0.42), Theme.slate.opacity(0.5)], startPoint: .topLeading, endPoint: .bottomTrailing)
            let mine = library.games.filter { library.cover($0) != nil }.prefix(5)
            ForEach(0..<5) { i in
                let place = Double(i) - 2
                Group {
                    if mine.count >= 5 { CoverView(game: mine[i]) } else { DrawnCover(classic: Classic.all[[7, 2, 1, 3, 15][i]]) }
                }
                .frame(width: 84, height: 84)
                .clipShape(RoundedRectangle(cornerRadius: 5))
                .shadow(color: .black.opacity(0.5), radius: 6, y: 3)
                .rotationEffect(.degrees(place * 9), anchor: .bottom)
                .offset(x: place * 42, y: abs(place) * 7 + 6)
                .zIndex(-abs(place))
            }
        }
        .accessibilityHidden(true)
    }
}

/// Code scrolling past a breakpoint.
private struct CodeArt: View {
    static let code = ["lda     #<Rings", "sta     SCBNEXTL", "lda     #>Rings", "sta     SCBNEXTH", "lda     #1", "sta     SPRGO", "stz     CPUSLEEP", "bit     SPRSYS", "bmi     wait", "jsr     MoveRings", "inc     Ticks", "bra     Loop"]
    static let places = [2, 3, 2, 3, 2, 3, 3, 3, 2, 3, 2, 2].reduce(into: [0x061A]) { $0.append($0.last! + $1) }
    var body: some View {
        TimelineView(.periodic(from: .now, by: 0.8)) { c in
            let n = Int(c.date.timeIntervalSinceReferenceDate / 0.8)
            ZStack(alignment: .leading) {
                LinearGradient(colors: [Color(red: 0.24, green: 0.19, blue: 0.13), Color(red: 0.09, green: 0.08, blue: 0.07)], startPoint: .topLeading, endPoint: .bottomTrailing)
                VStack(alignment: .leading, spacing: 2) {
                    ForEach(0..<7) { row in
                        let i = (n + row) % Self.code.count
                        HStack(spacing: 8) {
                            Circle().fill(i == 5 ? Theme.ember : .clear).frame(width: 8, height: 8)
                            Text(String(format: "$%04X", Self.places[i])).foregroundStyle(.white.opacity(0.35))
                            Text(Self.code[i]).foregroundStyle(row == 3 ? Color.black : .white.opacity(0.85)).lineLimit(1)
                            Spacer(minLength: 0)
                        }
                        .padding(.horizontal, 12)
                        .background(row == 3 ? Theme.amber : .clear)
                    }
                }
                .font(.system(size: 11.5, weight: .medium, design: .monospaced))
            }
        }
        .accessibilityHidden(true)
    }
}

/// A wide, dark handheld, with its lamp on: a drawing of the idea of one, and nobody's in particular.
struct HandheldArt: View {
    var body: some View {
        GeometryReader { g in
            let h = g.size.height
            ZStack {
                RoundedRectangle(cornerRadius: h * 0.30, style: .continuous)
                    .fill(LinearGradient(colors: [Color(white: 0.31), Color(white: 0.15)], startPoint: .top, endPoint: .bottom))
                    .overlay { RoundedRectangle(cornerRadius: h * 0.30, style: .continuous).strokeBorder(LinearGradient(colors: [.white.opacity(0.28), .black.opacity(0.4)], startPoint: .top, endPoint: .bottom), lineWidth: 1.5) }
                    .shadow(color: .black.opacity(0.55), radius: 22, y: 12)
                HStack(spacing: h * 0.07) {
                    pad.frame(width: h * 0.32, height: h * 0.32)
                    CanyonScreen()
                        .clipShape(RoundedRectangle(cornerRadius: 5))
                        .padding(9)
                        .background(RoundedRectangle(cornerRadius: 12).fill(Color(white: 0.07)))
                        .shadow(color: Theme.amber.opacity(0.35), radius: 14)
                        .frame(width: h * 1.16, height: h * 0.77)
                    VStack(spacing: h * 0.10) {
                        button.offset(x: h * 0.045)
                        button.offset(x: -h * 0.045)
                    }.frame(width: h * 0.32)
                }
            }
        }
        .accessibilityElement()
        .accessibilityLabel("A wide handheld console, with a glider over a canyon at dusk on its screen")
    }
    private var pad: some View {
        ZStack {
            Circle().fill(Color(white: 0.12))
            ForEach(0..<4) { i in
                UnevenRoundedRectangle(topLeadingRadius: 7, topTrailingRadius: 7).fill(LinearGradient(colors: [Color(white: 0.40), Color(white: 0.26)], startPoint: .top, endPoint: .bottom))
                    .frame(width: 21, height: 26)
                    .overlay(alignment: .top) { Capsule().fill(Theme.amber.opacity(0.8)).frame(width: 9, height: 2.5).padding(.top, 5) }
                    .offset(y: -19).rotationEffect(.degrees(Double(i) * 90))
            }
        }
    }
    private var button: some View {
        Circle().fill(LinearGradient(colors: [Color(white: 0.42), Color(white: 0.20)], startPoint: .top, endPoint: .bottom))
            .overlay { Circle().strokeBorder(Theme.amber.opacity(0.85), lineWidth: 2) }
            .frame(width: 42, height: 42).shadow(color: .black.opacity(0.5), radius: 4, y: 3)
    }
}

/// What the console was good at: things coming at you, larger and larger.
private struct CanyonScreen: View {
    var body: some View {
        TimelineView(.animation(minimumInterval: 1 / 30)) { c in
            let t = c.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 3600)
            Canvas { g, size in
                let across = 80, px = size.width / Double(across), down = Int(size.height / px) + 1, horizon = down * 5 / 9
                func dot(_ x: Int, _ y: Int, _ w: Int, _ h: Int, _ c: Color) { g.fill(Path(CGRect(x: Double(x) * px, y: Double(y) * px, width: Double(w) * px + 0.5, height: Double(h) * px + 0.5)), with: .color(c)) }
                // Dusk, two lines to a colour
                for y in stride(from: 0, to: horizon, by: 2) {
                    let f = Double(y) / Double(horizon)
                    dot(0, y, across, 2, Color(red: 0.16 + f * 0.82, green: 0.18 + f * 0.42, blue: 0.36 - f * 0.14))
                }
                let sun = (x: 52, r: 7)
                for y in 0...sun.r { let w = Int(Double(sun.r * sun.r - y * y).squareRoot() + 0.5); dot(sun.x - w, horizon - y - 1, w * 2, 1, Color(red: 1, green: 0.88, blue: 0.55)) }
                // Mesas on the skyline
                for (x, w, h) in [(2, 12, 5), (18, 7, 8), (31, 14, 4), (61, 9, 7), (72, 12, 5)] { dot(x, horizon - h, w, h, Color(red: 0.48, green: 0.22, blue: 0.22)); dot(x - 1, horizon - h / 2, w + 2, h / 2, Color(red: 0.40, green: 0.18, blue: 0.20)) }
                // The floor, in bands that come nearer
                for y in horizon..<down {
                    let near = Double(y - horizon) + 1.2, band = Int(floor(30 / near + t * 2.4)) & 1
                    dot(0, y, across, 1, band == 0 ? Color(red: 0.52, green: 0.27, blue: 0.17) : Color(red: 0.42, green: 0.20, blue: 0.15))
                }
                // Rings, each on its way
                for i in (0..<4).map({ i in (i, (t * 0.28 + Double(i) / 4).truncatingRemainder(dividingBy: 1)) }).sorted(by: { $0.1 < $1.1 }) {
                    let z = 1 / (1.06 - i.1), turn = floor(t * 0.28 + Double(i.0) / 4), r = 0.9 * z
                    let x = 40 + sin(turn * 2.1 + Double(i.0) * 1.7) * z * 1.7, y = Double(horizon) - 3 + cos(turn * 1.3 + Double(i.0)) * z * 0.9
                    for a in 0..<28 { let k = Double(a) / 28 * 2 * .pi, w = max(1, Int(z / 5)); dot(Int(x + cos(k) * r), Int(y + sin(k) * r), w, w, a % 7 < 2 ? .white : Theme.amber) }
                }
                // The glider, from behind, leaning as it goes
                let lean = sin(t * 0.9), x = 38 + Int(lean * 8), y = down * 11 / 16 + Int(sin(t * 1.4) * 2)
                for n in -13...13 { dot(x + n, y + Int((Double(n) * lean * 0.28).rounded()), 1, abs(n) < 5 ? 2 : 1, n % 13 == 0 ? Theme.ember : Color(white: abs(n) < 9 ? 0.96 : 0.82)) }
                dot(x - 1, y - 1, 3, 4, Color(white: 0.72)); dot(x, y - 5, 1, 5, Color(white: 0.9)); dot(x - 2, y - 5, 5, 1, .white)
            }
        }
    }
}

/// What MacLynx shows when it opens.
enum LaunchScreen: String, CaseIterable, Identifiable {
    case welcome, console, library
    var id: String { rawValue }
    static let key = "launchScreen"
    var title: String {
        switch self {
        case .welcome: "The Welcome Screen"
        case .console: "The Console"
        case .library: "The Game Library"
        }
    }
    static var preference: LaunchScreen { AppSettings.store.string(forKey: key).flatMap(LaunchScreen.init) ?? .welcome }
    nonisolated static let atLaunch: LaunchScreen = AppSettings.store.string(forKey: key).flatMap(LaunchScreen.init) ?? .welcome
}

/// With the welcome screen as the opening screen, MacLynx's a place to
/// come back to: closing the last other window brings it back, and closing
/// that quits.
@MainActor
enum WelcomeReturn {
    static func start() {
        NotificationCenter.default.addObserver(forName: NSWindow.willCloseNotification, object: nil, queue: .main) { note in
            let title = (note.object as? NSWindow)?.title
            MainActor.assumeIsolated {
                guard LaunchScreen.preference == .welcome, !AppSettings.isSelfTest else { return }
                Task { @MainActor in
                    try? await Task.sleep(for: .milliseconds(400))
                    guard !NSApp.windows.contains(where: { $0.isVisible && !($0 is NSPanel) && $0.styleMask.contains(.titled) }) else { return }
                    if title == WelcomeScreen.title { NSApp.terminate(nil) } else { Windows.open(.welcome) }
                }
            }
        }
    }
}
