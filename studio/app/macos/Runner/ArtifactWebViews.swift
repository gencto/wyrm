import Cocoa
import FlutterMacOS
import Network
import WebKit
import webview_flutter_wkwebview

/// Shuts a web view off from the network before an HTML page of a view is
/// loaded into it (docs/adr/0058, amendment 1). The page's own policy stops
/// neither WebRTC nor a name looked up for a link (`dns-prefetch`,
/// `preconnect`, any click on an `<a>`), and a name can carry a value out.
/// So the web view gets, all three measured with
/// `test_driver/artifacts_app_test.dart`:
///
/// - Lockdown Mode, the only switch for WebRTC (macOS 13);
/// - a proxy nobody answers at: names are the proxy's to look up, so none is
///   asked for, and nothing beyond this computer is reached (macOS 14);
/// - a rule that blocks every address, for this computer's own ports, which
///   a proxy is not asked about.
///
/// What `lock` answers is that the three were set, not that they hold: the
/// values it reads back are of the objects it has just written, and a rule
/// list that was added cannot be asked for. Lockdown Mode is proven
/// afterwards, by the caller, in an empty document of the same web view
/// (`typeof RTCPeerConnection`, `artifact_frame_desktop.dart`). The proxy
/// and the rule have no such probe before the first load: one would have
/// to send a request and see where it goes, and with a lock that did not
/// take that request leaves the computer. They are measured by the run
/// above only.
///
/// Each engine (Studio's window, each preview window) has web views of its
/// own, so each is registered. Studio has no other web views: these share
/// WebKit's default store, and its proxy with it.
enum ArtifactWebViews {
  static func register(_ controller: FlutterViewController) {
    let channel = FlutterMethodChannel(
      name: "wyrm.studio/artifact_web_views",
      binaryMessenger: controller.engine.binaryMessenger)
    channel.setMethodCallHandler { [weak controller] call, result in
      guard call.method == "lock" else {
        result(FlutterMethodNotImplemented)
        return
      }
      // False: the page must not be loaded.
      guard #available(macOS 14.0, *),
        let controller,
        let id = call.arguments as? NSNumber,
        let view = FWFWebViewFlutterWKWebViewExternalAPI.webView(
          forIdentifier: id.int64Value, withPluginRegistry: controller)
      else {
        result(false)
        return
      }
      lock(view) { result($0) }
    }
  }

  @available(macOS 14.0, *)
  private static func lock(_ view: WKWebView, done: @escaping (Bool) -> Void) {
    // `configuration` is a copy; the objects in it are the web view's own.
    let own = view.configuration
    own.defaultWebpagePreferences.isLockdownModeEnabled = true
    own.websiteDataStore.proxyConfigurations = [
      ProxyConfiguration(socksv5Proxy: .hostPort(host: "127.0.0.1", port: 9))
    ]
    // Catches a setter that did nothing (an older system behind the same
    // name); it does not show that the web view obeys.
    guard own.defaultWebpagePreferences.isLockdownModeEnabled,
      own.websiteDataStore.proxyConfigurations.count == 1,
      let rules = WKContentRuleListStore.default()
    else {
      done(false)
      return
    }
    // `data:` and `blob:` have no `//`: they stay in the page.
    rules.compileContentRuleList(
      forIdentifier: "artifact",
      encodedContentRuleList: """
        [{"trigger": {"url-filter": "^[^:]+://.*"}, "action": {"type": "block"}}]
        """
    ) { list, _ in
      guard let list else {
        done(false)
        return
      }
      own.userContentController.add(list)
      done(true)
    }
  }
}
