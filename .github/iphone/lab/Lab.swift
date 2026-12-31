import ActivityKit
import SwiftUI
import UserNotifications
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
    if told["SOUND"] != nil { return signals() }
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

  /// Four signals on a locked phone, ten seconds apart: what does iOS do with each?
  private func signals() {
    Task { @MainActor in
      let center = UNUserNotificationCenter.current()
      let may = try? await center.requestAuthorization(options: [.alert, .sound])
      os_log("LAB may: %{public}@", "\(may ?? false)")
      let folder = FileManager.default.urls(for: .libraryDirectory, in: .userDomainMask)[0]
        .appendingPathComponent("Sounds")
      try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
      try? Lab.tone().write(to: folder.appendingPathComponent("lab-tone.wav"))
      let own = UNNotificationSound(named: UNNotificationSoundName("lab-tone.wav"))
      for (i, (name, words, sound)) in [
        ("own sound, no words", false, own), ("own sound, words", true, own),
        ("their sound, no words", false, UNNotificationSound.default),
        ("their sound, words", true, UNNotificationSound.default),
      ].enumerated() {
        let c = UNMutableNotificationContent()
        if words { (c.title, c.body) = ("Vila", "Sedan varv 2") }
        c.sound = sound
        let wait = 30.0 + 10 * Double(i)
        do {
          try await center.add(
            UNNotificationRequest(
              identifier: "lab-\(i)", content: c,
              trigger: UNTimeIntervalNotificationTrigger(timeInterval: wait, repeats: false)))
          os_log("LAB signal %d (%{public}@) in %{public}@ s", i, name, "\(wait)")
        } catch { os_log("LAB signal %d (%{public}@) refused: %{public}@", i, name, "\(error)") }
      }
    }
  }

  /// Half a second of a tone, 16 bits at 22 050 Hz.
  private static func tone() -> Data {
    let n = 11025
    var d = Data()
    func put<T: FixedWidthInteger>(_ v: T) {
      withUnsafeBytes(of: v.littleEndian) { d.append(contentsOf: $0) }
    }
    d.append(contentsOf: Array("RIFF".utf8))
    put(UInt32(36 + n * 2))
    d.append(contentsOf: Array("WAVEfmt ".utf8))
    put(UInt32(16)); put(UInt16(1)); put(UInt16(1)); put(UInt32(22050)); put(UInt32(44100))
    put(UInt16(2)); put(UInt16(16))
    d.append(contentsOf: Array("data".utf8))
    put(UInt32(n * 2))
    for i in 0..<n { put(Int16(18000 * sin(2 * Double.pi * 880 * Double(i) / 22050))) }
    return d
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
      drawn: Int(told["N"] ?? "") ?? 10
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
