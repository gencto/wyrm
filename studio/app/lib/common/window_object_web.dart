import 'package:nativeapi/nativeapi.dart' show Window;

/// The web has no native window object behind [window].
int? windowObject(Window window) => null;
