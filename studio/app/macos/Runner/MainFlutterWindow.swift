import Cocoa
import FlutterMacOS
import desktop_multi_window

class MainFlutterWindow: NSWindow {
  override func awakeFromNib() {
    let flutterViewController = FlutterViewController()
    let windowFrame = self.frame
    self.contentViewController = flutterViewController
    self.setFrame(windowFrame, display: true)

    // No title bar of its own (docs/studio.md §7.1): the content runs under
    // a transparent one and the native close, minimize and zoom buttons
    // stay. Set here, before the first frame, so the window never shows a
    // title; `window_manager` asks for the same once Dart runs.
    MainFlutterWindow.frameless(self)

    // Closing the window hides it and keeps it: Studio stays in the Dock and
    // the Dock icon brings this same window and Flutter view back
    // (`AppDelegate.applicationShouldHandleReopen`).
    self.isReleasedWhenClosed = false

    RegisterGeneratedPlugins(registry: flutterViewController)
    ArtifactWebViews.register(flutterViewController)

    // A project's preview window (docs/studio.md §7.9) runs an engine of
    // its own; it gets the same plugins, and the same title bar as this
    // window: transparent, 52 pt high, the buttons on the centre line of
    // the project's header.
    FlutterMultiWindowPlugin.setOnWindowCreatedCallback { controller in
      RegisterGeneratedPlugins(registry: controller)
      ArtifactWebViews.register(controller)
      if let window = controller.view.window {
        MainFlutterWindow.frameless(window)
      }
    }

    super.awakeFromNib()
  }

  /// No title of its own: the content runs under a transparent title bar.
  /// An empty unified toolbar makes that bar 52 pt high, which puts the
  /// three buttons on the centre line of the app's own top bar (52 to 56
  /// high) with no frame arithmetic to redo on every resize. Mouse events
  /// in that region still reach the Flutter view (it is the hit view there
  /// and does not move the window), so the top bar stays clickable and Dart
  /// starts the window drag (`WindowBar`).
  static func frameless(_ window: NSWindow) {
    window.titlebarAppearsTransparent = true
    window.titleVisibility = .hidden
    window.styleMask.insert(.fullSizeContentView)
    let toolbar = NSToolbar(identifier: "main")
    toolbar.showsBaselineSeparator = false
    window.toolbar = toolbar
    if #available(macOS 11.0, *) {
      window.toolbarStyle = .unified
    }
  }
}
