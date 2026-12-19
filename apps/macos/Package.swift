// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "RdpTunnelApp",
    platforms: [
        .macOS(.v14)
    ],
    products: [
        .executable(name: "RdpTunnelApp", targets: ["RdpTunnelApp"])
    ],
    targets: [
        .target(
            name: "CClientFFI",
            path: "Sources/CClientFFI",
            publicHeadersPath: "include"
        ),
        .target(
            name: "RdpTunnelFFI",
            dependencies: ["CClientFFI"],
            path: "Sources/RdpTunnelFFI",
            swiftSettings: [
                .swiftLanguageMode(.v5)
            ]
        ),
        .executableTarget(
            name: "RdpTunnelApp",
            dependencies: ["RdpTunnelFFI"],
            path: "Sources/RdpTunnelApp",
            swiftSettings: [
                .swiftLanguageMode(.v5)
            ],
            linkerSettings: [
                .unsafeFlags([
                    "-L", "../../target/debug",
                    "-L", "../../target/release",
                    "-lclient_ffi",
                    "-Xlinker", "-rpath", "-Xlinker", "@executable_path",
                    "-Xlinker", "-rpath", "-Xlinker", "../../target/debug",
                    "-Xlinker", "-rpath", "-Xlinker", "../../target/release",
                ])
            ]
        ),
    ]
)
