// swift-tools-version: 6.2
import PackageDescription

// The core is Rust: scripts/build-core.sh makes build/lib/liblynx.a first
// (scripts/build-app.sh does everything).
let package = Package(
    name: "MacLynx",
    platforms: [.macOS(.v26)],
    products: [
        .executable(name: "maclynx-mcp", targets: ["maclynx-mcp"]),
        .executable(name: "MacLynx", targets: ["MacLynx"]),
    ],
    dependencies: [
        .package(url: "https://github.com/sparkle-project/Sparkle", from: "2.6.0"),
    ],
    targets: [
        .systemLibrary(name: "CLynx", path: "ffi/include"),
        .target(name: "LynxKit", dependencies: ["CLynx"], path: "Apps/LynxKit",
                linkerSettings: [.unsafeFlags(["-L\(Context.packageDirectory)/build/lib"])]),
        .target(name: "LynxAgent", dependencies: ["LynxKit"], path: "Tools/LynxAgent"),
        .executableTarget(name: "maclynx-mcp", dependencies: ["LynxAgent"], path: "Tools/maclynx-mcp"),
        .executableTarget(
            name: "MacLynx",
            dependencies: ["LynxKit", "LynxAgent", .product(name: "Sparkle", package: "Sparkle")],
            path: "Apps/MacLynx",
            exclude: ["Info.plist", "Resources"],
            // Sparkle.framework is embedded in Contents/Frameworks.
            linkerSettings: [.unsafeFlags(["-Xlinker", "-rpath", "-Xlinker", "@executable_path/../Frameworks"])]
        ),
        .testTarget(name: "LynxAgentTests", dependencies: ["LynxAgent"], path: "Tests/LynxAgentTests"),
    ],
    swiftLanguageModes: [.v5]
)
