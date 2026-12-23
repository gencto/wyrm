import 'dart:async';
import 'dart:convert';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:webview_flutter/webview_flutter.dart';
import 'package:webview_flutter_wkwebview/webview_flutter_wkwebview.dart';

import '../theme/shades.dart';
import 'artifact_frame.dart';

/// The frame is a web view of the computer, not a frame of a browser.
const artifactFrameInBrowser = false;

/// The frame of a computer: a locked web view on macOS; none on Windows and
/// Linux yet, where the artifact's place is a card (ADR 0058 amendment 1).
ArtifactFrame? artifactFrame() =>
    defaultTargetPlatform == .macOS ? WebViewFrame() : null;

/// Shuts [web] off from the network before anything is loaded into it;
/// false: it did not take.
typedef WebViewLock = Future<bool> Function(WebViewController web);

/// `Runner/ArtifactWebViews.swift`, which every engine registers.
const _native = MethodChannel('wyrm.studio/artifact_web_views');

Future<bool> _lockdown(WebViewController web) async => switch (web.platform) {
  final WebKitWebViewController p =>
    await _native.invokeMethod<bool>('lock', p.webViewIdentifier) ?? false,
  _ => false,
};

/// A web view that runs one page and goes nowhere.
///
/// The page is given to it only when `lock` shut it off from the network
/// (macOS 14: Lockdown Mode, a dead proxy, a rule against every address),
/// and when an empty document in the same web view shows that Lockdown Mode
/// took: the page's own policy stops neither WebRTC nor the names looked up
/// for its links (measured 2026-12-23).
///
/// The only navigations are the two this class starts itself. Every other
/// one is refused: a link, a form, a refresh, a download, and a popup, which
/// the plugin loads into this same web view.
class WebViewFrame implements ArtifactFrame {
  WebViewFrame({
    this.lock = _lockdown,
    this.patience = const Duration(seconds: 10),
  });

  final WebViewLock lock;

  /// How long the empty document may take.
  final Duration patience;

  /// Messages a page may leave waiting: one that hangs takes none, and
  /// Studio does not keep them for it.
  static const _mostWaiting = 1000;

  static const _empty = '<!doctype html>';

  final _web = WebViewController(onPermissionRequest: (r) => r.deny());
  final _messages = StreamController<String>();
  final _left = Completer<void>();
  final _covered = ValueNotifier<bool>(false);
  Completer<void>? _finished;

  /// The document given is in the web view, and may be heard.
  var _runs = false;

  /// The next navigation is this class's own.
  var _own = false;
  var _waiting = 0;
  var _gone = false;

  @override
  late final Widget view = ValueListenableBuilder(
    valueListenable: _covered,
    builder: (context, covered, web) => Stack(
      fit: .expand,
      children: [
        web!,
        if (covered) const ColoredBox(color: Shades.nativeCover),
      ],
    ),
    child: WebViewWidget(controller: _web),
  );

  @override
  Future<ArtifactFrameFault?> load(String document) async {
    try {
      if (!await lock(_web)) {
        return .notLocked;
      }
      await _web.setNavigationDelegate(
        NavigationDelegate(
          onNavigationRequest: _navigates,
          onPageFinished: (_) => _finish(),
          onWebResourceError: (e) {
            if (e.errorType == .webContentProcessTerminated) {
              _leave();
            }
          },
        ),
      );
      await _web.setJavaScriptMode(.unrestricted);
      await _show(_empty).timeout(patience);
      final rtc = await _web
          .runJavaScriptReturningResult('typeof RTCPeerConnection')
          .timeout(patience);
      if (rtc != 'undefined') {
        return .notLocked;
      }
      await _web.addJavaScriptChannel(
        'wyrm',
        onMessageReceived: (m) {
          if (_runs && !_gone) {
            _messages.add(m.message);
          }
        },
      );
    } on PlatformException {
      return .notLocked;
    } on MissingPluginException {
      return .notLocked;
    } on TimeoutException {
      return .notLocked;
    }
    if (_gone) {
      return null;
    }
    _runs = true;
    await _show(document);
    return null;
  }

  /// Loads [document] and waits until it is there.
  Future<void> _show(String document) async {
    final finished = _finished = Completer<void>();
    _own = true;
    await _web.loadHtmlString(document);
    await finished.future;
  }

  NavigationDecision _navigates(NavigationRequest r) {
    final own = _own && r.isMainFrame && r.url == 'about:blank';
    _own = false;
    return own ? .navigate : .prevent;
  }

  void _finish() {
    if (_finished case final f? when !f.isCompleted) {
      f.complete();
    } else if (!_gone) {
      // A load nobody here started: every one is refused, so this must not
      // happen; if it does, the page is not in its document any more.
      _leave();
    }
  }

  /// The page is over: an empty document takes its place, so nothing of it
  /// runs until the web view is collected.
  void _end() {
    if (_gone) {
      return;
    }
    _gone = true;
    if (_finished case final f? when !f.isCompleted) {
      f.complete();
    }
    _own = true;
    unawaited(_web.loadHtmlString(_empty).catchError((Object _) {}));
  }

  void _leave() {
    _end();
    if (!_left.isCompleted) {
      _left.complete();
    }
  }

  @override
  void post(String message) {
    if (_gone || !_runs) {
      return;
    }
    if (_waiting >= _mostWaiting) {
      _leave();
      return;
    }
    _waiting++;
    unawaited(
      _web
          .runJavaScript('window.postMessage(${jsonEncode(message)}, "*");')
          // The page threw, or is being taken away.
          .catchError((Object _) {})
          .whenComplete(() => _waiting--),
    );
  }

  @override
  Stream<String> get messages => _messages.stream;

  @override
  Future<void> get left => _left.future;

  @override
  void takesPointer({required bool on}) => _covered.value = !on;

  @override
  void dispose() {
    _end();
    unawaited(_messages.close());
  }
}
