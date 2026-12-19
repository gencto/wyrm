import 'dart:io';

import 'package:flutter/foundation.dart';

/// The environment variable that names the viewer's web build in place of
/// the one packed in the app (a development run).
const viewerRootVariable = 'WYRM_VIEWER_ROOT';

/// The directory of the viewer's web build this Studio shares (ADR 0057):
/// [viewerRootVariable], else the one `tool/build_viewer.sh` packs beside
/// the program ([packedViewerRoot]). Null when neither holds a viewer (its
/// `index.html`), and on the web.
String? viewerRoot() {
  if (kIsWeb) {
    return null;
  }
  for (final path in [
    Platform.environment[viewerRootVariable],
    packedViewerRoot(Platform.resolvedExecutable, macos: Platform.isMacOS),
  ]) {
    if (path != null && File('$path/index.html').existsSync()) {
      return path;
    }
  }
  return null;
}

/// Where the viewer is packed for the program at [executable]: in a macOS
/// bundle `Contents/Resources/viewer` (the program is in `Contents/MacOS`),
/// elsewhere `data/viewer` beside the program, where Flutter keeps the
/// app's own assets.
String packedViewerRoot(String executable, {required bool macos}) {
  final dir = File(executable).parent;
  return macos
      ? '${dir.parent.path}/Resources/viewer'
      : '${dir.path}/data/viewer';
}
