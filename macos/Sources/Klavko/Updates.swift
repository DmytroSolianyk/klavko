import AppKit

/// "Check for Updates": one request to the public GitHub API, made only when
/// the user asks (see PRIVACY.md). Shows the answer in an alert and, if a
/// newer version exists, offers to open its page. Nothing is downloaded.
@MainActor
enum Updates {
    private static var running = false

    static func check() {
        guard !running, let url = URL(string: releasesApiUrl()) else { return }
        running = true
        var request = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 15)
        request.setValue(updateUserAgent(version: appVersion), forHTTPHeaderField: "User-Agent")
        request.setValue("application/vnd.github+json", forHTTPHeaderField: "Accept")
        // An ephemeral session: no cookies or cache are kept.
        let session = URLSession(configuration: .ephemeral)
        session.dataTask(with: request) { data, response, error in
            let status = (response as? HTTPURLResponse)?.statusCode ?? 0
            let result: Result<ReleaseInfo?, String>
            if error != nil || data == nil {
                result = .failure("Check your internet connection.")
            } else if status != 200 {
                result = .failure("GitHub answered with code \(status).")
            } else if let releases = parse(data!) {
                result = .success(newestRelease(releases: releases))
            } else {
                result = .failure("GitHub sent an answer Klavko could not read.")
            }
            session.finishTasksAndInvalidate()
            Task { @MainActor in
                running = false
                show(result)
            }
        }.resume()
    }

    private nonisolated static func parse(_ data: Data) -> [ReleaseTag]? {
        guard let list = try? JSONSerialization.jsonObject(with: data) as? [[String: Any]] else { return nil }
        return list.compactMap { item in
            guard let tag = item["tag_name"] as? String, let url = item["html_url"] as? String else { return nil }
            return ReleaseTag(tag: tag, url: url, draft: item["draft"] as? Bool ?? false)
        }
    }

    private static func show(_ result: Result<ReleaseInfo?, String>) {
        let alert = NSAlert()
        var newer: ReleaseInfo?
        switch result {
        case .success(let release?) where isNewerVersion(candidate: release.version, current: appVersion):
            newer = release
            alert.messageText = "Klavko \(release.version) is available"
            alert.informativeText = "You have \(appVersion). Open the download page?"
            alert.addButton(withTitle: "Open Download Page")
            alert.addButton(withTitle: "Later")
        case .success:
            alert.messageText = "You have the latest version"
            alert.informativeText = "Klavko \(appVersion)"
        case .failure(let why):
            alert.alertStyle = .warning
            alert.messageText = "Could not check for updates"
            alert.informativeText = "\(why)\n\nYou have Klavko \(appVersion)."
        }
        NSApplication.shared.activate()
        if alert.runModal() == .alertFirstButtonReturn, let newer, let url = URL(string: newer.url) {
            NSWorkspace.shared.open(url)
        }
    }
}

extension String: @retroactive Error {}
