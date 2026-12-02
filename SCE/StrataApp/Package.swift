// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "Strata",
    platforms: [.macOS(.v14)],
    dependencies: [],
    targets: [
        .executableTarget(
            name: "Strata",
            dependencies: [],
            path: "Sources/StrataApp"
        )
    ]
)
