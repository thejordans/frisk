import AVFoundation
import ActivityKit
import Flutter
import UIKit
import UserNotifications
import os

/// The sounds of a workout, over whatever music plays, and what the phone shows and says when
/// it is locked or another app shows. Dart: `training/signals.dart`.
///
/// While a clock runs the app is kept going in the background by a sound without a sound, so
/// that it gives the signals itself: to the second, over the music, and also when the phone is
/// on silent. If iOS stops it all the same (a phone call), the phone says it instead.
class Signals {
  static let shared = Signals()
  /// As many as the core tells beforehand.
  private static let most = 40
  /// So long after a signal should have come the phone gives it, if the app hasn't.
  private static let late = 3.0

  private var channel: FlutterMethodChannel?
  private var player: AVAudioPlayer?
  /// What keeps the app going.
  private var silence: AVAudioPlayer?
  /// Locked, or another app shows.
  private var away = false
  /// What is being told to the locked phone that must show: there is no silence meanwhile, or
  /// iOS doesn't let it.
  private var telling = 0
  /// How it stands, as last told.
  private var alarms: [[String: Any]] = []
  private var loud = true
  private var shown: Task<Void, Never>?

  func attach(_ messenger: FlutterBinaryMessenger) {
    let channel = FlutterMethodChannel(name: "frisk/training", binaryMessenger: messenger)
    channel.setMethodCallHandler { [weak self] call, result in
      guard let self else { return result(nil) }
      switch call.method {
      case "sound":
        self.play((call.arguments as? FlutterStandardTypedData)?.data)
        result(nil)
      case "allow":
        UNUserNotificationCenter.current()
          .requestAuthorization(options: [.alert, .sound]) { _, _ in
            DispatchQueue.main.async { result(nil) }
          }
      case "allowed":
        UNUserNotificationCenter.current().getNotificationSettings { s in
          DispatchQueue.main.async { result(s.authorizationStatus != .denied) }
        }
      case "plan": self.told(call.arguments as? [String: Any] ?? [:]) { result(nil) }
      case "remind":
        self.remind(call.arguments as? [String: Any] ?? [:])
        result(nil)
      default: result(FlutterMethodNotImplemented)
      }
    }
    self.channel = channel
    let center = NotificationCenter.default
    let on = { (name: Notification.Name, f: @escaping (Notification) -> Void) in
      _ = center.addObserver(forName: name, object: nil, queue: .main, using: f)
    }
    on(UIApplication.willResignActiveNotification) { [weak self] _ in self?.leave(true) }
    on(UIApplication.didBecomeActiveNotification) { [weak self] _ in self?.leave(false) }
    on(AVAudioSession.interruptionNotification) { [weak self] note in
      let type = note.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt
      if type == AVAudioSession.InterruptionType.began.rawValue { self?.silence = nil }
      self?.keepGoing()
      self?.plan()
    }
    if #available(iOS 17.0, *) {
      Task { @MainActor in
        TrainingTap.run = { [weak self] at, until in await self?.tapped(at, until) }
      }
    }
  }

  // MARK: - sounds

  private func session() {
    // beside the music and not in place of it; also when the phone is on silent
    let session = AVAudioSession.sharedInstance()
    try? session.setCategory(.playback, options: [.mixWithOthers])
    try? session.setActive(true)
  }

  private func play(_ wav: Data?) {
    guard let wav else { return }
    session()
    player = try? AVAudioPlayer(data: wav)
    let heard = player?.play() ?? false
    if away { os_log("signal in the background, heard: %d", heard ? 1 : 0) }
  }

  private var going: Bool { silence?.isPlaying ?? false }

  /// Keeps the app going for as long as there is something to say.
  private func keepGoing() {
    guard away, telling == 0, !alarms.isEmpty else {
      silence?.stop()
      silence = nil
      return
    }
    if going { return }
    session()
    silence = try? AVAudioPlayer(data: Signals.nothing)
    silence?.numberOfLoops = -1
    let on = silence?.play() ?? false
    os_log("kept going in the background: %d", on ? 1 : 0)
  }

  /// A second of silence, 16 bits at 8 000 Hz.
  private static let nothing: Data = {
    let n: UInt32 = 16000
    var d = Data()
    func put<T: FixedWidthInteger>(_ v: T) {
      withUnsafeBytes(of: v.littleEndian) { d.append(contentsOf: $0) }
    }
    d.append(contentsOf: Array("RIFF".utf8))
    put(UInt32(36) + n)
    d.append(contentsOf: Array("WAVEfmt ".utf8))
    put(UInt32(16))
    put(UInt16(1))
    put(UInt16(1))
    put(UInt32(8000))
    put(UInt32(16000))
    put(UInt16(2))
    put(UInt16(16))
    d.append(contentsOf: Array("data".utf8))
    put(n)
    d.append(Data(count: Int(n)))
    return d
  }()

  // MARK: - away

  private func leave(_ gone: Bool) {
    away = gone
    keepGoing()
    plan()
  }

  /// How the workout stands now.
  private func told(_ what: [String: Any], then: @escaping () -> Void) {
    alarms = what["alarms"] as? [[String: Any]] ?? []
    loud = what["sound"] as? Bool ?? true
    guard #available(iOS 17.0, *) else {
      keepGoing()
      plan()
      return then()
    }
    let show = what["show"] as? [String: Any]
    let before = shown
    shown = Task { @MainActor in
      await before?.value
      let state = show.flatMap(Shown.state)
      if !Shown.needs(state) {
        // it goes on by itself
        Shown.last = state
      } else if !self.going {
        // before there is sound, since iOS lets nothing be shown then
        await Shown.put(state)
      } else if Shown.room(state), !Shown.strict {
        await self.quietly { await Shown.put(state) }
      } else {
        // at the next step then
        Shown.last = state
      }
      self.keepGoing()
      self.plan()
      then()
    }
  }

  /// A tap on what the phone shows. The app may have slept until now.
  @MainActor
  @available(iOS 17.0, *)
  private func tapped(_ at: Date, _ until: Date?) async {
    guard let channel, let now = Shown.meant(at, until) else { return }
    let (act, index) = (now.act, now.index)
    os_log("tapped on the locked phone: %{public}@", act)
    telling += 1
    keepGoing()
    try? AVAudioSession.sharedInstance().setActive(false)
    await withCheckedContinuation { (done: CheckedContinuation<Void, Never>) in
      channel.invokeMethod("act", arguments: ["act": act, "index": index]) { _ in done.resume() }
    }
    // once more, if iOS hadn't noticed that it was quiet
    try? await Task.sleep(for: .milliseconds(400))
    await Shown.again()
    telling -= 1
    keepGoing()
    plan()
    os_log("the tap is seen to")
  }

  /// The locked phone will soon have shown all it was told of: a moment without sound, so that
  /// iOS lets it be told more. If the sound can't begin again the phone gives the signals.
  @MainActor
  @available(iOS 17.0, *)
  private func quietly(_ tell: () async -> Void) async {
    // what keeps the app going without sound, for half a minute at most
    let task = UIApplication.shared.beginBackgroundTask()
    if let player, player.isPlaying {
      try? await Task.sleep(for: .seconds(min(2, player.duration - player.currentTime + 0.1)))
    }
    telling += 1
    keepGoing()
    try? AVAudioSession.sharedInstance().setActive(false)
    try? await Task.sleep(for: .milliseconds(400))
    await tell()
    try? await Task.sleep(for: .milliseconds(300))
    telling -= 1
    keepGoing()
    os_log("told more in a pause, shown: %d, going: %d", Shown.known ? 1 : 0, going ? 1 : 0)
    UIApplication.shared.endBackgroundTask(task)
  }

  // MARK: - what the phone says by itself

  /// In place of what was planned before. None of it shows while the app does: there the app
  /// says it itself. Kept going it does so when away too; then the phone only lights up when it
  /// is one's turn again, and gives a signal if the app is late with it.
  private func plan() {
    let center = UNUserNotificationCenter.current()
    let old = (0..<Signals.most).map { "training-\($0)" }
    center.removePendingNotificationRequests(withIdentifiers: old + ["training-turn"])
    center.removeDeliveredNotifications(withIdentifiers: old)
    if !away || !alarms.isEmpty {
      center.removeDeliveredNotifications(withIdentifiers: ["training-turn"])
    }
    let kept = going
    for (i, a) in alarms.prefix(Signals.most).enumerated() {
      say(a, as: "training-\(i)", loud: loud, late: kept ? Signals.late : 0)
    }
    if kept, let last = alarms.last { say(last, as: "training-turn", loud: false) }
  }

  /// "It has been a while", once; without a time, not at all.
  private func remind(_ what: [String: Any]) {
    let center = UNUserNotificationCenter.current()
    center.removePendingNotificationRequests(withIdentifiers: ["reminder"])
    center.removeDeliveredNotifications(withIdentifiers: ["reminder"])
    say(what, as: "reminder", loud: true)
  }

  private func say(_ a: [String: Any], as id: String, loud: Bool, late: Double = 0) {
    guard let at = a["at"] as? Int else { return }
    let wait = Double(at) / 1000 - Date().timeIntervalSince1970 + late
    if wait < 0.5 { return }
    let words = UNMutableNotificationContent()
    words.title = a["title"] as? String ?? ""
    words.body = a["body"] as? String ?? ""
    words.sound = loud ? .default : nil
    UNUserNotificationCenter.current().add(
      UNNotificationRequest(
        identifier: id, content: words,
        trigger: UNTimeIntervalNotificationTrigger(timeInterval: wait, repeats: false)))
  }
}

