import ActivityKit
import AppIntents
import SwiftUI
import WidgetKit

@main
struct FriskWidgets: WidgetBundle {
  var body: some Widget {
    TrainingLive()
  }
}

/// A workout on the locked phone, and in the island while another app shows.
struct TrainingLive: Widget {
  var body: some WidgetConfiguration {
    ActivityConfiguration(for: TrainingAttributes.self) { context in
      OnLocked(state: context.state, stale: context.isStale)
    } dynamicIsland: { context in
      let state = context.state
      let now = state.at(Date())
      return DynamicIsland {
        DynamicIslandExpandedRegion(.leading) {
          What(state: state, now: now).padding(.leading, 6)
        }
        DynamicIslandExpandedRegion(.trailing) {
          Ticking(state: state, now: now).font(.system(size: 32, weight: .bold, design: .rounded))
            .padding(.trailing, 6)
        }
        DynamicIslandExpandedRegion(.bottom) {
          Under(state: state, now: now, stale: context.isStale).padding(.horizontal, 6)
        }
      } compactLeading: {
        Sign(state: state)
      } compactTrailing: {
        Ticking(state: state, now: now).font(.system(.body, design: .rounded).weight(.semibold))
          .frame(maxWidth: 52)
      } minimal: {
        Sign(state: state)
      }
      .keylineTint(.friskLight)
    }
  }
}

extension Color {
  /// Food's green, as in the app (`theme.dart`), and as it is there in the dark.
  static let frisk = Color(red: 0x1D / 255, green: 0x5B / 255, blue: 0x42 / 255)
  static let friskLight = Color(red: 0x74 / 255, green: 0xC6 / 255, blue: 0x9D / 255)
  static let copper = Color(red: 0xC2 / 255, green: 0x7A / 255, blue: 0x3D / 255)
}

private struct OnLocked: View {
  let state: TrainingAttributes.ContentState
  let stale: Bool

  var body: some View {
    let now = state.at(Date())
    VStack(alignment: .leading, spacing: 12) {
      HStack(alignment: .top, spacing: 12) {
        What(state: state, now: now)
        Spacer(minLength: 0)
        Ticking(state: state, now: now)
          .font(.system(size: 42, weight: .bold, design: .rounded))
          .frame(maxWidth: 140, alignment: .trailing)
      }
      Under(state: state, now: now, stale: stale)
    }
    .padding(16)
  }
}

/// The workout, what it is about now, and which set.
private struct What: View {
  let state: TrainingAttributes.ContentState
  let now: TrainingAttributes.Moment?
  @Environment(\.colorScheme) private var scheme

  var body: some View {
    VStack(alignment: .leading, spacing: 2) {
      // a clock is called what it is
      Text(state.name)
        .font(.caption.weight(.semibold))
        .foregroundStyle(scheme == .dark ? Color.friskLight : .frisk)
        .lineLimit(1)
      Text(now?.title ?? "")
        .font(.title3.weight(.bold))
        .lineLimit(1)
        .minimumScaleFactor(0.7)
      if let detail = now?.detail, !detail.isEmpty {
        Text(detail)
          .font(.subheadline)
          .foregroundStyle(.secondary)
          .lineLimit(1)
          .minimumScaleFactor(0.8)
      }
    }
  }
}

/// The clock of the moment, which goes by itself; without one, how long the workout has been.
private struct Ticking: View {
  let state: TrainingAttributes.ContentState
  let now: TrainingAttributes.Moment?

  var body: some View {
    text.monospacedDigit().multilineTextAlignment(.trailing).lineLimit(1)
  }

  private var text: Text {
    if let now, let from = now.from {
      if now.kind != "up", let until = now.until, until > from {
        return Text(timerInterval: from...until, pauseTime: state.paused, countsDown: true)
      }
      return up(from)
    }
    // all of it is done
    if now?.act.isEmpty ?? true { return Text(verbatim: "") }
    return up(state.started)
  }

  private func up(_ from: Date) -> Text {
    Text(
      timerInterval: from...from.addingTimeInterval(12 * 3600), pauseTime: state.paused,
      countsDown: false)
  }
}

/// How far the clock has come, and the button.
private struct Under: View {
  let state: TrainingAttributes.ContentState
  let now: TrainingAttributes.Moment?
  /// The moment it was told of is over, and the app couldn't say what came after.
  let stale: Bool
  @Environment(\.colorScheme) private var scheme

  /// The clock of now. When the app can't say more, nothing is drawn again either: then those
  /// that come after are there too, one after the other, and each fills when its time comes.
  private var clocks: [TrainingAttributes.Moment] {
    let first = state.moments.firstIndex { $0 == now } ?? 0
    return state.moments.dropFirst(first).prefix(stale ? 10 : 1)
      .filter { $0.from != nil && $0.ends != nil && $0.ends! > $0.from! }
  }

  var body: some View {
    HStack(spacing: 14) {
      if state.paused == nil, let now, now.from != nil, now.ends != nil {
        HStack(spacing: 4) {
          ForEach(clocks, id: \.self) { m in
            ProgressView(timerInterval: m.from!...m.ends!, countsDown: false) {
            } currentValueLabel: {
            }
            .progressViewStyle(.linear)
            .tint(m.kind == "rest" && state.timer ? Color.copper : green)
          }
        }
      } else {
        Spacer(minLength: 0)
      }
      if let now, !now.act.isEmpty, let word = state.words[now.act] {
        Button(intent: TrainingAct(now.act, now.index)) {
          Label(word, systemImage: sign(now.act))
            .font(.subheadline.weight(.bold))
            .lineLimit(1)
            .fixedSize()
        }
        .buttonStyle(.borderedProminent)
        .buttonBorderShape(.capsule)
        .tint(green)
        .foregroundStyle(scheme == .dark ? Color.black : .white)
      }
    }
  }

  private var green: Color { scheme == .dark ? .friskLight : .frisk }

  private func sign(_ act: String) -> String {
    switch act {
    case "done": "checkmark"
    case "skip": "forward.end.fill"
    case "pause": "pause.fill"
    default: "play.fill"
    }
  }
}

private struct Sign: View {
  let state: TrainingAttributes.ContentState

  var body: some View {
    Image(systemName: state.timer ? "timer" : "dumbbell.fill").foregroundStyle(Color.friskLight)
  }
}
