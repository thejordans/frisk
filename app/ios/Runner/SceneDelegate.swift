import Flutter
import UIKit

class SceneDelegate: FlutterSceneDelegate {
  // a file that started the app
  override func scene(
    _ scene: UIScene,
    willConnectTo session: UISceneSession,
    options connectionOptions: UIScene.ConnectionOptions
  ) {
    super.scene(scene, willConnectTo: session, options: connectionOptions)
    connectionOptions.urlContexts.forEach { OpenedFiles.shared.open($0.url) }
  }

  // and one opened while it runs
  override func scene(_ scene: UIScene, openURLContexts URLContexts: Set<UIOpenURLContext>) {
    super.scene(scene, openURLContexts: URLContexts)
    URLContexts.forEach { OpenedFiles.shared.open($0.url) }
  }
}
