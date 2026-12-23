import 'package:web/web.dart' as web;

import 'viewer_keep_slot.dart';

/// Where the viewer keeps its session over a reload of the page, and a
/// sign-in over its redirect: the storage of this tab (`sessionStorage`),
/// gone when the tab closes and not shared with another tab or origin. The
/// page's origin serves the viewer alone (Studio's server), so no other
/// script reads it.
String? readViewerKeep(ViewerKeepSlot slot) =>
    web.window.sessionStorage.getItem(slot.key);

/// Keeps [text] in [slot]; null forgets it.
void writeViewerKeep(ViewerKeepSlot slot, String? text) => text == null
    ? web.window.sessionStorage.removeItem(slot.key)
    : web.window.sessionStorage.setItem(slot.key, text);

/// Shows [path] as the page's address, in place of this entry of its
/// history: a one-time code does not stay there.
void showViewerPath(String path) =>
    web.window.history.replaceState(null, '', path);

/// Leaves the page for [url].
void leaveViewerFor(Uri url) => web.window.location.assign('$url');
