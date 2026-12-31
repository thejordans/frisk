import ActivityKit
import AppIntents
import SwiftUI
import UIKit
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
      OnLocked(state: context.state)
    } dynamicIsland: { context in
      let state = context.state
      // the island is black whatever one has chosen
      let look = Look(dark: true, ground: .black)
      return DynamicIsland {
        DynamicIslandExpandedRegion(.leading) {
          VStack(alignment: .leading, spacing: 2) {
            Name(state: state, look: look)
            ByItself(state: state, look: look) { now, _ in What(now: now, look: look) }
          }
          .padding(.leading, 6)
        }
        DynamicIslandExpandedRegion(.trailing) {
          ByItself(state: state, look: look, to: .trailing) { now, aloud in
            Ticking(state: state, now: now, ink: look.ink, aloud: aloud)
          }
          .font(.system(size: 32, weight: .bold, design: .rounded))
          .padding(.trailing, 6)
        }
        DynamicIslandExpandedRegion(.bottom) {
          ByItself(state: state, look: look) { now, _ in
            Under(state: state, now: now, look: look)
          }
          .overlay(alignment: .trailing) { Press(state: state, look: look) }
          .padding(.horizontal, 6)
        }
      } compactLeading: {
        Sign(state: state)
      } compactTrailing: {
        ByItself(state: state, look: look, to: .trailing) { now, aloud in
          Ticking(state: state, now: now, ink: look.ink, aloud: aloud)
        }
        .font(.system(.body, design: .rounded).weight(.semibold))
        .frame(maxWidth: 52)
      } minimal: {
        Sign(state: state)
      }
      .keylineTint(look.green)
    }
  }
}

/// The app's colours (`theme.dart`), light and dark.
private struct Look {
  let ground, ink, muted, green, onGreen, copper: Color

  init(dark: Bool, ground: Color? = nil) {
    func c(_ hex: UInt32) -> Color {
      Color(
        red: Double(hex >> 16 & 255) / 255, green: Double(hex >> 8 & 255) / 255,
        blue: Double(hex & 255) / 255)
    }
    self.ground = ground ?? (dark ? c(0x0F1513) : .white)
    ink = dark ? c(0xE8ECE9) : c(0x1B2420)
    muted = dark ? c(0x9CA8A2) : c(0x5D6762)
    green = dark ? c(0x74C69D) : c(0x1D5B42)
    onGreen = dark ? c(0x0C1411) : .white
    copper = dark ? c(0xE2A676) : c(0xC27A3D)
  }
}

private struct OnLocked: View {
  let state: TrainingAttributes.ContentState
  /// A screen that is always on, dimmed.
  @Environment(\.isLuminanceReduced) private var dimmed

  var body: some View {
    let dark = state.dark || dimmed
    let look = Look(dark: dark)
    ByItself(state: state, look: look) { now, aloud in
      VStack(alignment: .leading, spacing: 12) {
        HStack(alignment: .top, spacing: 12) {
          What(now: now, look: look).padding(.top, 18)
          Spacer(minLength: 0)
          Ticking(state: state, now: now, ink: look.ink, aloud: aloud)
            .font(.system(size: 42, weight: .bold, design: .rounded))
            .frame(maxWidth: 140, alignment: .trailing)
        }
        Under(state: state, now: now, look: look)
      }
    }
    .overlay(alignment: .topLeading) { Name(state: state, look: look) }
    .overlay(alignment: .bottomTrailing) { Press(state: state, look: look) }
    .padding(16)
    // iOS makes its own tint a little transparent, and then the edge isn't as the rest
    .background(look.ground)
    .calm()
    .environment(\.colorScheme, dark ? .dark : .light)
    .activityBackgroundTint(look.ground)
    .activitySystemActionForegroundColor(look.ink)
  }
}

/// Goes from one moment to the next with nobody telling it: they lie on top of each other, the
/// first one uppermost, and each is gone when its time is up. When it is told more, those that
/// were there are the same as before, and nothing is to move or fade: only what is uppermost shows.
private struct ByItself<Content: View>: View {
  let state: TrainingAttributes.ContentState
  let look: Look
  var to: Alignment = .topLeading
  /// Each of them, and whether it is the one that is read aloud.
  @ViewBuilder let content: (TrainingAttributes.Moment, Bool) -> Content

