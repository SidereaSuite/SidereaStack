// swift-tools-version: 6.2
import PackageDescription

// The code the iPhone/iPad viewer app (`AppMobile/`, scheme SidereaViewer) needs, and nothing else: the image buffer and its display
// stretch, the FITS reader, the mirror manifest. A copy of the matching parts of `../SidereaKit`, which stays the reference for the Mac
// app until the Rust rewrite replaces it. No stacking, modules, session, astrometry, LibRaw or bridge here.
let package = Package(
    name: "SidereaViewerKit",
    defaultLocalization: "en",
    platforms: [.macOS(.v26), .iOS(.v26)],
    products: [
        .library(name: "SidereaViewerKit", targets: ["SidereaViewerKit"]),
    ],
    targets: [
        .target(name: "SidereaViewerKit", resources: [.process("Resources")]),
        .testTarget(name: "SidereaViewerKitTests", dependencies: ["SidereaViewerKit"]),
    ]
)
