import 'package:web/web.dart' as web;

/// The key of the viewer's session in the tab's storage.
const _key = 'wyrm.viewer.session';

/// Where the viewer keeps its session over a reload of the page: the
/// storage of this tab (`sessionStorage`), gone when the tab closes and
/// not shared with another tab or origin. The page's origin serves the
/// viewer alone (Studio's server), so no other script reads it.
String? readViewerKeep() => web.window.sessionStorage.getItem(_key);

/// Keeps [text]; null forgets it.
void writeViewerKeep(String? text) => text == null
    ? web.window.sessionStorage.removeItem(_key)
    : web.window.sessionStorage.setItem(_key, text);
