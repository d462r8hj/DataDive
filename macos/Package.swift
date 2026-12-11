// swift-tools-version: 6.0
// Native macOS front end (SwiftUI + Swift Charts). Built by macos/build.sh after the Rust core
// has been compiled to target/core-mac/libdatadive_core.a.
import PackageDescription

let coreLibDir = Context.packageDirectory + "/../target/core-mac"

let package = Package(
    name: "DataDive",
    platforms: [.macOS("15.0")],
    targets: [
        .target(name: "CDataDive", path: "Sources/CDataDive"),
        .executableTarget(
            name: "DataDive",
            dependencies: ["CDataDive"],
            path: "Sources/DataDive",
            swiftSettings: [.swiftLanguageMode(.v5)],
            linkerSettings: [
                .unsafeFlags(["-L", coreLibDir]),
                .linkedLibrary("datadive_core"),
            ]
        ),
    ]
)
