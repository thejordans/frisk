import AVFoundation
import Cocoa
import FlutterMacOS
import os

@main
class AppDelegate: FlutterAppDelegate {
  override func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
    return true
  }

  override func application(_ application: NSApplication, open urls: [URL]) {
    urls.forEach { OpenedFiles.shared.open($0) }
  }

  override func applicationSupportsSecureRestorableState(_ app: NSApplication) -> Bool {
    return true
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
class PickedFolder: NSObject {
  static let shared = PickedFolder()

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
    guard let mark = try? url.bookmarkData(options: .withSecurityScope) else { return nil }
    return ["path": url.path, "bookmark": mark.base64EncodedString()]
  }

  /// The folder of a bookmark, with a fresh bookmark if it has gone stale.
  private func open(_ bookmark: String?) -> [String: String]? {
    var stale = false
    guard let bookmark, let data = Data(base64Encoded: bookmark),
      let url = try? URL(resolvingBookmarkData: data, options: .withSecurityScope, bookmarkDataIsStale: &stale)
    else { return nil }
    if stale { return keep(url) }
    _ = url.startAccessingSecurityScopedResource()
    return ["path": url.path, "bookmark": bookmark]
  }

  private func pick(_ result: @escaping FlutterResult) {
    let panel = NSOpenPanel()
    panel.canChooseFiles = false
    panel.canChooseDirectories = true
    panel.canCreateDirectories = true
    panel.begin { [weak self] answer in
      result(answer == .OK ? panel.url.flatMap { self?.keep($0) } : nil)
    }
  }
}

/// The sounds of a workout, over whatever music plays. Dart: `training/signals.dart`.
class Signals {
  static let shared = Signals()
  private var player: AVAudioPlayer?

  func attach(_ messenger: FlutterBinaryMessenger) {
    FlutterMethodChannel(name: "frisk/training", binaryMessenger: messenger)
      .setMethodCallHandler { [weak self] call, result in
        switch call.method {
        case "sound": self?.play((call.arguments as? FlutterStandardTypedData)?.data)
        default: return result(FlutterMethodNotImplemented)
        }
        result(nil)
      }
  }

  private func play(_ wav: Data?) {
    guard let wav else { return }
    player = try? AVAudioPlayer(data: wav)
    player?.play()
  }
}
