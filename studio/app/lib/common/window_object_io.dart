import 'package:nativeapi/nativeapi.dart' show Window;

/// The address of the `NSWindow`, `HWND` or `GtkWindow` behind [window].
int? windowObject(Window window) => window.nativeObject.address;
