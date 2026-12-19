import 'dart:convert';
import 'dart:io';

import 'viewer_tls.dart' show ownerOnly;

/// The page Studio opens for *Open in browser* in place of the link
/// itself (ADR 0057, amendment of 2026-12-14). The system starts a
/// browser with the address as an argument of its process, and other
/// users of the computer can read those; so the argument is the path of
/// a file only its owner reads, and the file sends the browser on to
/// [link] with the one-time code.
///
/// The file is `open.html` in a new directory of [parent] (the system's
/// temporary directory) that is the owner's alone; [dropHandoffPage]
/// removes it. Throws when the file cannot be made private.
File writeHandoffPage(Uri link, {Directory? parent}) {
  final dir = (parent ?? Directory.systemTemp).createTempSync('wyrm-open-');
  try {
    final page = File('${dir.path}/open.html')..writeAsStringSync('');
    if (!Platform.isWindows) {
      final done = Process.runSync('chmod', ['600', page.path]);
      if (done.exitCode != 0 || !ownerOnly(page)) {
        throw FileSystemException('the page is not private', page.path);
      }
    }
    // The link as a JSON string is a script string too, but for `<`,
    // which would end the script element.
    final target = jsonEncode('$link').replaceAll('<', r'\u003c');
    page.writeAsStringSync(
      '<!doctype html>\n<meta charset="utf-8">\n'
      '<meta name="referrer" content="no-referrer">\n'
      '<title>WYRM</title>\n'
      '<script>location.replace($target);</script>\n',
      flush: true,
    );
    return page;
  } on Object {
    dir.deleteSync(recursive: true);
    rethrow;
  }
}

/// Removes [page] of [writeHandoffPage] and its directory.
void dropHandoffPage(File page) {
  try {
    page.parent.deleteSync(recursive: true);
  } on FileSystemException {
    // already gone
  }
}
