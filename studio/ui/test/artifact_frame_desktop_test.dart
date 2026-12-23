import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:ui/artifacts/artifact_frame.dart';
import 'package:ui/artifacts/artifact_frame_desktop.dart' as desktop;
import 'package:ui/artifacts/artifact_frame_desktop.dart' show WebViewFrame;
import 'package:webview_flutter_platform_interface/webview_flutter_platform_interface.dart';

const _page = '<!doctype html><p>the page</p>';
const _empty = '<!doctype html>';

/// A web view that writes down what it is told, and asks before it loads,
/// as WebKit does.
class _Web extends PlatformWebViewController {
  _Web(super.params) : super.implementation();

  final shown = <String>[];
  final ran = <String>[];
  late _Navigation navigation;
  JavaScriptChannelParams? channel;
  var rtc = true;

  /// Loads finish, and scripts end.
  var answers = true;

  Future<NavigationDecision> goes(String url, {bool main = true}) async =>
      await navigation.asks(NavigationRequest(url: url, isMainFrame: main));

  @override
  Future<void> loadHtmlString(String html, {String? baseUrl}) async {
    if (await goes('about:blank') == NavigationDecision.navigate) {
      shown.add(html);
      if (answers) {
        navigation.finished('about:blank');
      }
    }
  }

  @override
  Future<void> setPlatformNavigationDelegate(
    PlatformNavigationDelegate handler,
  ) async => navigation = handler as _Navigation;

  @override
  Future<Object> runJavaScriptReturningResult(String javaScript) async =>
      rtc ? 'undefined' : 'function';

  @override
  Future<void> runJavaScript(String javaScript) {
    ran.add(javaScript);
    return answers ? Future.value() : Completer<void>().future;
  }

  @override
  Future<void> addJavaScriptChannel(JavaScriptChannelParams params) async =>
      channel = params;

  @override
  Future<void> setJavaScriptMode(JavaScriptMode mode) async {}

  @override
  Future<void> setOnPlatformPermissionRequest(
    void Function(PlatformWebViewPermissionRequest request) onRequest,
  ) async {}
}

class _Navigation extends PlatformNavigationDelegate {
  _Navigation(super.params) : super.implementation();

  late NavigationRequestCallback asks;
  late PageEventCallback finished;
  late WebResourceErrorCallback failed;

  @override
  Future<void> setOnNavigationRequest(NavigationRequestCallback f) async =>
      asks = f;

  @override
  Future<void> setOnPageFinished(PageEventCallback f) async => finished = f;

  @override
  Future<void> setOnWebResourceError(WebResourceErrorCallback f) async =>
      failed = f;
}

class _View extends PlatformWebViewWidget {
  _View(super.params) : super.implementation();

  @override
  Widget build(BuildContext context) => const SizedBox.expand();
}

class _Platform extends WebViewPlatform {
  late _Web web;

  @override
  PlatformWebViewController createPlatformWebViewController(
    PlatformWebViewControllerCreationParams params,
  ) => web = _Web(params);

  @override
  PlatformNavigationDelegate createPlatformNavigationDelegate(
    PlatformNavigationDelegateCreationParams params,
  ) => _Navigation(params);

  @override
  PlatformWebViewWidget createPlatformWebViewWidget(
    PlatformWebViewWidgetCreationParams params,
  ) => _View(params);
}

