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
          ByItself(state: state, look: look) { What(state: state, now: $0, look: look) }
            .padding(.leading, 6)
        }
        DynamicIslandExpandedRegion(.trailing) {
          ByItself(state: state, look: look, to: .trailing) { Ticking(state: state, now: $0) }
            .font(.system(size: 32, weight: .bold, design: .rounded))
            .padding(.trailing, 6)
        }
        DynamicIslandExpandedRegion(.bottom) {
          ByItself(state: state, look: look) { Under(state: state, now: $0, look: look) }
            .overlay(alignment: .trailing) { Press(state: state) }
            .padding(.horizontal, 6)
        }
      } compactLeading: {
        Sign(state: state)
      } compactTrailing: {
        ByItself(state: state, look: look, to: .trailing) { Ticking(state: state, now: $0) }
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
    ByItself(state: state, look: look) { now in
      VStack(alignment: .leading, spacing: 12) {
        HStack(alignment: .top, spacing: 12) {
          What(state: state, now: now, look: look)
          Spacer(minLength: 0)
          Ticking(state: state, now: now)
            .font(.system(size: 42, weight: .bold, design: .rounded))
            .foregroundStyle(look.ink)
            .frame(maxWidth: 140, alignment: .trailing)
        }
        Under(state: state, now: now, look: look)
      }
    }
    .overlay(alignment: .bottomTrailing) { Press(state: state) }
    .padding(16)
    .environment(\.colorScheme, dark ? .dark : .light)
    .activityBackgroundTint(look.ground)
    .activitySystemActionForegroundColor(look.ink)
  }
}

/// Goes from one moment to the next with nobody telling it: they lie on top of each other, the
/// first one uppermost, and each is gone when its time is up.
private struct ByItself<Content: View>: View {
  let state: TrainingAttributes.ContentState
  let look: Look
  var to: Alignment = .topLeading
  @ViewBuilder let content: (TrainingAttributes.Moment) -> Content

  var body: some View {
    let all = layers
    // the first gives the size of all
    content(all[0])
      .hidden()
      .overlay {
        ZStack {
          ForEach(Array(all.enumerated().reversed()), id: \.offset) { i, m in
            let one = content(m)
              .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: to)
              .background(look.ground)
              // read aloud is only what is seen
              .accessibilityHidden(i > 0)
            if let ends = m.ends, all.count > 1 {
              #if LAB
                switch state.words["how"] {
                case "none": one
                case "big":
                  one.mask(alignment: .topLeading) {
                    Text(timerInterval: min(Date(), ends.addingTimeInterval(-1))...ends, countsDown: true)
                      .font(.custom("FriskUntil", fixedSize: 160)).lineLimit(1)
                      .frame(width: 800, height: 160, alignment: .leading)
                  }
                case "sys":
                  one.mask(alignment: .topLeading) {
                    Text(timerInterval: min(Date(), ends.addingTimeInterval(-1))...ends, countsDown: true)
                      .font(.system(size: 90, weight: .black)).lineLimit(1)
                  }
                default: one.mask(alignment: .topLeading) { Until(ends) }
                }
              #else
                one.mask(alignment: .topLeading) { Until(ends) }
              #endif
            } else {
              one
            }
          }
        }
      }
  }

  private var layers: [TrainingAttributes.Moment] {
    let coming = Array(state.coming(Date()))
    // without its font nothing would go away: then only what is now
    if !Until.works, let now = coming.first { return [now] }
    guard coming.last?.ends != nil || coming.isEmpty else { return coming }
    // there is more than it knows of: at least never a clock that has stopped
    let last = state.moments.last
    return coming + [
      TrainingAttributes.Moment(
        title: state.lost, detail: "", kind: "", act: state.timer ? last?.act ?? "" : "", index: -1)
    ]
  }
}

