import 'package:flutter/widgets.dart';

export 'artifact_frame_none.dart'
    if (dart.library.js_interop) 'artifact_frame_web.dart'
    if (dart.library.io) 'artifact_frame_desktop.dart';

/// Why a frame does not draw its page here.
enum ArtifactFrameFault {
  /// This platform has no web view that may hold such a page.
  unavailable,

  /// The web view cannot be locked down (macOS before 14), so the page is
  /// not given to it.
  notLocked,
}

/// Where the HTML page of an artifact runs (docs/adr/0058): a sandboxed
/// `iframe` in a browser, a web view on a computer. The page is hostile
/// code, so a frame keeps these rules on every platform:
///
/// - the document has an origin of its own: no cookies, no storage, no
///   access to what is around it;
/// - it goes nowhere: a navigation, a popup, a form or a download is
///   refused, and when the page did leave its document, [left] says so and
///   nothing it sends is heard any more;
/// - text is the only thing that passes, both ways, and it is given on as
///   it came: the host reads it.
///
/// `artifactFrame()` makes the one of this platform; null where there is
/// none. The document given to [load] has the policy and `wyrm.js` in it
/// already. In a web view the page sends on the JavaScript channel `wyrm`.
abstract interface class ArtifactFrame {
  /// The frame itself. Built once and kept: another widget in its place
  /// would load the page again.
  Widget get view;

  /// Shows [document], once. Null when it is drawn.
  Future<ArtifactFrameFault?> load(String document);

  /// Hands [message] to the page, as a `message` event with this text.
  void post(String message);

  /// The texts the page sends.
  Stream<String> get messages;

  /// The page left its document; it does not run any more.
  Future<void> get left;

  /// Whether the pointer reaches the page: not while something of Studio
  /// lies over it.
  void takesPointer({required bool on});

  /// Takes the page away.
  void dispose();
}
