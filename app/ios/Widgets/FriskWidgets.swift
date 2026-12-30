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
      OnLocked(state: context.state, stale: context.isStale)
    } dynamicIsland: { context in
      let state = context.state
      // the island is black whatever one has chosen
      let look = Look(dark: true, ground: .black)
      return DynamicIsland {
        DynamicIslandExpandedRegion(.leading) {
          VStack(alignment: .leading, spacing: 2) {
            Name(state: state, look: look)
            ByItself(state: state, look: look) { What(now: $0, look: look) }
          }
          .padding(.leading, 6)
        }
        DynamicIslandExpandedRegion(.trailing) {
          ByItself(state: state, look: look, to: .trailing) { Ticking(state: state, now: $0) }
            .font(.system(size: 32, weight: .bold, design: .rounded))
            .padding(.trailing, 6)
        }
        DynamicIslandExpandedRegion(.bottom) {
          ByItself(state: state, look: look) { Under(state: state, now: $0, look: look) }
            .overlay(alignment: .trailing) { Press(state: state, look: look) }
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

#if LAB
  struct Quiet: ViewModifier {
    let on: Bool
    func body(content: Content) -> some View {
      if on { content.accessibilityElement(children: .ignore) } else { content }
    }
  }

  extension TrainingAttributes.ContentState {
    /// What the lab leaves out, to see what it weighs.
    func without(_ part: String) -> Bool { words["v"]?.contains(part) ?? false }
  }
#endif

private struct OnLocked: View {
  let state: TrainingAttributes.ContentState
  /// iOS draws it anew when it is.
  let stale: Bool
  /// A screen that is always on, dimmed.
  @Environment(\.isLuminanceReduced) private var dimmed

  var body: some View {
    #if LAB
      let dark = state.without("d") ? state.dark : state.dark || dimmed
    #else
      let dark = state.dark || dimmed
    #endif
    let look = Look(dark: dark)
    ByItself(state: state, look: look) { now in
      VStack(alignment: .leading, spacing: 12) {
        HStack(alignment: .top, spacing: 12) {
          #if LAB
            if !state.without("w") { What(now: now, look: look).padding(.top, 18) }
          #else
            What(now: now, look: look).padding(.top, 18)
          #endif
          Spacer(minLength: 0)
          #if LAB
            if !state.without("t") {
              Ticking(state: state, now: now)
                .font(.system(size: 42, weight: .bold, design: .rounded))
                .foregroundStyle(look.ink)
                .frame(maxWidth: 140, alignment: .trailing)
            }
          #else
            Ticking(state: state, now: now)
              .font(.system(size: 42, weight: .bold, design: .rounded))
              .foregroundStyle(look.ink)
              .frame(maxWidth: 140, alignment: .trailing)
          #endif
        }
        #if LAB
          if !state.without("p") { Under(state: state, now: now, look: look) }
        #else
          Under(state: state, now: now, look: look)
        #endif
      }
    }
    .overlay(alignment: .topLeading) { Name(state: state, look: look) }
    #if LAB
      .overlay(alignment: .top) {
        Text(verbatim: "\(Int(Date().timeIntervalSince(state.started)))\(stale ? "S" : "")")
          .font(.caption).foregroundStyle(look.copper)
      }
    #endif
    .overlay(alignment: .bottomTrailing) { Press(state: state, look: look) }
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
              #if LAB
                .modifier(Quiet(on: state.without("c") && i > 0))
              #endif
            #if LAB
              let masked = !state.without("u")
            #else
              let masked = true
            #endif
            if let ends = m.ends, all.count > 1, masked {
              #if LAB
                if state.without("o") {
                  one.mask(alignment: .topLeading) { Text(ends, style: .offset).font(.custom("FriskUntil", fixedSize: 8)) }
                } else if state.without("r") {
                  one.mask(alignment: .topLeading) { Text(ends, style: .timer).font(.custom("FriskUntil", fixedSize: 8)) }
                } else {
                  one.mask(alignment: .topLeading) { Until(ends) }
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
    guard state.until != nil || coming.isEmpty else { return coming }
    // there is more than it knows of: at least never a clock that has stopped
    return coming + [
      TrainingAttributes.Moment(title: state.lost, detail: "", kind: "", act: "again", index: -1)
    ]
  }
}

/// Covers what it is the mask of until a time, and then nothing. It is a clock that counts down,
/// in a font where 0 is nothing and other digits cover all (`app/art/make-until.py`).
private struct Until: View {
  static let works = UIFont(name: "FriskUntil", size: 8) != nil
  let time: Date

  init(_ time: Date) { self.time = time }

  var body: some View {
    // Small and made large: the place of the last digit covers everything, and whichever digit
    // isn't 0 reaches there. The rest of the line is outside, to the left.
    Text(timerInterval: min(Date(), time.addingTimeInterval(-1))...time, countsDown: true)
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

/// The clock of the moment, which goes by itself; without one, how long the workout has been.
private struct Ticking: View {
  let state: TrainingAttributes.ContentState
  let now: TrainingAttributes.Moment

  var body: some View {
    #if LAB
      if state.without("a") {
        text.monospacedDigit().multilineTextAlignment(.trailing).lineLimit(1)
          .accessibilityHidden(true)
      } else if state.without("m") {
        // as a mask of a colour nothing is read aloud
        Rectangle().mask(alignment: .trailing) {
          text.monospacedDigit().multilineTextAlignment(.trailing).lineLimit(1)
        }
      } else {
        text.monospacedDigit().multilineTextAlignment(.trailing).lineLimit(1)
      }
    #else
      text.monospacedDigit().multilineTextAlignment(.trailing).lineLimit(1)
    #endif
  }

  private var text: Text {
    if let from = now.from {
      if now.kind != "up", let until = now.until, until > from {
        #if LAB
          if state.without("s") { return Text(until, style: .timer) }
        #endif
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

/// How far the clock has come, and what the button says if it isn't the same for all of them.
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
      if state.act != nil {
        // drawn once, over all of them (`Press`)
        Color.clear.frame(width: Pill.width)
      } else if let word = state.words[now.act] {
        Pill(act: now.act, word: word, look: look)
      }
    }
    .frame(height: Pill.height)
  }
}

private struct Pill: View {
  static let width: CGFloat = 126
  static let height: CGFloat = 34
  let act: String
  let word: String
  let look: Look

  var body: some View {
    Label(word, systemImage: sign)
      .font(.subheadline.weight(.bold))
      .lineLimit(1)
      .minimumScaleFactor(0.7)
      .foregroundStyle(look.onGreen)
      .padding(.horizontal, 10)
      .frame(width: Self.width, height: Self.height)
      .background(look.green, in: Capsule())
  }

  private var sign: String {
    switch act {
    case "done": "checkmark"
    case "skip": "forward.end.fill"
    case "pause": "pause.fill"
    case "again": "arrow.clockwise"
    default: "play.fill"
    }
  }
}

/// The button itself, over what it says: one for all the moments, since only the uppermost of
/// what lies on top of each other can be tapped. What it does is what shows then.
private struct Press: View {
  let state: TrainingAttributes.ContentState
  let look: Look

  var body: some View {
    let coming = state.coming(Date())
    // nothing can be done when all is done, but more can be asked for when there is more
    let more = coming.isEmpty || state.until != nil ? "again" : ""
    let first = coming.first { state.words[$0.act] != nil }?.act ?? more
    if let word = state.words[first] {
      ZStack {
        if let act = state.act { pill(act, word) }
        // The button shows nothing itself: what a button shows once one can tap it does not
        // change by itself.
        Button(intent: TrainingAct()) {
          Color.white.opacity(0.001).frame(width: Pill.width, height: Pill.height)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(word)
        .accessibilityIdentifier("press")
      }
    }
  }

  /// What it says now, and beneath it what it says when that is over.
  @ViewBuilder private func pill(_ act: String, _ word: String) -> some View {
    let now = Pill(act: act, word: word, look: look)
    if let until = state.until, let again = state.words["again"] {
      Pill(act: "again", word: again, look: look)
        .overlay { now.background(look.ground).mask(alignment: .topLeading) { Until(until) } }
    } else {
      now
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
