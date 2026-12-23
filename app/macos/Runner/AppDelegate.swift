import os
import Cocoa
import FlutterMacOS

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
