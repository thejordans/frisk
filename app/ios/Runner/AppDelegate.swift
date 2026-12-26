import AVFoundation
import Flutter
import UIKit
import UniformTypeIdentifiers
import UserNotifications
import os

@main
@objc class AppDelegate: FlutterAppDelegate, FlutterImplicitEngineDelegate {
  override func application(
    _ application: UIApplication,
    didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?
  ) -> Bool {
    return super.application(application, didFinishLaunchingWithOptions: launchOptions)
  }

  func didInitializeImplicitFlutterEngine(_ engineBridge: FlutterImplicitEngineBridge) {
    GeneratedPluginRegistrant.register(with: engineBridge.pluginRegistry)
    OpenedFiles.shared.attach(engineBridge.applicationRegistrar.messenger())
    PickedFolder.shared.attach(engineBridge.applicationRegistrar.messenger())
    Signals.shared.attach(engineBridge.applicationRegistrar.messenger())
  }
}

/// Files opened with Frisk (a recipe someone sent). Each is copied to the app's own
/// temporary folder, since it may only be read now, and Dart (`files/incoming.dart`)
/// is told where.
class OpenedFiles {
  static let shared = OpenedFiles()
  private var channel: FlutterMethodChannel?
  private var listening = false
  /// One that came before Dart listened.
  private var waiting: String?

  func attach(_ messenger: FlutterBinaryMessenger) {
    let channel = FlutterMethodChannel(name: "frisk/files", binaryMessenger: messenger)
    channel.setMethodCallHandler { [weak self] call, result in
      guard let self, call.method == "first" else {
        result(FlutterMethodNotImplemented)
        return
      }
      self.listening = true
      if self.waiting != nil { os_log("opened file handed over at start") }
      result(self.waiting)
      self.waiting = nil
    }
    self.channel = channel
  }

  func open(_ url: URL) {
    guard url.isFileURL else { return }
    let mayRead = url.startAccessingSecurityScopedResource()
    defer { if mayRead { url.stopAccessingSecurityScopedResource() } }
    let copy = FileManager.default.temporaryDirectory
      .appendingPathComponent("opened-\(UUID().uuidString).frisk")
    do {
      try FileManager.default.copyItem(at: url, to: copy)
    } catch {
      NSLog("could not read the opened file: \(error)")
      return
    }
    if listening {
      os_log("opened file handed over")
      channel?.invokeMethod("open", arguments: copy.path)
    } else {
      waiting = copy.path
    }
  }
}

/// A folder picked to sync through. Leave to use it ends with the app; a bookmark gives
/// it again next time. Dart: `sync/folder.dart`.
class PickedFolder: NSObject, UIDocumentPickerDelegate {
  static let shared = PickedFolder()
  private var picked: FlutterResult?

  func attach(_ messenger: FlutterBinaryMessenger) {
    FlutterMethodChannel(name: "frisk/folder", binaryMessenger: messenger)
      .setMethodCallHandler { [weak self] call, result in
        switch call.method {
        case "pick": self?.pick(result)
        case "open": result(self?.open(call.arguments as? String))
        default: result(FlutterMethodNotImplemented)
        }
      }
  }

  private func keep(_ url: URL) -> [String: String]? {
    // held for as long as the app runs
    _ = url.startAccessingSecurityScopedResource()
    guard let mark = try? url.bookmarkData() else { return nil }
    return ["path": url.path, "bookmark": mark.base64EncodedString()]
  }

  /// The folder of a bookmark, with a fresh bookmark if it has gone stale.
  private func open(_ bookmark: String?) -> [String: String]? {
    var stale = false
    guard let bookmark, let data = Data(base64Encoded: bookmark),
      let url = try? URL(resolvingBookmarkData: data, bookmarkDataIsStale: &stale)
    else { return nil }
    if stale { return keep(url) }
    _ = url.startAccessingSecurityScopedResource()
    return ["path": url.path, "bookmark": bookmark]
  }

  private func pick(_ result: @escaping FlutterResult) {
    let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
    guard var top = scenes.flatMap(\.windows).first(where: \.isKeyWindow)?.rootViewController
    else { return result(nil) }
    while let over = top.presentedViewController { top = over }
    picked = result
    let picker = UIDocumentPickerViewController(forOpeningContentTypes: [.folder])
    picker.delegate = self
    top.present(picker, animated: true)
  }

  func documentPicker(_ c: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
    picked?(urls.first.flatMap(keep))
    picked = nil
  }

  func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
    picked?(nil)
    picked = nil
  }
}

/// The sounds of a workout, over whatever music plays, and what the phone says by itself
/// when it is locked or another app shows. Dart: `training/signals.dart`.
class Signals {
  static let shared = Signals()
  /// As many as the core tells beforehand.
  private static let most = 40
  private var player: AVAudioPlayer?

  func attach(_ messenger: FlutterBinaryMessenger) {
    FlutterMethodChannel(name: "frisk/training", binaryMessenger: messenger)
      .setMethodCallHandler { [weak self] call, result in
        switch call.method {
        case "sound": self?.play((call.arguments as? FlutterStandardTypedData)?.data)
        case "allow":
          UNUserNotificationCenter.current()
            .requestAuthorization(options: [.alert, .sound]) { _, _ in }
        case "alarms": self?.plan(call.arguments as? [String: Any] ?? [:])
        case "remind": self?.remind(call.arguments as? [String: Any] ?? [:])
        default: return result(FlutterMethodNotImplemented)
        }
        result(nil)
      }
  }

  private func play(_ wav: Data?) {
    guard let wav else { return }
    // beside the music and not in place of it; also when the phone is on silent
    let session = AVAudioSession.sharedInstance()
    try? session.setCategory(.playback, options: [.mixWithOthers])
    try? session.setActive(true)
    player = try? AVAudioPlayer(data: wav)
    player?.play()
  }

  /// In place of what was planned before. None of it shows while the app does: there the
  /// app says it itself.
  private func plan(_ what: [String: Any]) {
    let center = UNUserNotificationCenter.current()
    let old = (0..<Signals.most).map { "training-\($0)" }
    center.removePendingNotificationRequests(withIdentifiers: old)
    center.removeDeliveredNotifications(withIdentifiers: old)
    let loud = what["sound"] as? Bool ?? true
    for (i, a) in (what["alarms"] as? [[String: Any]] ?? []).prefix(Signals.most).enumerated() {
      say(a, as: "training-\(i)", loud: loud)
    }
  }

  /// "It has been a while", once; without a time, not at all.
  private func remind(_ what: [String: Any]) {
    let center = UNUserNotificationCenter.current()
    center.removePendingNotificationRequests(withIdentifiers: ["reminder"])
    center.removeDeliveredNotifications(withIdentifiers: ["reminder"])
    say(what, as: "reminder", loud: true)
  }

  private func say(_ a: [String: Any], as id: String, loud: Bool) {
    guard let at = a["at"] as? Int else { return }
    let wait = Double(at) / 1000 - Date().timeIntervalSince1970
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
