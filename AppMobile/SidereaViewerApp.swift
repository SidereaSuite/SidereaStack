import SwiftUI

@main
struct SidereaViewerApp: App {
    /// Under this key the viewer keeps whether it shows the red-light palette (`RootView`, `ProjectListView`).
    static let redlightKey = "redlight"

    init() {
        // Before the first color resolves: which palette the app starts with.
        CarbonMode.isRedlight = UserDefaults.standard.bool(forKey: Self.redlightKey)
    }

    var body: some Scene {
        WindowGroup {
            RootView()
        }
    }
}
