import ActivityKit
import AppIntents
import Foundation

// In both the app, which says how it stands, and the widget, which draws it.

/// A workout, or a clock, on the locked phone. What it says comes from the core
/// (`GlanceView`).
///
/// The app can't change it while it plays sounds in the background (iOS stops that), so it is
/// told what comes after by itself too: when the first moment ends iOS draws it again, and it
/// goes over to the next.
@available(iOS 17.0, *)
struct TrainingAttributes: ActivityAttributes {
  struct Moment: Codable, Hashable {
    var title: String
    var detail: String
    /// ready | down | up | rest | part | round, or nothing without a clock.
    var kind: String
    var from: Date?
    var until: Date?
    /// When the next one comes by itself.
    var ends: Date?
    /// What the button does: done | clock | skip | pause | go, or nothing.
    var act: String
    var index: Int
  }

  struct ContentState: Codable, Hashable {
    var name: String
    /// Only a clock.
    var timer: Bool
    var started: Date
    var paused: Date?
    var moments: [Moment]
    /// What the button says, for each thing it does.
    var words: [String: String]

    /// How it stands at a time. A little early is not too early: it is drawn again just when
    /// a moment ends.
    func at(_ time: Date) -> Moment? {
      let now = time.addingTimeInterval(0.5)
      return moments.first { m in m.ends.map { $0 > now } ?? true } ?? moments.last
    }
  }
}

/// A tap on it. iOS runs it in the app, in the background, and waits for it.
@available(iOS 17.0, *)
struct TrainingAct: LiveActivityIntent, AudioPlaybackIntent {
  static let title: LocalizedStringResource = "Frisk"
  static let isDiscoverable = false

  @Parameter(title: "Act") var act: String
  @Parameter(title: "Index") var index: Int

  init() {}

  init(_ act: String, _ index: Int) {
    self.act = act
    self.index = index
  }

  func perform() async throws -> some IntentResult {
    await TrainingTap.run?(act, index)
    return .result()
  }
}

/// Where a tap goes: the app says (`Signals`).
@MainActor
enum TrainingTap {
  static var run: ((String, Int) async -> Void)?
}
