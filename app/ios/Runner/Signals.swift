import AVFoundation
import ActivityKit
import Flutter
import UIKit
import UserNotifications
import os

/// The sounds of a workout, and what the phone shows and says when it is locked or another app
/// shows. Dart: `training/signals.dart`.
///
/// While the app is seen it gives the signals itself, over whatever music plays. Else the phone
/// does, as notifications planned beforehand: a locked iPhone lets no app begin to sound. Each says
/// what comes, since iOS gives no sound to one without words, and is taken away when it has been
/// heard. All are quiet when the phone is on silent. iOS's workout mode (`Workout`) keeps the app going, so
/// that the locked phone is told how it stands, and of more signals than can be planned at once.
class Signals {
  static let shared = Signals()
  /// As many as are planned at a time: iOS keeps 64 for an app.
  private static let most = 40
  /// The last seconds before a signal are counted, in the same sound.
  private static let count = 3.0
  /// So long after it began one has been heard. A simulator holds each back for ten seconds, waiting
  /// for a part of iOS that it hasn't got.
  #if targetEnvironment(simulator)
    private static let heard = 15.0
  #else
    private static let heard = 4.5
  #endif

  private var channel: FlutterMethodChannel?
  private var player: AVAudioPlayer?
  /// Locked, or another app shows.
  private var away = false
  /// How it stands, as last told.
  private var alarms: [[String: Any]] = []
  private var loud = true
  private var shown: Task<Void, Never>?
  /// A tap on the locked phone is being seen to.
  private var tapping = false
  /// What the phone is to say by itself.
  private var planned: Set<String> = []
  /// Whether one has let it, as last seen.
  private var may: Bool?