/// The workout on the locked phone (`TrainingAttributes`).
@available(iOS 17.0, *)
private enum Shown {
  /// The workout it was shown for: one who has swiped it away doesn't get it back.
  @MainActor private static var began: Date?
  /// How it stands.
  @MainActor fileprivate static var last: TrainingAttributes.ContentState?
  /// What the phone was told last: what shows, if iOS let it be.
  @MainActor private static var seen: TrainingAttributes.ContentState?

  @MainActor
  static func again() async {
    if let last { await put(last) }
  }

  /// Whether what it was told last is what iOS has.
  @MainActor
  static var known: Bool {
    let has = Activity<TrainingAttributes>.activities.first?.content.state
    guard let a = has?.moments.last, let b = last?.moments.last else { return false }
    return a.title == b.title && a.index == b.index
      && abs((a.ends ?? .distantPast).timeIntervalSince(b.ends ?? .distantPast)) < 0.1
  }

  /// Whether the phone must be told: it isn't as it was said to be, or a good part of what it can
  /// show has been. So early that there is time for once more if iOS didn't manage to draw it: it
  /// gives that ten seconds, and doesn't say when they weren't enough. Each time costs the phone
  /// some seconds of work, so not for what it knows already.
  @MainActor
  static func needs(_ state: TrainingAttributes.ContentState?) -> Bool {
    let none = Activity<TrainingAttributes>.activities.isEmpty
    guard let state else { return !none }
    // swiped away, or not allowed; and it can't begin while the app isn't seen
    if none {
      return began != state.started && ActivityAuthorizationInfo().areActivitiesEnabled
        && UIApplication.shared.applicationState != .background
    }
    guard let seen else { return true }
    let now = Date().addingTimeInterval(0.3)
    func left(_ s: TrainingAttributes.ContentState) -> [TrainingAttributes.Moment] {
      s.paused == nil
        ? s.moments.filter { ($0.ends ?? .distantFuture) > now } : Array(s.moments.prefix(1))
    }
    let (known, real) = (left(seen), left(state))
    var same = seen
    same.moments = state.moments
    guard same == state, !known.isEmpty, zip(known, real).allSatisfy({ $0 == $1 }) else { return true }
    // it ends with something one does oneself
    guard state.paused == nil, seen.moments.prefix(seen.drawn).last?.ends != nil else { return false }
    let gone = seen.moments.count - known.count
    return seen.drawn - gone <= seen.drawn * 5 / 8
  }