/// Covers what it is the mask of until a time, and then nothing. It is a clock that counts down,
/// in a font where all is a block but "0:00" (`app/art/make-until.py`).
private struct Until: View {
  static let works = UIFont(name: "FriskUntil", size: 8) != nil
  let time: Date

  init(_ time: Date) { self.time = time }

  var body: some View {
    let now = Date()
    // small and made large: its first sign alone covers everything
    Text(timerInterval: min(now, time.addingTimeInterval(-1))...time, countsDown: true)
      .font(.custom("FriskUntil", fixedSize: 8))
      .lineLimit(1)
      .frame(width: 80, height: 8, alignment: .leading)
      .scaleEffect(60, anchor: .topLeading)
  }
}

/// The workout, what it is about now, and which set.
private struct What: View {
  let state: TrainingAttributes.ContentState
  let now: TrainingAttributes.Moment
  let look: Look

  var body: some View {
    VStack(alignment: .leading, spacing: 2) {
      Text(state.name)
        .font(.caption.weight(.semibold))
        .foregroundStyle(look.green)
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

/// The clock of the moment, which goes by itself; without one, how long the workout has been.
private struct Ticking: View {
  let state: TrainingAttributes.ContentState
  let now: TrainingAttributes.Moment

  var body: some View {
    text.monospacedDigit().multilineTextAlignment(.trailing).lineLimit(1)
  }

  private var text: Text {
    if let from = now.from {
      if now.kind != "up", let until = now.until, until > from {
        return Text(timerInterval: from...until, pauseTime: state.paused, countsDown: true)
      }
      return up(from)
    }
    // all of it is done
    if now.act.isEmpty, now.title != state.lost { return Text(verbatim: "") }
    return up(state.started)
  }

  private func up(_ from: Date) -> Text {
    Text(
      timerInterval: from...from.addingTimeInterval(12 * 3600), pauseTime: state.paused,
      countsDown: false)
  }
}

/// How far the clock has come, and what the button says.
private struct Under: View {
  let state: TrainingAttributes.ContentState
  let now: TrainingAttributes.Moment
  let look: Look

  var body: some View {
    HStack(spacing: 14) {
      if state.paused == nil, let from = now.from, let ends = now.ends, ends > from {
        ProgressView(timerInterval: from...ends, countsDown: false) {
        } currentValueLabel: {
        }
        .progressViewStyle(.linear)
        .tint(now.kind == "rest" && state.timer ? look.copper : look.green)
      } else {
        Spacer(minLength: 0)
      }
      if let word = state.words[now.act] {
        Label(word, systemImage: sign(now.act))
          .font(.subheadline.weight(.bold))
          .lineLimit(1)
          .fixedSize()
          .foregroundStyle(look.onGreen)
          .padding(.horizontal, 14)
          .frame(height: Press.height)
          .background(look.green, in: Capsule())
      }
    }
    .frame(height: Press.height)
  }

  private func sign(_ act: String) -> String {
    switch act {
    case "done": "checkmark"
    case "skip": "forward.end.fill"
    case "pause": "pause.fill"
    default: "play.fill"
    }
  }
}

/// The button itself, over what it says: one for all the moments, since only the uppermost of
/// what lies on top of each other can be tapped. What it does is what it says then.
private struct Press: View {
  static let height: CGFloat = 34
  let state: TrainingAttributes.ContentState

  var body: some View {
    if let act = state.coming(Date()).first(where: { state.words[$0.act] != nil })?.act,
      let word = state.words[act]
    {
      Button(intent: TrainingAct()) {
        Color.white.opacity(0.001).frame(width: 130, height: Self.height).contentShape(Rectangle())
      }
      .buttonStyle(.plain)
      .accessibilityLabel(word)
      .accessibilityIdentifier("press")
    }
  }
}

private struct Sign: View {
  let state: TrainingAttributes.ContentState

  var body: some View {
    Image(systemName: state.timer ? "timer" : "dumbbell.fill")
      .foregroundStyle(Look(dark: true).green)
  }
}