  func attach(_ messenger: FlutterBinaryMessenger) {
    let channel = FlutterMethodChannel(name: "frisk/training", binaryMessenger: messenger)
    channel.setMethodCallHandler { [weak self] call, result in
      guard let self else { return result(nil) }
      switch call.method {
      case "sounds":
        self.keep(call.arguments as? [String: FlutterStandardTypedData] ?? [:])
        result(nil)
      case "sound":
        self.play((call.arguments as? FlutterStandardTypedData)?.data)
        result(nil)
      case "allow":
        UNUserNotificationCenter.current()
          .requestAuthorization(options: [.alert, .sound]) { _, _ in
            Task { @MainActor in
              self.learn()
              if #available(iOS 17.0, *) { await self.mode() }
              result(nil)
            }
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
    // left by an app that was closed
    UNUserNotificationCenter.current().getPendingNotificationRequests { all in
      let old = all.map(\.identifier).filter { $0.hasPrefix("training-") }
      DispatchQueue.main.async { self.planned.formUnion(old) }
    }
    learn()
    let center = NotificationCenter.default
    let on = { (name: Notification.Name, f: @escaping (Notification) -> Void) in
      _ = center.addObserver(forName: name, object: nil, queue: .main, using: f)
    }
    on(UIApplication.willResignActiveNotification) { [weak self] _ in self?.leave(true) }
    on(UIApplication.didBecomeActiveNotification) { [weak self] _ in self?.leave(false) }
    if #available(iOS 17.0, *) {
      Task { @MainActor in
        TrainingTap.run = { [weak self] in await self?.tapped($0, $1, $2) }
        await Workout.shared.tidy()
        #if targetEnvironment(simulator)
          // asked for at once, for the test (`.github/iphone`)
          if UserDefaults.standard.bool(forKey: "health") {
            _ = try? await UNUserNotificationCenter.current()
              .requestAuthorization(options: [.alert, .sound])
            self.learn()
            await self.mode()
          }
        #endif
      }
    }
  }

  // MARK: - sounds

  /// While the app is seen: beside the music and not in place of it, and not when on silent.
  private func play(_ wav: Data?) {
    guard let wav, !away else { return }
    let session = AVAudioSession.sharedInstance()
    try? session.setCategory(.ambient)
    try? session.setActive(true)
    player = try? AVAudioPlayer(data: wav)
    player?.play()
  }

  /// Puts the sounds where a notification finds them.
  private func keep(_ sounds: [String: FlutterStandardTypedData]) {
    let files = FileManager.default
    guard
      let folder = files.urls(for: .libraryDirectory, in: .userDomainMask).first?
        .appendingPathComponent("Sounds")
    else { return }
    try? files.createDirectory(at: folder, withIntermediateDirectories: true)
    for (name, wav) in sounds {
      let file = folder.appendingPathComponent(Signals.file(name))
      if (try? Data(contentsOf: file)) != wav.data {
        try? wav.data.write(to: file, options: [.atomic, .noFileProtection])
      }
    }
  }

  private static func file(_ name: String) -> String { "frisk-\(name).wav" }

  /// Asks for iOS's workout mode, the first time, and begins it if something goes on already.
  @MainActor
  @available(iOS 17.0, *)
  private func mode() async {
    await Workout.shared.allow()
    if let started = Shown.last?.started {
      Workout.shared.begin(started, counting: !alarms.isEmpty)
    }
  }

  // MARK: - away

  private func leave(_ gone: Bool) {
    away = gone
    if !alarms.isEmpty { TrainingLog.note(gone ? "away" : "back") }
    if !gone {
      clear(all: true)
      learn()
    }
  }

  /// Whether one lets it. iOS says nothing of what was planned before that, not even afterwards
  /// (seen in its simulator), so then all is planned anew: the training begins while it asks.
  private func learn() {
    UNUserNotificationCenter.current().getNotificationSettings { s in
      let now = s.authorizationStatus != .denied && s.authorizationStatus != .notDetermined
      DispatchQueue.main.async {
        let before = self.may
        self.may = now
        guard now, before == false else { return }
        TrainingLog.note("signals allowed: planned anew")
        UNUserNotificationCenter.current().removePendingNotificationRequests(
          withIdentifiers: Array(self.planned))
        self.planned = []
        self.plan()
      }
    }
  }

  /// Takes away what the phone has said: what it shows of the workout says it better. But not that
  /// it is one's turn again, until the app is seen.
  private func clear(all: Bool) {
    let center = UNUserNotificationCenter.current()
    center.getDeliveredNotifications { said in
      let now = Date()
      let old = said.filter { n in
        let id = n.request.identifier
        guard id.hasPrefix("training-") else { return false }
        let heard = now.timeIntervalSince(n.date) > Signals.heard
        return all || heard && !id.hasSuffix("-turn")
      }
      center.removeDeliveredNotifications(withIdentifiers: old.map(\.request.identifier))
    }
  }

  /// How the workout stands now.
  private func told(_ what: [String: Any], then: @escaping () -> Void) {
    alarms = what["alarms"] as? [[String: Any]] ?? []
    loud = what["sound"] as? Bool ?? true
    plan()
    if away {
      // the one that says what begins now has been heard by then
      DispatchQueue.main.asyncAfter(deadline: .now() + 2) { [weak self] in
        self?.clear(all: false)
      }
    }
    guard #available(iOS 17.0, *) else { return then() }
    let show = what["show"] as? [String: Any]
    let before = shown
    let counting = !alarms.isEmpty
    shown = Task { @MainActor in
      await before?.value
      let state = show.flatMap(Shown.state)
      if let state {
        Workout.shared.begin(state.started, counting: counting)
      } else {
        Workout.shared.end()
      }
      if Shown.needs(state), !(Shown.strict && self.away && !self.tapping) {
        await Shown.put(state)
        if self.away { self.look() }
      } else {
        // it goes on by itself
        Shown.last = state
      }
      then()
    }
  }

  /// Whether iOS took what the locked phone was told, for the log.
  @MainActor
  @available(iOS 17.0, *)
  private func look() {
    Task {
      try? await Task.sleep(for: .seconds(1))
      TrainingLog.note("told, known: \(Shown.known)")
    }
  }

  /// A tap on what the phone shows. The app may have slept until now.
  @MainActor
  @available(iOS 17.0, *)
  private func tapped(_ at: Date, _ until: Date?, _ other: Bool) async {
    guard let channel, let now = Shown.meant(at, until) else { return }
    let (act, index) = (other ? now.other : now.act, now.index)
    if act.isEmpty { return }
    os_log("tapped on the locked phone: %{public}@", act)
    TrainingLog.note("tapped: \(act)")
    tapping = true
    defer { tapping = false }
    clear(all: true)
    await withCheckedContinuation { (done: CheckedContinuation<Void, Never>) in
      channel.invokeMethod("act", arguments: ["act": act, "index": index]) { _ in done.resume() }
    }
    // it may know already, but not show it
    if act == TrainingAttributes.Moment.again.act { await Shown.again() }
    os_log("the tap is seen to")
  }

  // MARK: - what the phone says by itself

  /// The signals to come, each to the second, and those that are over taken back. None of them
  /// shows or sounds while the app is seen. Those planned already are left alone: one may be
  /// sounding.
  private func plan() {
    var wanted: [String: UNNotificationRequest] = [:]
    var before = Date().timeIntervalSince1970
    let now = before
    let coming = alarms.prefix(Signals.most)
    for (i, a) in coming.enumerated() {
      guard let ms = a["at"] as? Int, let kind = a["kind"] as? String else { continue }
      let at = Double(ms) / 1000
      // from three seconds before, if nothing else sounds then
      let counts = kind != "mark" && at - before > Signals.count + 0.5
      before = at
      let last = i == coming.count - 1
      let wait = at - now - (loud && counts ? Signals.count : 0)
      // without sound only that it is one's turn again
      if wait < 0.1 || !loud && !last { continue }
      let words = UNMutableNotificationContent()
      words.title = a["title"] as? String ?? ""
      words.body = a["body"] as? String ?? ""
      words.threadIdentifier = "training"
      if loud {
        words.sound = UNNotificationSound(
          named: UNNotificationSoundName(Signals.file(counts ? "count-\(kind)" : kind)))
      }
      let id = "training-\(ms)-\(kind)-\(loud ? "loud" : "quiet")\(last ? "-turn" : "")"
      wanted[id] = UNNotificationRequest(
        identifier: id, content: words,
        trigger: UNTimeIntervalNotificationTrigger(timeInterval: wait, repeats: false))
    }
    let gone = planned.subtracting(wanted.keys)
    let new = wanted.filter { !planned.contains($0.key) }
    planned = Set(wanted.keys)
    let center = UNUserNotificationCenter.current()
    center.removePendingNotificationRequests(withIdentifiers: Array(gone))
    for r in new.values {
      center.add(r) { e in
        if let e { TrainingLog.note("a signal couldn't be planned: \(e.localizedDescription)") }
      }
    }
    if !new.isEmpty || !gone.isEmpty {
      TrainingLog.note("signals planned: \(wanted.count), new \(new.count), gone \(gone.count)")
    }
  }

  /// "It has been a while", once; without a time, not at all.
  private func remind(_ what: [String: Any]) {
    let center = UNUserNotificationCenter.current()
    center.removePendingNotificationRequests(withIdentifiers: ["reminder"])
    center.removeDeliveredNotifications(withIdentifiers: ["reminder"])
    guard let at = what["at"] as? Int else { return }
    let wait = Double(at) / 1000 - Date().timeIntervalSince1970
    if wait < 0.5 { return }
    let words = UNMutableNotificationContent()
    words.title = what["title"] as? String ?? ""
    words.body = what["body"] as? String ?? ""
    words.sound = .default
    center.add(
      UNNotificationRequest(
        identifier: "reminder", content: words,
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

  /// A simulator told to be as when the app sleeps: the locked phone isn't told anything but after
  /// a tap, nor draws it anew by itself, as it does now and then. `-strict YES` (`.github/iphone`).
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
          index: m["index"] as? Int ?? -1,
          other: m["other"] as? String ?? "")
      },
      words: show["words"] as? [String: String] ?? [:],
      lost: show["lost"] as? String ?? "",
      drawn: TrainingAttributes.ContentState.most(island: island, awake: Workout.shared.going)
    ).fitting
  }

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
