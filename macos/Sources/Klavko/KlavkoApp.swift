import SwiftUI

@main
struct KlavkoApp: App {
    init() {
        // `Klavko --version` prints versions and exits (used by `make check`).
        if CommandLine.arguments.contains("--version") {
            print("Klavko app 0.1.0, core \(coreVersion())")
            exit(0)
        }
    }

    var body: some Scene {
        MenuBarExtra("Klavko", systemImage: "keyboard") {
            Text("Klavko — core v\(coreVersion())")
            Divider()
            Button("Quit Klavko") { NSApplication.shared.terminate(nil) }
                .keyboardShortcut("q")
        }
    }
}
