import ActivityKit
import SwiftUI
import UIKit
import os

/// Starts what the locked phone shows, and no more: what comes after must come by itself.
@main
struct Lab: App {
  var body: some Scene {
    // iOS lets only an app that is seen begin
    WindowGroup {
      Text("Lab").onAppear { begin() }
        .onReceive(NotificationCenter.default.publisher(for: UIApplication.willResignActiveNotification)) { _ in
          leave()
        }
    }
  }

  /// Tells it again when the app is put away, and some times after that: AGAIN="0 10 20" seconds.
  private func leave() {
    let after = (ProcessInfo.processInfo.environment["AGAIN"] ?? "").split(separator: " ").compactMap { Double($0) }
    guard !after.isEmpty else { return }
    let task = UIApplication.shared.beginBackgroundTask()
    Task { @MainActor in
      var gone = 0.0
      for at in after {
        try? await Task.sleep(for: .seconds(at - gone))
        gone = at
        for a in Activity<TrainingAttributes>.activities { await a.update(a.content) }
        os_log("LAB told again after %{public}@", "\(at)")
      }
      UIApplication.shared.endBackgroundTask(task)
    }
  }

  private func begin() {
    let told = ProcessInfo.processInfo.environment
    // iOS starts it by itself too
    guard told["WORK"] != nil else { return }
    Task { @MainActor in
      // many after each other, to see what each weighs: "8 16" moments
      for one in (told["SIZES"] ?? "").split(separator: " ") {
        await clear()
        start(told.merging(["N": String(one)]) { $1 })
        os_log("LAB size %{public}@", String(one))
        try? await Task.sleep(for: .seconds(22))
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
      moments: all, words: ["pause": "Pausa", "again": "Uppdatera"], lost: "Öppna Frisk",
      drawn: Int(told["N"] ?? "") ?? 16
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
