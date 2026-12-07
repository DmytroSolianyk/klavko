import Foundation

/// `Klavko --diagnose`: prints the system layouts Klavko sees and runs a few
/// fixed sample words through the engine with those real tables.
/// Reads no user input and writes nothing to disk.
enum Diagnose {
    static func run() {
        let layouts = InputSources.enabledLayouts()
        print("current input source: \(InputSources.currentID() ?? "?")")
        for l in layouts {
            let sample = ["KeyH", "KeyE", "KeyL", "KeyO", "Backslash", "Quote"].map { code in
                l.spec.entries.first { $0.code == code }.map { "\(code)=\($0.normal)" } ?? "\(code)=∅"
            }
            print("layout \(l.id) lang=\(l.lang) keys=\(l.spec.entries.count) \(sample.joined(separator: " "))")
        }
        guard let en = layouts.first(where: { $0.lang == .en }) else {
            print("no English layout")
            return
        }
        let pairs = layouts.filter { $0.lang != .en }.map { LayoutPair(first: en.id, second: $0.id) }
        var settings = defaultSettings()
        settings.pairs = pairs
        print("pairs: \(pairs.map { "\($0.first) ↔ \($0.second)" })")
        guard let engine = try? KlavkoEngine(layouts: layouts.map(\.spec), settings: settings) else {
            print("engine: failed")
            return
        }
        let samples: [(String, String)] = [
            (en.id, "ghbdsn"), (en.id, "Ghbdsn"), (en.id, "GHBDSN"), (en.id, "gHBDSN"), (en.id, "HELLO"),
            (en.id, "HEllo"), (en.id, "hELLO"),
        ] + layouts.filter { $0.lang != .en }.flatMap {
            [($0.id, "руддщ"), ($0.id, "Руддщ"), ($0.id, "РУДДЩ"), ($0.id, "цщкдв"), ($0.id, "ерфтлі"),
             ($0.id, "ПРИВІТ"), ($0.id, "ПРивіт"), ($0.id, "пРИВІТ")]
        }
        for (layout, word) in samples {
            engine.reset()
            engine.layoutChanged(id: layout)
            for ch in word { _ = engine.typeChar(ch: String(ch)) }
            let a = engine.boundary(ch: " ")
            print("[\(layout)] \(word) → \(a.map { "\($0.insert.debugDescription) switch=\($0.switchTo ?? "-")" } ?? "no action")")
        }
    }
}
