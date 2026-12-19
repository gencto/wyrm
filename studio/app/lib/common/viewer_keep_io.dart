/// Where the viewer keeps its session over a reload of the page. Off the
/// web there is no page: the text lives as long as the program.
String? _kept;

/// The text kept, or null.
String? readViewerKeep() => _kept;

/// Keeps [text]; null forgets it.
void writeViewerKeep(String? text) => _kept = text;

/// Takes the fragment out of the address the browser shows. Off the web
/// there is no address bar.
void dropViewerFragment() {}
