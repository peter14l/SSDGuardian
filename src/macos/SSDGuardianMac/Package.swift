// swift-tools-version: 5.10
import PackageDescription

let package = Package(
    name: "SSDGuardianMac",
    platforms: [.macOS(.v14)],
    products: [
        .executable(name: "SSDGuardianMac", targets: ["SSDGuardianMac"])
    ],
    targets: [
        .systemLibrary(name: "CGuardian", path: "Sources/CGuardian"),
        .executableTarget(
            name: "SSDGuardianMac",
            dependencies: ["CGuardian"],
            path: "Sources/SSDGuardianMac",
            linkerSettings: [
                .unsafeFlags(["-Llib", "-L../../engine/target/release"], .when(platforms: [.macOS])),
                .linkedLibrary("guardian_ffi")
            ]
        )
    ]
)