  /// Whether there is time to tell it something before the next signal.
  @MainActor
  static func room(_ state: TrainingAttributes.ContentState?) -> Bool {
    (state?.moments.first?.ends?.timeIntervalSinceNow ?? 60) > 4.5
  }

  /// What a tap is about. `until`: from then on the phone knew of no more and said "again",
  /// whatever the app has told it since.
  @MainActor
  static func meant(_ at: Date, _ until: Date?) -> TrainingAttributes.Moment? {
    if let until, until <= at {
      // one meant what was there a moment ago
      return at.timeIntervalSince(until) < 1 ? nil : .again
    }
    return (last ?? Activity<TrainingAttributes>.activities.first?.content.state)?.meant(at)
  }

  /// A simulator told to be as a real phone at its worst, which takes no notice of an app that
  /// plays, and doesn't draw it anew by itself: `-strict YES` (`.github/iphone`).
  static let strict: Bool = {
    #if targetEnvironment(simulator)
      return UserDefaults.standard.bool(forKey: "strict")
    #else
      return false
    #endif
  }()

  /// Whether the phone has an island: then the room at the edge of its screen is 59 points or
  /// more, with a notch at most 50. Until a window has said so it is taken to have one, since iOS
  /// shows nothing at all of what is too heavy (`ContentState.most`).
  @MainActor private static var hasIsland = true

