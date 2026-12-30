import ActivityKit
import SwiftUI
import os

/// Starts what the locked phone shows, and no more: what comes after must come by itself.
@main
struct Lab: App {
  var body: some Scene {
    // iOS lets only an app that is seen begin
    WindowGroup { Text("Lab").onAppear { begin() } }
  }

  private func begin() {
    let told = ProcessInfo.processInfo.environment
    // iOS starts it by itself too
    guard told["WORK"] != nil else { return }
    Task { @MainActor in
      // many after each other, to see what each weighs: "8 8p 8u" (how many, and without what)
      for one in (told["SIZES"] ?? "").split(separator: " ") {
        let n = one.prefix { $0.isNumber }
        await clear()
        start(told.merging(["N": String(n), "WITHOUT": String(one.dropFirst(n.count))]) { $1 })
        os_log("LAB size %{public}@", String(one))
        try? await Task.sleep(for: .seconds(17))
      }
      await clear()
      start(told)
    }
  }

  private func clear() async {
    for a in Activity<TrainingAttributes>.activities { await a.end(nil, dismissalPolicy: .immediate) }
  }

  private func start(_ told: [String: String]) {
    let start = Date().addingTimeInterval(1)
    let (work, rest) = (Double(told["WORK"] ?? "") ?? 5, Double(told["REST"] ?? "") ?? 3)
    var at = start
    var all: [TrainingAttributes.Moment] = []
    for n in 1...(Int(told["ROUNDS"] ?? "") ?? 40) {
      for (title, detail, kind, long) in [
        ("Intervall", "Varv \(n)", "part", work), ("Vila", "Sedan varv \(n + 1)", "rest", rest),
      ] {
        let end = at.addingTimeInterval(long)
        all.append(
          .init(title: title, detail: detail, kind: kind, from: at, until: end, ends: end, act: "pause", index: n))
        at = end
      }
    }
    let state = TrainingAttributes.ContentState(
      name: "Intervaller", timer: true, dark: told["DARK"] == "1", started: start, paused: nil,
      moments: all, words: ["pause": "Pausa", "again": "Uppdatera", "n": told["N"] ?? "30", "v": told["WITHOUT"] ?? ""], lost: "Öppna Frisk"
    ).fitting
    let bytes = (try? JSONEncoder().encode(state).count) ?? 0
    os_log("LAB %d moments, %d bytes", state.moments.count, bytes)
    do {
      _ = try Activity.request(
        attributes: TrainingAttributes(), content: .init(state: state, staleDate: state.redraw))
      os_log("LAB begun")
    } catch { os_log("LAB failed: %{public}@", "\(error)") }
  }
}
