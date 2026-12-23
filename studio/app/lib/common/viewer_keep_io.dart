import 'viewer_keep_slot.dart';

/// Where the viewer keeps its session and a sign-in in flight. Off the web
/// there is no page: the texts live as long as the program.
final _kept = <ViewerKeepSlot, String>{};

/// The text kept in [slot], or null.
String? readViewerKeep(ViewerKeepSlot slot) => _kept[slot];

/// Keeps [text] in [slot]; null forgets it.
void writeViewerKeep(ViewerKeepSlot slot, String? text) =>
    text == null ? _kept.remove(slot) : _kept[slot] = text;

/// Shows [path] as the page's address. Off the web there is no address bar.
void showViewerPath(String path) {}

/// Leaves the page for [url]. Off the web there is no page to leave.
void leaveViewerFor(Uri url) {}
