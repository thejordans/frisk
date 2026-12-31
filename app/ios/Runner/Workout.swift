import Foundation
import HealthKit
import UIKit
import os

/// iOS's own mode for a workout (HealthKit, iOS 26): while one goes on the app is kept going when
/// the phone is locked, without playing anything, and may tell the locked phone how it stands.
/// Nothing is collected and nothing is written to Health.
///
/// It can be missing: an older iOS, an app signed without the right to Health, or one who said no.
/// Then `Signals` keeps the app going with silence.
@available(iOS 17.0, *)
@MainActor
final class Workout: NSObject {
  static let shared = Workout()
  private override init() {}

  /// Called when it begins or ends to go on, whoever ended it.
  var changed: (() -> Void)?
  private(set) var going = false
  private let store = HKHealthStore()
  private var session: HKWorkoutSession?
  private var idle: Task<Void, Never>?
  /// The workout it is for.
  private var started: Date?
  /// One it couldn't begin for: not again for the same.
  private var refused: Date?
  /// Sees that the app does go on.
  private var beat: Timer?
  private var beaten = Date()
  /// iOS put the app to sleep all the same: then it isn't used any more on this phone.
  private static let slept = "workout-mode-slept"

  /// So long with nothing counting, and it is let go: one has forgotten it.
  private static let patience = Duration.seconds(45 * 60)

  private var may: Bool {
    HKHealthStore.isHealthDataAvailable() && !UserDefaults.standard.bool(forKey: Workout.slept)
      && store.authorizationStatus(for: HKObjectType.workoutType()) == .sharingAuthorized
  }

  /// Asks for leave, the first time.
  func allow() async {
    #if targetEnvironment(simulator)
      // only for the test that is about it: the question lies over the app
      guard UserDefaults.standard.bool(forKey: "health") else { return }
    #endif
    guard #available(iOS 26.0, *), HKHealthStore.isHealthDataAvailable(),
      store.authorizationStatus(for: HKObjectType.workoutType()) == .notDetermined
    else { return }
    do {
      try await store.requestAuthorization(toShare: [HKObjectType.workoutType()], read: [])
      TrainingLog.note("health: \(may ? "yes" : "no")")
    } catch {
      TrainingLog.note("health: \(error.localizedDescription)")
    }
  }

  /// A workout goes on, for as long as it isn't `end`ed. It can only begin while the app is seen.
  func begin(_ started: Date, counting: Bool) {
    idle?.cancel()
    if !counting {
      idle = Task { [weak self] in
        try? await Task.sleep(for: Workout.patience)
        if !Task.isCancelled { self?.end() }
      }
    }
    guard session == nil, refused != started, #available(iOS 26.0, *), may,
      UIApplication.shared.applicationState != .background
    else { return }
    let kind = HKWorkoutConfiguration()
    kind.activityType = .functionalStrengthTraining
    kind.locationType = .indoor
    do {
      let new = try HKWorkoutSession(healthStore: store, configuration: kind)
      new.delegate = self
      session = new
      self.started = started
      new.startActivity(with: Date())
    } catch {
      refused = started
      TrainingLog.note("workout mode couldn't begin: \(error.localizedDescription)")
    }
  }

  func end() {
    idle?.cancel()
    guard let old = session else { return }
    session = nil
    old.delegate = nil
    old.end()
    set(false, "ended")
  }

  /// One left behind by an app that was closed.
  func tidy() async {
    guard #available(iOS 26.0, *), may,
      let old = try? await store.recoverActiveWorkoutSession(), session == nil
    else { return }
    old.end()
    TrainingLog.note("workout mode: one left behind was ended")
  }

  private func set(_ on: Bool, _ why: String) {
    TrainingLog.note("workout mode: \(why)")
    if going == on { return }
    going = on
    beat?.invalidate()
    beaten = Date()
    beat =
      on
      ? Timer.scheduledTimer(withTimeInterval: 2, repeats: true) { _ in
        Task { @MainActor in Workout.shared.look() }
      } : nil
    changed?()
  }

  private func look() {
    let gone = Date().timeIntervalSince(beaten)
    beaten = Date()
    if !going || gone < 10 { return }
    UserDefaults.standard.set(true, forKey: Workout.slept)
    refused = started
    TrainingLog.note("the app slept for \(Int(gone)) s in workout mode: not used any more")
    end()
  }
}

@available(iOS 17.0, *)
extension Workout: HKWorkoutSessionDelegate {
  nonisolated func workoutSession(
    _ workoutSession: HKWorkoutSession, didChangeTo toState: HKWorkoutSessionState,
    from fromState: HKWorkoutSessionState, date: Date
  ) {
    Task { @MainActor in
      guard workoutSession === self.session else { return }
      self.set(toState == .running, "state \(toState.rawValue)")
      if toState == .ended || toState == .stopped { self.session = nil }
    }
  }

  nonisolated func workoutSession(
    _ workoutSession: HKWorkoutSession, didFailWithError error: Error
  ) {
    Task { @MainActor in
      guard workoutSession === self.session else { return }
      self.session = nil
      self.set(false, "failed: \(error.localizedDescription)")
    }
  }
}

/// What happened while the phone was locked, for the one who builds the app: only times and what the
/// app did, nothing of what was trained. A file in Files, under On My iPhone, Frisk.
enum TrainingLog {
  private static let line = DispatchQueue(label: "training-log")
  private static let most = 200_000

  static func note(_ text: String) {
    os_log("training: %{public}@", text)
    let now = Date()
    line.async {
      guard
        let folder = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask).first
      else { return }
      let file = folder.appendingPathComponent("training-log.txt")
      let clock = DateFormatter()
      clock.locale = Locale(identifier: "en_US_POSIX")
      clock.dateFormat = "yyyy-MM-dd HH:mm:ss.SSS"
      var all = (try? String(contentsOf: file, encoding: .utf8)) ?? ""
      all += "\(clock.string(from: now)) \(text)\n"
      if all.utf8.count > most { all = String(all.suffix(most / 2)) }
      try? all.write(to: file, atomically: true, encoding: .utf8)
    }
  }
}