  var body: some View {
    let all = layers
    // the first gives the size of all, and is what is read aloud, beneath them
    content(all[0], true)
      .overlay {
        ZStack {
          ForEach(all.reversed(), id: \.key) { m in
            let one = content(m, false)
              .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: to)
              .background(look.ground)
            Group {
              if let ends = m.ends, all.count > 1 {
                one.mask(alignment: .topLeading) { Until(ends, since: state.started) }
              } else {
                one
              }
            }
            .transition(.identity)
          }
        }
        .accessibilityHidden(true)
      }
      .calm()
  }

  private var layers: [TrainingAttributes.Moment] {
    let coming = Array(state.coming(Date()))
    // without its font nothing would go away: then only what is now
    if !Until.works, let now = coming.first { return [now] }
    guard state.until != nil || coming.isEmpty else { return coming }
    // there is more than it knows of: at least never a clock that has stopped
    return coming + [
      TrainingAttributes.Moment(title: state.lost, detail: "", kind: "", act: "again", index: -1)
    ]
  }
}

extension View {
  /// Nothing moves or fades when it is told more.
  fileprivate func calm() -> some View {
    contentTransition(.identity).transaction { $0.animation = nil }
  }
}

/// Covers what it is the mask of until a time, and then nothing. It is a clock that counts down,
/// in a font where 0 is nothing and other digits cover all (`app/art/make-until.py`).
private struct Until: View {
  static let works = UIFont(name: "FriskUntil", size: 8) != nil
  let time: Date
  /// The same each time it is drawn, so that it is the same clock.
  let since: Date

  init(_ time: Date, since: Date) {
    self.time = time
    self.since = min(since, time.addingTimeInterval(-1))
  }

  var body: some View {
    // Small and made large: the place of the last digit covers everything, and whichever digit
    // isn't 0 reaches there. The rest of the line is outside, to the left.
    Text(timerInterval: since...time, countsDown: true)
      .font(.custom("FriskUntil", fixedSize: Self.size))
      .multilineTextAlignment(.trailing)
      .lineLimit(1)
      .frame(width: Self.line, height: Self.size, alignment: .trailing)
      .scaleEffect(Self.scale, anchor: .topLeading)
      .offset(x: -(Self.line - Self.size) * Self.scale)
  }

  private static let size: CGFloat = 8
  private static let line: CGFloat = 80
  private static let scale: CGFloat = 60
}

private struct Name: View {
  let state: TrainingAttributes.ContentState
  let look: Look

  var body: some View {
    Text(state.name).font(.caption.weight(.semibold)).foregroundStyle(look.green).lineLimit(1)
  }
}

/// What it is about now, and which set.
private struct What: View {
  let now: TrainingAttributes.Moment
  let look: Look

  var body: some View {
    VStack(alignment: .leading, spacing: 2) {
      Text(now.title)
        .font(.title3.weight(.bold))
        .foregroundStyle(look.ink)
        .minimumScaleFactor(0.7)
      // all of them are as high
      Text(now.detail.isEmpty ? " " : now.detail)
        .font(.subheadline)
        .foregroundStyle(look.muted)
        .minimumScaleFactor(0.8)
    }
    .lineLimit(1)
  }
}

/// The clock of the moment, which goes by itself; without one, how long the workout has been. One
/// that stands still is only words: on a real phone `pauseTime` doesn't stop it.
private struct Ticking: View {
  let state: TrainingAttributes.ContentState
  let now: TrainingAttributes.Moment
  let ink: Color
  /// As a mask it can't be read aloud, and then iOS doesn't keep the words for it: that is a fifth
  /// of all that a moment weighs (`ContentState.most`).
  let aloud: Bool

  var body: some View {
    if aloud {
      clock.foregroundStyle(ink)
    } else {
      Text(verbatim: "0:00")
        .hidden()
        .frame(maxWidth: .infinity)
        .overlay { ink.mask(alignment: .trailing) { clock } }
    }
  }

  private var clock: some View {
    text.monospacedDigit().multilineTextAlignment(.trailing).lineLimit(1)
  }

