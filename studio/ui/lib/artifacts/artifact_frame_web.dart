import 'dart:async';
import 'dart:js_interop';

import 'package:flutter/widgets.dart';
import 'package:web/web.dart' as web;

import 'artifact_frame.dart';

/// The frame is one of a browser, where code has a way out that nothing
/// closes (in Chrome a page can make the browser look a name up, ADR 0058):
/// it is drawn unless the project's person switched that off.
const artifactFrameInBrowser = true;

/// The frame of a browser: an `iframe` that may run scripts and nothing
/// else.
ArtifactFrame? artifactFrame() => _WebFrame();

/// A page in a sandboxed frame can still send its own frame elsewhere, and
/// no policy of the page forbids that: the policy of the document around
/// it does. The viewer's server sends it as a header; this is the same for
/// a build served by something else. `srcdoc` stays allowed.
var _closed = false;

void _closeFrames() {
  if (_closed) {
    return;
  }
  _closed = true;
  web.document.head?.append(
    web.HTMLMetaElement()
      ..httpEquiv = 'Content-Security-Policy'
      // `viewerCsp` of `business`, without what a `meta` cannot say
      ..content = "frame-src 'none'; webrtc 'block'",
  );
}

class _WebFrame implements ArtifactFrame {
  _WebFrame() {
    _closeFrames();
    _onMessage = _message.toJS;
    web.window.addEventListener('message', _onMessage);
  }

  final _messages = StreamController<String>();
  final _left = Completer<void>();
  final _drawn = Completer<ArtifactFrameFault?>();
  late final JSFunction _onMessage;
  web.HTMLIFrameElement? _iframe;
  String? _document;
  var _loads = 0;
  var _pointer = true;

  @override
  late final Widget view = HtmlElementView.fromTagName(
    tagName: 'iframe',
    onElementCreated: (element) {
      final frame = element as web.HTMLIFrameElement
        ..setAttribute('sandbox', 'allow-scripts')
        ..setAttribute('allow', '')
        ..setAttribute('referrerpolicy', 'no-referrer')
        ..style.border = 'none'
        ..style.width = '100%'
        ..style.height = '100%';
      _iframe = frame;
      frame.addEventListener(
        'load',
        (web.Event _) {
          // The first is the document given; any other is where the page
          // went, or a page that started again without its host.
          if (++_loads > 1) {
            _leave();
          } else if (!_drawn.isCompleted) {
            _drawn.complete(null);
          }
        }.toJS,
      );
      _applyPointer();
      if (_document case final d?) {
        frame.srcdoc = d.toJS;
      }
    },
  );

  void _leave() {
    web.window.removeEventListener('message', _onMessage);
    _iframe?.remove();
    if (!_left.isCompleted) {
      _left.complete();
    }
  }

  void _message(web.MessageEvent event) {
    final frame = _iframe?.contentWindow;
    final data = event.data;
    if (frame != null &&
        event.source.strictEquals(frame).toDart &&
        data.isA<JSString>() &&
        !_messages.isClosed) {
      _messages.add((data! as JSString).toDart);
    }
  }

  void _applyPointer() =>
      _iframe?.style.pointerEvents = _pointer ? 'auto' : 'none';

  @override
  Future<ArtifactFrameFault?> load(String document) {
    _document = document;
    _iframe?.srcdoc = document.toJS;
    return _drawn.future;
  }

  @override
  void post(String message) =>
      _iframe?.contentWindow?.postMessage(message.toJS, '*'.toJS);

  @override
  Stream<String> get messages => _messages.stream;

  @override
  Future<void> get left => _left.future;

  @override
  void takesPointer({required bool on}) {
    _pointer = on;
    _applyPointer();
  }

  @override
  void dispose() {
    web.window.removeEventListener('message', _onMessage);
    _iframe?.remove();
    _iframe = null;
    unawaited(_messages.close());
  }
}
