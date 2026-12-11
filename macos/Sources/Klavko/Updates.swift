import AppKit
import Sparkle

/// Updates through Sparkle: it reads the appcast from GitHub, checks the
/// EdDSA signature of the download, replaces Klavko.app and relaunches it.
///
/// Nothing happens on its own unless the user turns on "Check for updates
/// automatically" (off by default, see PRIVACY.md). Settings → General and the
/// menu have "Check for Updates…".
@MainActor
final class Updates: NSObject, ObservableObject, SPUStandardUserDriverDelegate {
    static let shared = Updates()

    private var controller: SPUStandardUpdaterController!

    /// Daily background check, stored by Sparkle in the app's defaults.
    @Published var checksAutomatically = false {
        didSet {
            if updater.automaticallyChecksForUpdates != checksAutomatically {
                updater.automaticallyChecksForUpdates = checksAutomatically
            }
        }
    }

    private var updater: SPUUpdater { controller.updater }

    override private init() {
        super.init()
        controller = SPUStandardUpdaterController(
            startingUpdater: true, updaterDelegate: nil, userDriverDelegate: self)
        checksAutomatically = updater.automaticallyChecksForUpdates
    }

    func check() {
        NSApplication.shared.activate()
        controller.checkForUpdates(nil)
    }

    // A menu bar app has no Dock icon to badge: Sparkle shows its window
    // when a scheduled check finds an update, without stealing focus.
    nonisolated var supportsGentleScheduledUpdateReminders: Bool { true }
}
