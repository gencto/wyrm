import 'package:fast_immutable_collections/fast_immutable_collections.dart';

import 'artifact_rules.dart';

// What a person is shown before an HTML page enters a project (ADR 0058,
// amendment 5): the addresses a plain search finds in its text. It is no
// proof: code can put an address together that no search sees, and the
// dialog says so whatever is found here.

/// The addresses found in the HTML pages a person is about to trust.
final class PageAddresses {
  const PageAddresses(this.shown, this.more);

  /// Hosts first, then the other addresses (`mailto:` and such), each once,
  /// as the text has them but for characters nobody sees ([shownPlain]);
  /// at most [limit] of them, each of [length] characters at most.
  final IList<String> shown;

  /// How many more were found.
  final int more;

  static const limit = 12;
  static const length = 80;
}

/// Asks the person whether they trust where the HTML page [file] came
/// from, with the addresses [found] in it; true on a yes.
typedef PageTrustAsk = Future<bool> Function(String file, PageAddresses found);

/// `scheme://host…`, the host taken after it.
final _withScheme = RegExp(
  r'''\b(?:https?|wss?|ftps?|sftp|rtsps?|file|gopher)://([^\s"'<>`\\()\[\]{}|^,;/?#]+)''',
  caseSensitive: false,
);

/// `//host…` where an address may start: after a quote, `=`, `(`, a comma
/// or a space. A host has a dot here, so a comment (`//note`) is none.
final _relative = RegExp(
  r'''(?:^|["'`=(,\s])//((?:[a-z0-9_-]+\.)+[a-z0-9_-]+(?::\d+)?)(?=$|[\s"'`<>()/?#,;\\])''',
  caseSensitive: false,
  multiLine: true,
);

/// A server of WebRTC: `stun:host`, `turn:host`.
final _ice = RegExp(
  r'''\b(?:stuns?|turns?):([a-z0-9.\-_\[\]:]+)''',
  caseSensitive: false,
);

/// Addresses without a host.
final _other = RegExp(
  r'''\b(?:mailto|tel|sms|geo|magnet|intent):[^\s"'<>`\\()]+''',
  caseSensitive: false,
);

/// The addresses a plain search finds in [texts]: in attributes, in CSS
/// `url()` and in the string literals of scripts alike, since it reads the
/// text and not what the text means. `\/` of a script reads as `/`.
PageAddresses addressesIn(Iterable<String> texts) {
  final hosts = <String>{};
  final others = <String>{};
  for (final raw in texts) {
    final text = raw.replaceAll(r'\/', '/');
    for (final found in [_withScheme, _relative, _ice]) {
      for (final m in found.allMatches(text)) {
        // `user:secret@host` names the host after the last `@`
        final host = m[1]!.split('@').last.toLowerCase();
        if (host.isNotEmpty) {
          hosts.add(_cut(host));
        }
      }
    }
    for (final m in _other.allMatches(text)) {
      others.add(_cut(m[0]!));
    }
  }
  final all = [...hosts, ...others];
  return PageAddresses(
    all.take(PageAddresses.limit).toIList(),
    all.length > PageAddresses.limit ? all.length - PageAddresses.limit : 0,
  );
}

String _cut(String address) {
  final seen = shownPlain(address);
  return seen.length > PageAddresses.length
      ? '${seen.substring(0, PageAddresses.length)}…'
      : seen;
}
