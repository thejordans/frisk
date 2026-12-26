import Cocoa
import FlutterMacOS

class MainFlutterWindow: NSWindow {
  override func awakeFromNib() {
    let flutterViewController = FlutterViewController()
    let windowFrame = self.frame
    self.contentViewController = flutterViewController
    self.setFrame(windowFrame, display: true)

    RegisterGeneratedPlugins(registry: flutterViewController)
    OpenedFiles.shared.attach(flutterViewController.engine.binaryMessenger)
    PickedFolder.shared.attach(flutterViewController.engine.binaryMessenger)
    Signals.shared.attach(flutterViewController.engine.binaryMessenger)

    super.awakeFromNib()
  }
}
