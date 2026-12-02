import SwiftUI

@main
struct KlavkoApp: App {
    init() {
        // `Klavko --version` prints versions and exits (used by `make check`).
        if CommandLine.arguments.contains("--version") {
            print("Klavko app \(appVersion), core \(coreVersion())")
            exit(0)
        }
        // `Klavko --self-test` checks the Rust engine through the bindings.
        if CommandLine.arguments.contains("--self-test") {
            exit(SelfTest.run() ? 0 : 1)
        }
    }

    var body: some Scene {
        MenuBarExtra("Klavko", systemImage: "keyboard") {
            Text("Klavko \(appVersion)")
            Divider()
            Button("About Klavko") { showAbout() }
            Button("Klavko on GitHub") { NSWorkspace.shared.open(projectURL) }
            Divider()
            Button("Quit Klavko") { NSApplication.shared.terminate(nil) }
                .keyboardShortcut("q")
        }
    }
}

/// Marketing version from Info.plist ("dev" when run outside the .app bundle).
let appVersion = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "dev"

let projectURL = URL(string: "https://github.com/DmytroSolianyk/klavko")!

/// Standard macOS About panel; name, version and copyright come from Info.plist.
@MainActor
func showAbout() {
    let credits = NSMutableAttributedString(
        string: "Fixes text typed in the wrong keyboard layout.\nOpen source, works offline, collects no data.\n\n",
        attributes: [.font: NSFont.systemFont(ofSize: 11)]
    )
    credits.append(NSAttributedString(
        string: "github.com/DmytroSolianyk/klavko",
        attributes: [.link: projectURL, .font: NSFont.systemFont(ofSize: 11)]
    ))
    NSApplication.shared.activate()
    NSApplication.shared.orderFrontStandardAboutPanel(options: [
        .credits: credits,
        .version: "core \(coreVersion())",
    ])
}