  private var text: Text {
    if let from = now.from {
      if now.kind != "up", let until = now.until, until > from {
        if let paused = state.paused { return still(until.timeIntervalSince(paused).rounded(.up)) }
        return Text(timerInterval: from...until, countsDown: true)
      }
      return up(from)
    }
    // all of it is done
    if now.index < 0, now.title != state.lost { return Text(verbatim: "") }
    return up(state.started)
  }

  private func up(_ from: Date) -> Text {
    if let paused = state.paused { return still(paused.timeIntervalSince(from).rounded(.down)) }
    return Text(timerInterval: from...from.addingTimeInterval(12 * 3600), countsDown: false)
  }

  /// As the app writes it.
  private func still(_ seconds: Double) -> Text {
    let s = max(0, Int(seconds))
    return Text(
      verbatim: s < 3600
        ? String(format: "%d:%02d", s / 60, s % 60)
        : String(format: "%d:%02d:%02d", s / 3600, s / 60 % 60, s % 60))
  }
}

/// How far the clock has come, and what the buttons say (`Press`).
private struct Under: View {
  let state: TrainingAttributes.ContentState
  let now: TrainingAttributes.Moment
  let look: Look

  var body: some View {
    HStack(spacing: Pill.between) {
      if state.paused == nil, let from = now.from, let ends = now.ends, ends > from {
        ProgressView(timerInterval: from...ends, countsDown: false) {
        } currentValueLabel: {
        }
        .progressViewStyle(.linear)
        .tint(now.kind == "rest" && state.timer ? look.copper : look.green)
      } else {
        Spacer(minLength: 0)
      }
      if let word = state.words[now.other] {
        Pill(act: now.other, word: word, look: look, main: false)
      }
      if let word = state.words[now.act] {
        Pill(act: now.act, word: word, look: look)
      }
    }
    .frame(height: Pill.height)
  }
}

private struct Pill: View {
  static let width: CGFloat = 126
  static let height: CGFloat = 34
  static let between: CGFloat = 12
  let act: String
  let word: String
  let look: Look
  /// The green one; the other is only an outline.
  var main = true

  var body: some View {
    Label(word, systemImage: sign)
      .font(.subheadline.weight(.bold))
      .lineLimit(1)
      .minimumScaleFactor(0.7)
      .foregroundStyle(main ? look.onGreen : look.ink)
      .padding(.horizontal, 10)
      .frame(width: Self.width, height: Self.height)
      .background(main ? look.green : .clear, in: Capsule())
      .overlay { if !main { Capsule().strokeBorder(look.muted.opacity(0.5), lineWidth: 1) } }
  }

  private var sign: String {
    switch act {
    case "done": "checkmark"
    case "skip": "forward.end.fill"
    case "pause": "pause.fill"
    case "stop": "stop.fill"
    case "again": "arrow.clockwise"
    default: "play.fill"
    }
  }
}

/// The buttons themselves, over what they say (`Under`): the same for all the moments, since only
/// the uppermost of what lies on top of each other can be tapped. What they do is what shows then.
private struct Press: View {
  let state: TrainingAttributes.ContentState
  let look: Look

  var body: some View {
    let coming = state.coming(Date())
    // nothing can be done when all is done, but more can be asked for when there is more
    let more = coming.isEmpty || state.until != nil ? "again" : ""
    let first = coming.first { state.words[$0.act] != nil }?.act ?? more
    let other = coming.first { state.words[$0.other] != nil }?.other ?? ""
    HStack(spacing: Pill.between) {
      if let word = state.words[other] { button(word, "other", other: true) }
      if let word = state.words[first] {
        button(word, "press", other: false)
      }
    }
  }

  /// It shows nothing itself: what a button shows once one can tap it does not change by itself.
  private func button(_ word: String, _ id: String, other: Bool) -> some View {
    Button(
      intent: TrainingAct(
        until: state.coming(Date()).isEmpty ? .distantPast : state.until, other: other)
    ) {
      Color.white.opacity(0.001).frame(width: Pill.width, height: Pill.height)
        .contentShape(Rectangle())
    }
    .buttonStyle(.plain)
    .accessibilityLabel(word)
    .accessibilityIdentifier(id)
  }
}

private struct Sign: View {
  let state: TrainingAttributes.ContentState

  var body: some View {
    Image(systemName: state.timer ? "timer" : "dumbbell.fill")
      .foregroundStyle(Look(dark: true).green)
  }
}
