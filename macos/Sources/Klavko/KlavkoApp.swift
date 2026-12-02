import SwiftUI

@main
struct KlavkoApp: App {
    init() {
        // `Klavko --version` prints versions and exits (used by `make check`).
        if CommandLine.arguments.contains("--version") {
            print("Klavko app \(appVersion), core \(coreVersion())")
            exit(0)
        }
    }

    var body: some Scene {
        MenuBarExtra("Klavko", systemImage: "keyboard") {
            Text("Klavko \(appVersion)")
            Divider()
            Button("Quit Klavko") { NSApplication.shared.terminate(nil) }
                .keyboardShortcut("q")
        }
    }
}

/// Marketing version from Info.plist ("dev" when run outside the .app bundle).
let appVersion = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "dev"