void main() {
  late _Platform platform;

  setUp(() => WebViewPlatform.instance = platform = _Platform());

  WebViewFrame frame({Future<bool> Function()? lock}) => WebViewFrame(
    lock: (_) => lock?.call() ?? Future.value(true),
    patience: const Duration(milliseconds: 50),
  );

  test('a locked web view is given the page after an empty one', () async {
    final f = frame();
    expect(await f.load(_page), isNull);
    expect(platform.web.shown, [_empty, _page]);
  });

  test('a web view that cannot be locked is given nothing', () async {
    for (final lock in <Future<bool> Function()>[
      () async => false,
      () async => throw PlatformException(code: 'x'),
      () async => throw MissingPluginException(),
    ]) {
      final f = frame(lock: lock);
      expect(await f.load(_page), ArtifactFrameFault.notLocked);
      expect(platform.web.shown, isEmpty);
    }
  });

  test('a lock that did not take keeps the page out', () async {
    final f = frame();
    platform.web.rtc = false;
    expect(await f.load(_page), ArtifactFrameFault.notLocked);
    expect(platform.web.shown, [_empty]);
    expect(platform.web.channel, isNull);
  });

  test('a web view that does not answer keeps the page out', () async {
    final f = frame();
    platform.web.answers = false;
    expect(await f.load(_page), ArtifactFrameFault.notLocked);
    expect(platform.web.shown, [_empty]);
  });

  test('the page goes nowhere, not even to an empty one', () async {
    await frame().load(_page);
    for (final url in [
      'https://example.com/',
      'http://127.0.0.1/',
      'about:blank',
      'mailto:a@example.com',
      'data:text/html,x',
      'blob:null/1',
    ]) {
      for (final main in [true, false]) {
        expect(
          await platform.web.goes(url, main: main),
          NavigationDecision.prevent,
          reason: url,
        );
      }
    }
  });

  test('messages pass both ways while the page is there', () async {
    final f = frame()..post('too early');
    await f.load(_page);
    final heard = <String>[];
    f.messages.listen(heard.add);
    platform.web.channel!.onMessageReceived(
      const JavaScriptMessage(message: 'hello'),
    );
    f.post('a "quote"</script>');
    await pumpEventQueue();
    expect(heard, ['hello']);
    expect(platform.web.ran, [
      r'window.postMessage("a \"quote\"</script>", "*");',
    ]);
  });

  test('a frame let go is emptied, and neither hears nor says', () async {
    final f = frame();
    await f.load(_page);
    final heard = <String>[];
    f.messages.listen(heard.add);
    f.dispose();
    await pumpEventQueue();
    platform.web.channel!.onMessageReceived(
      const JavaScriptMessage(message: 'late'),
    );
    f.post('late');
    await pumpEventQueue();
    expect(platform.web.shown, [_empty, _page, _empty]);
    expect(heard, isEmpty);
    expect(platform.web.ran, isEmpty);
  });

  test('a page whose process ended has left', () async {
    final f = frame();
    await f.load(_page);
    platform.web.navigation.failed(
      const _Ended(),
    );
    await expectLater(f.left, completes);
  });

  test('a page that another load replaced has left', () async {
    final f = frame();
    await f.load(_page);
    platform.web.navigation.finished('https://example.com/');
    await expectLater(f.left, completes);
    expect(platform.web.shown, [_empty, _page, _empty]);
  });

  test('a page that takes no messages has left', () async {
    final f = frame();
    await f.load(_page);
    platform.web.answers = false;
    for (var i = 0; i <= 1000; i++) {
      f.post('$i');
    }
    await expectLater(f.left, completes);
    expect(platform.web.ran, hasLength(1000));
  });

  testWidgets('a page under a dialog is painted over', (tester) async {
    final f = frame();
    await tester.pumpWidget(
      Directionality(textDirection: TextDirection.ltr, child: f.view),
    );
    final cover = find.descendant(
      of: find.byWidget(f.view),
      matching: find.byType(ColoredBox),
    );
    expect(cover, findsNothing);
    f.takesPointer(on: false);
    await tester.pump();
    expect(cover, findsOneWidget);
    f.takesPointer(on: true);
    await tester.pump();
    expect(cover, findsNothing);
  });

  test('only macOS has a frame', () {
    for (final p in TargetPlatform.values) {
      debugDefaultTargetPlatformOverride = p;
      expect(
        desktop.artifactFrame(),
        p == TargetPlatform.macOS ? isNotNull : isNull,
        reason: p.name,
      );
    }
    debugDefaultTargetPlatformOverride = null;
  });
}

class _Ended extends WebResourceError {
  const _Ended()
    : super(
        errorCode: 2,
        description: 'ended',
        errorType: WebResourceErrorType.webContentProcessTerminated,
      );
}