  @MainActor
  private static var island: Bool {
    let edges = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
      .flatMap(\.windows).map(\.safeAreaInsets)
    if let most = edges.map({ max($0.top, $0.left, $0.right) }).max(), most > 0 {
      hasIsland = most > 54
    }
    return hasIsland
  }

  @MainActor
  static func state(_ show: [String: Any]) -> TrainingAttributes.ContentState? {
    func time(_ v: Any?) -> Date? {
      (v as? NSNumber).map { Date(timeIntervalSince1970: $0.doubleValue / 1000) }
    }
    guard let started = time(show["started"]) else { return nil }
    return TrainingAttributes.ContentState(
      name: show["name"] as? String ?? "",
      timer: show["timer"] as? Bool ?? false,
      dark: show["dark"] as? Bool ?? false,
      started: started,
      paused: time(show["paused"]),
      moments: (show["moments"] as? [[String: Any]] ?? []).map { m in
        TrainingAttributes.Moment(
          title: m["title"] as? String ?? "",
          detail: m["detail"] as? String ?? "",
          kind: m["kind"] as? String ?? "",
          from: time(m["from"]),
          until: time(m["until"]),
          ends: time(m["ends"]),
          act: m["act"] as? String ?? "",
          index: m["index"] as? Int ?? -1)
      },
      words: show["words"] as? [String: String] ?? [:],
      lost: show["lost"] as? String ?? "",
      drawn: TrainingAttributes.ContentState.most(island: island)
    ).fitting
  }

  /// Not while the app plays in the background: a real phone takes no notice then.
  @MainActor
  static func put(_ state: TrainingAttributes.ContentState?) async {
    let all = Activity<TrainingAttributes>.activities
    last = state
    seen = state
    guard let state else {
      began = nil
      for a in all { await a.end(nil, dismissalPolicy: .immediate) }
      return
    }
    var known = state
    if strict { known.moments = Array(state.moments.prefix(state.drawn)) }
    let content = ActivityContent(state: known, staleDate: known.redraw, relevanceScore: 100)
    if let a = all.first(where: { $0.activityState == .active || $0.activityState == .stale }) {
      began = state.started
      return await a.update(content)
    }
    guard began != state.started, ActivityAuthorizationInfo().areActivitiesEnabled else { return }
    do {
      _ = try Activity.request(attributes: TrainingAttributes(), content: content)
      began = state.started
      os_log("shown on the locked phone")
    } catch {
      os_log("not shown on the locked phone: %{public}@", "\(error)")
    }
  }
}
