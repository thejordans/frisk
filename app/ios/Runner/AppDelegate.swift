import os
import Flutter
import UIKit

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
