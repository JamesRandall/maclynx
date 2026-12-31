import Foundation

/// MacLynx's Top 25: what to look out on your shelves. It's a guide, not
/// a shop: each lights up when your own copy of it is in the library.
struct Classic: Identifiable, Hashable {
    let rank: Int
    let title: String
    let year: Int
    let developer: String
    let genre: String
    let blurb: String
    /// What else it's been called: elsewhere, or by whoever named the file.
    var also: [String] = []
    let hue: Double
    /// It's played with the console on its end.
    var upright = false
    var held: String { upright ? "Held upright" : "Held the usual way" }
    var id: Int { rank }

    private static func plain(_ s: String) -> String { s.lowercased().replacingOccurrences(of: "&", with: "and").filter { $0.isLetter || $0.isNumber } }
    private static let byName: [String: Classic] = Dictionary(all.flatMap { c in ([c.title] + c.also).map { (plain($0), c) } }, uniquingKeysWith: { a, _ in a })

    /// By a file's name
    static func matching(title: String) -> Classic? { byName[plain(title)] }

    static let all: [Classic] = [
        .init(rank: 1, title: "California Games", year: 1989, developer: "Epyx", genre: "Sports", blurb: "Surfing, half-pipe, BMX and a footbag. It came in the box with the console, and plenty of people never needed another.", hue: 0.55),
        .init(rank: 2, title: "Chip’s Challenge", year: 1989, developer: "Epyx", genre: "Puzzle", blurb: "Chip wants to join the club, and there are over a hundred rooms of ice, fire and monsters in the way. It began here, before computers had it.", also: ["Chip's Challenge", "Chips Challenge"], hue: 0.13),
        .init(rank: 3, title: "Blue Lightning", year: 1989, developer: "Epyx", genre: "Flying", blurb: "A jet, a mountainside, and the ground coming at you as no other handheld could manage in 1989.", hue: 0.6),
        .init(rank: 4, title: "Todd’s Adventures in Slime World", year: 1990, developer: "Epyx", genre: "Action adventure", blurb: "A whole wet green planet, all dripping, with every room where you left it. Eight can get lost in it together.", also: ["Todd's Adventures in Slime World", "Slime World"], hue: 0.3),
        .init(rank: 5, title: "Warbirds", year: 1991, developer: "Atari", genre: "Flying", blurb: "Dogfights in biplanes over fields and clouds. It’s quiet, it’s fair, and there’s nothing quite like it on the console.", hue: 0.09),
        .init(rank: 6, title: "Klax", year: 1990, developer: "Atari Games", genre: "Puzzle", blurb: "Coloured tiles come down a conveyor, and you’ve somewhere to put them. The console stands on its end for it.", hue: 0.8, upright: true),
        .init(rank: 7, title: "Rampart", year: 1991, developer: "Atari Games", genre: "Strategy", blurb: "Build a wall, fire some cannon, and mend the wall. The clock does the rest.", hue: 0.03),
        .init(rank: 8, title: "S.T.U.N. Runner", year: 1991, developer: "Atari Games", genre: "Racing", blurb: "Tunnels, at nine hundred miles an hour. The arcade machine had a seat, and a good deal more silicon.", also: ["STUN Runner", "S.T.U.N. Runner"], hue: 0.72),
        .init(rank: 9, title: "Shadow of the Beast", year: 1992, developer: "Digital Developments", genre: "Action", blurb: "A long run under a strange sky. It lost very little on the way down from the Amiga.", hue: 0.07),
        .init(rank: 10, title: "Battlezone 2000", year: 1995, developer: "Hand Made Software", genre: "Shooter", blurb: "Tanks on a wide plain, in lines as they used to be, and with another game altogether hidden inside.", hue: 0.36),
        .init(rank: 11, title: "Lemmings", year: 1993, developer: "DMA Design", genre: "Puzzle", blurb: "A great many small people with no sense, and eight things you can teach them.", hue: 0.33),
        .init(rank: 12, title: "Checkered Flag", year: 1991, developer: "Atari", genre: "Racing", blurb: "Proper racing, with eighteen tracks and a gearbox if you want one. Six can play.", hue: 0.99),
        .init(rank: 13, title: "Gates of Zendocon", year: 1989, developer: "Epyx", genre: "Shooter", blurb: "Fifty-one worlds joined by gates, and a spider at the end. One of the first games it had.", also: ["The Gates of Zendocon"], hue: 0.88),
        .init(rank: 14, title: "Electrocop", year: 1989, developer: "Epyx", genre: "Action adventure", blurb: "Corridors, locks to be talked into opening, robots, and an hour on the clock. The sprites come right up to your nose.", hue: 0.58),
        .init(rank: 15, title: "Rygar", year: 1990, developer: "Tecmo", genre: "Action", blurb: "A shield on a string, and a sunset that lasts the whole game. It’s the arcade’s, and a close copy.", hue: 0.02),
        .init(rank: 16, title: "Toki", year: 1992, developer: "TAD Corporation", genre: "Action", blurb: "He was a man; now he’s an ape who spits. It hasn’t spoilt his aim.", hue: 0.1),
        .init(rank: 17, title: "Xenophobe", year: 1990, developer: "Bally Midway", genre: "Action", blurb: "Space stations full of things that hatch. With four consoles there are four of you.", hue: 0.45),
        .init(rank: 18, title: "Ninja Gaiden", year: 1991, developer: "Tecmo", genre: "Beat ’em up", blurb: "The arcade’s, with the phone boxes and the tightropes, and not the one about jumping at birds.", also: ["Shadow Warriors"], hue: 0.65),
        .init(rank: 19, title: "Raiden", year: 1995, developer: "Seibu Kaihatsu", genre: "Shooter", blurb: "An upright shooter on an upright console, which is what the rotating was for.", hue: 0.62, upright: true),
        .init(rank: 20, title: "NFL Football", year: 1992, developer: "BlueSky Software", genre: "Sports", blurb: "Played with the console on its end, so there’s a field worth looking down.", hue: 0.28, upright: true),
        .init(rank: 21, title: "Gauntlet: The Third Encounter", year: 1990, developer: "Epyx", genre: "Action", blurb: "Eight sorts of hero, among them a nerd. The console stands on its end, and somebody still needs food badly.", also: ["Gauntlet - The Third Encounter", "Gauntlet", "Gauntlet III"], hue: 0.15, upright: true),
        .init(rank: 22, title: "Lynx Casino", year: 1992, developer: "Atari", genre: "Cards", blurb: "Walk about a casino and lose at everything in it, for nothing.", hue: 0.95),
        .init(rank: 23, title: "Turbo Sub", year: 1991, developer: "Atari", genre: "Shooter", blurb: "Above the waves and then under them, with everything rushing at you.", hue: 0.53),
        .init(rank: 24, title: "Roadblasters", year: 1990, developer: "Atari Games", genre: "Racing", blurb: "A car with a gun, sixty-odd roads, and never quite enough petrol.", also: ["Road Blasters", "RoadBlasters"], hue: 0.05),
        .init(rank: 25, title: "Pinball Jam", year: 1992, developer: "Atari", genre: "Pinball", blurb: "Two real tables, Elvira’s and the Police Force’s, with voices and all.", hue: 0.77),
    ]
}

/// A program that comes with MacLynx.
struct Included: Identifiable {
    let file: String, title: String, detail: String, about: String, hue: Double
    var id: String { file }
    var url: URL? { AppSettings.resource("programs/\(file)") }
    static let all: [Included] = [
        .init(file: "Hello.asm", title: "Hello", detail: "Demo · 65C02", about: "Big letters that grow, lean and shrink, a bouncing ball, and a tune on the console’s four channels.", hue: 0.11),
        .init(file: "Updraft.asm", title: "Updraft", detail: "Game · 65C02", about: "A glider in a canyon, with rings coming at you and thunderheads to go round, all of it scaled sprites. A or B begins. The best score’s kept.", hue: 0.55),
        .init(file: "Cairn.asm", title: "Cairn", detail: "Game · Held upright", about: "Stones swing, and A drops them. Pile them as high as you can. It’s played with the console on its end, so the picture’s turned.", hue: 0.36),
    ]
}
