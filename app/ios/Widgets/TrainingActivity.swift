import ActivityKit
import AppIntents
import Foundation

// In both the app, which says how it stands, and the widget, which draws it.

/// A workout, or a clock, on the locked phone. What it says comes from the core
/// (`GlanceView`).
///
/// The app may be asleep, and a new drawing takes a second or so: it is told all that comes by
/// itself, and goes from one moment to the next without the app.
@available(iOS 17.0, *)
struct TrainingAttributes: ActivityAttributes {
  struct Moment: Hashable {
    var title: String
    var detail: String
    /// ready | down | up | rest | part | round, or nothing without a clock.
    var kind: String
    var from: Date?
    var until: Date?
    /// When the next one comes by itself.
    var ends: Date?
    /// What the button does: done | clock | skip | pause | go | stop, or nothing.
    var act: String
    var index: Int
    /// What a button beside it does: stop, or nothing.
    var other = ""

    /// The same for the same moment, each time it is told: none ends when another does.
    var key: Double { ends?.timeIntervalSince1970 ?? 0 }

    /// Nothing the phone knows of: it asks to be told more.
    static let again = Moment(title: "", detail: "", kind: "", act: "again", index: -1)
  }

  struct ContentState: Hashable {
    var name: String
    /// Only a clock.
    var timer: Bool
    /// As the app looks.
    var dark: Bool
    var started: Date
    var paused: Date?
    var moments: [Moment]
    /// What the button says, for each thing it does.
    var words: [String: String]
    /// What it says when there is more to come than it was told of; the button is then "again".
    var lost: String

    /// So many moments are drawn at once, each over those that come after it.
    var drawn: Int

    /// iOS takes no more than about 2 MB, and gives it ten seconds to be drawn; else it shows
    /// nothing at all. A moment weighs 90 kB and takes 0.2 s in a simulator, since it is kept in
    /// some twenty versions; with an island and a screen that is always on in twice as many, and
    /// there a slow simulator gave up every fourth of six. A locked phone that saves its battery may
    /// be some times slower. `awake`: iOS keeps the app going, so it tells more in time.
    static func most(island: Bool, awake: Bool) -> Int { island ? 4 : awake ? 6 : 10 }

    /// This moment and those that come after it.
    func coming(_ time: Date) -> ArraySlice<Moment> {
      // a little early is not too early
      let now = time.addingTimeInterval(0.3)
      guard let i = moments.firstIndex(where: { m in m.ends.map { $0 > now } ?? true }) else {
        return []
      }
      return moments[i...].prefix(paused == nil ? drawn : 1)
    }

    /// When that is over and there is more to come: from then on it doesn't know.
    var until: Date? { coming(Date()).last?.ends }

    /// When iOS is asked to draw it anew: before what it drew last is over. It does so now and then,
    /// so the app tells it more too (`Shown.needs`).
    var redraw: Date? {
      paused == nil && moments.count > drawn ? moments[max(0, drawn - 3)].ends : nil
    }

    /// What a tap is about. Not what came a moment ago: one meant what was there before.
    func meant(_ time: Date) -> Moment? {
      guard let i = moments.firstIndex(where: { m in m.ends.map { $0 > time } ?? true }) else {
        return .again
      }
      if i > 0, let ended = moments[i - 1].ends, time.timeIntervalSince(ended) < 1,
        moments[i - 1].act != moments[i].act
      {
        return nil
      }
      return moments[i]
    }
  }
}

/// iOS takes no more than 4 KB, so what is said many times is written once, and the times are
/// thousandths of a second from the start.
@available(iOS 17.0, *)
extension TrainingAttributes.ContentState: Codable {
  private struct Packed: Codable {
    var n: String
    var t: Bool
    var d: Bool
    var s: Double
    var p: Int
    var w: [String: String]
    var l: String
    var k: Int
    /// All the words, and for each moment which of them, and its times.
    var x: [String]
    var m: [[Int]]
  }

  func encode(to encoder: Encoder) throws {
    var texts: [String] = []
    func text(_ s: String) -> Int {
      if let i = texts.firstIndex(of: s) { return i }
      texts.append(s)
      return texts.count - 1
    }
    func since(_ d: Date?, _ from: Date) -> Int {
      d.map { max(0, Int(($0.timeIntervalSince(from) * 1000).rounded())) } ?? -1
    }
    let rows = moments.map { m in
      [
        text(m.title), text(m.detail), text(m.kind), text(m.act), m.index,
        since(m.from, started), since(m.until, started), since(m.ends, started), text(m.other),
      ]
    }
    try Packed(
      n: name, t: timer, d: dark, s: started.timeIntervalSince1970, p: since(paused, started),
      w: words, l: lost, k: drawn, x: texts, m: rows
    ).encode(to: encoder)
  }

  init(from decoder: Decoder) throws {
    let p = try Packed(from: decoder)
    let start = Date(timeIntervalSince1970: p.s)
    func text(_ i: Int) -> String { p.x.indices.contains(i) ? p.x[i] : "" }
    func time(_ ms: Int) -> Date? { ms < 0 ? nil : start.addingTimeInterval(Double(ms) / 1000) }
    self.init(
      name: p.n, timer: p.t, dark: p.d, started: start, paused: time(p.p),
      moments: p.m.filter { $0.count == 9 }.map { m in
        TrainingAttributes.Moment(
          title: text(m[0]), detail: text(m[1]), kind: text(m[2]), from: time(m[5]),
          until: time(m[6]), ends: time(m[7]), act: text(m[3]), index: m[4], other: text(m[8]))
      },
      words: p.w, lost: p.l, drawn: p.k)
  }

  /// With as many of the moments as there is room for.
  var fitting: Self {
    var s = self
    while s.moments.count > 1, (try? JSONEncoder().encode(s).count) ?? 0 > 3500 {
      s.moments.removeLast()
    }
    return s
  }
}

/// A tap on it. iOS runs it in the app, in the background, and waits for it. What it is about is
/// what shows then, which may be another moment than when it was drawn.
@available(iOS 17.0, *)
struct TrainingAct: LiveActivityIntent {
  static let title: LocalizedStringResource = "Frisk"
  static let isDiscoverable = false

  /// From when on it says "again", since no more was known when it was drawn (seconds since
  /// 1970). The app can't know it: iOS may have taken no notice of what it has said since.
  @Parameter(title: "Until") var until: Double?

  /// The button beside the other.
  @Parameter(title: "Other", default: false) var other: Bool

  init() {}

  init(until: Date?, other: Bool = false) {
    self.until = until?.timeIntervalSince1970
    self.other = other
  }

  func perform() async throws -> some IntentResult {
    await TrainingTap.run?(Date(), until.map { Date(timeIntervalSince1970: $0) }, other)
    return .result()
  }
}

/// Where a tap goes: the app says (`Signals`).
@MainActor
enum TrainingTap {
  static var run: ((_ at: Date, _ until: Date?, _ other: Bool) async -> Void)?
}
