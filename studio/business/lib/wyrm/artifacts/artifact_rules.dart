import 'package:models/view_artifact.dart';

// What an artifact (ADR 0058) may name. Its page is code nobody checked, so
// a key it sends is taken only in its one plain spelling, and only inside
// the patterns the project declares for it.

/// The bounds of one artifact. They hold against a page that means harm;
/// a page that shows a screen stays far below them.
abstract final class ArtifactLimits {
  /// The largest file, in bytes.
  static const int fileBytes = 1024 * 1024;

  /// The largest file set of one project, in bytes: every edit of the
  /// builder stores the project whole.
  static const int projectBytes = 8 * 1024 * 1024;

  /// The longest message a page may send, in characters.
  static const int messageLength = 64 * 1024;

  /// Messages at once, and per second after that. A page past it is
  /// stopped.
  static const burst = 200;
  static const perSecond = 100;

  /// The keys followed at once, and the nodes listed at once.
  static const keys = 500;
  static const lists = 20;

  /// The keys a page may ask to follow and the nodes it may ask to list,
  /// at once and per second after that: each is a subscription and a read
  /// with the person's session, whatever one message holds. A request past
  /// it is refused (`busy`) and does nothing.
  static const asked = 1000;
  static const askedPerSecond = 50;

  /// The `~meta` reads of one page that run at once, and how long one may
  /// take before its place is given to the next.
  static const metas = 8;
  static const metaWait = Duration(seconds: 10);

  /// The children of one node a page is told.
  static const children = 1000;

  /// The history reads and queries that run at once.
  static const reads = 8;

  /// The rows of one answer.
  static const rows = 5000;

  /// The longest value or arguments of a write, as JSON: the person is
  /// shown all of it.
  static const written = 1024;

  /// After so many refusals in a row the page may not ask again.
  static const declines = 3;

  /// The patterns of one list; the length and the segments of a key or a
  /// pattern, and the `**` in one: what a match may cost.
  static const patterns = 256;

  /// Pages that run at once in one window.
  static const frames = 6;
  static const keyLength = 512;
  static const segments = 32;
  static const doubleWildcards = 2;
}

/// Characters that change how a text is read without being seen: in a key
/// or a title they would show the person another text than the one
/// written. Controls and the soft hyphen; every space but the plain one
/// (the no-break, the typographic and the ideographic ones: a key has
/// none, and in a title they pass for another); zero-width and
/// bidirectional marks, line separators and invisible operators; blanks
/// that are letters to Unicode (the Hangul fillers, the braille blank, the
/// Khmer inherent vowels); joiners and variation selectors but U+FE0F,
/// which makes a sign an emoji and is part of what is seen; interlinear
/// and musical format marks; and the tag characters U+E0000–U+E007F,
/// which spell a second text nobody sees.
final _unseen = RegExp(
  r'[\u0000-\u001f\u007f-\u00a0\u00ad\u034f\u061c\u115f\u1160\u17b4\u17b5'
  r'\u180b-\u180f\u2000-\u200f\u2028-\u202f\u205f-\u206f\u2800\u3000\u3164'
  r'\ufe00-\ufe0e\ufeff\uffa0\ufff9-\ufffb'
  r'\u{1d173}-\u{1d17a}\u{e0000}-\u{e007f}\u{e0100}-\u{e01ef}]',
  unicode: true,
);

/// The name a project gives an HTML file (ADR 0058 amendment 2).
final _fileName = RegExp(r'^[A-Za-z0-9_-]{1,59}\.html$');

/// [name] is a file of a project that holds HTML.
bool isArtifactFile(String name) => _fileName.hasMatch(name);

/// Whether [text] has a character a person cannot see.
bool hasUnseen(String text) => _unseen.hasMatch(text);

/// [text] with every such character written as its code (`\u00a0`,
/// `\u{e0041}` beyond the basic plane).
String shownPlain(String text) => text.replaceAllMapped(_unseen, (m) {
  final code = m[0]!.runes.first;
  final hex = code.toRadixString(16);
  return code > 0xffff ? '\\u{$hex}' : '\\u${hex.padLeft(4, '0')}';
});

/// What a key expression, a selector or a page's parameter (`{name}`) gives
/// a meaning to.
final _special = RegExp(r'[*$?#/\\{}]');

/// One segment of a key, plain: no wildcard, no `~`/`@` name, no step up.
bool isPlainSegment(String s) =>
    s.isNotEmpty &&
    s != '.' &&
    s != '..' &&
    !s.startsWith('~') &&
    !s.startsWith('@') &&
    !s.contains(_special) &&
    !hasUnseen(s);

/// A node an artifact may name: `wy/<site>/<section>…`, every segment
/// plain.
bool isArtifactKey(String key) {
  if (key.length > ArtifactLimits.keyLength) {
    return false;
  }
  final parts = key.split('/');
  return parts.length >= 3 &&
      parts.length <= ArtifactLimits.segments &&
      parts.first == 'wy' &&
      parts.every(isPlainSegment);
}

/// The segment before the name of an action in a pattern of `writes`.
const _act = '~act';

/// Why [pattern] is not one a project may declare; null when it is. In
/// [writes] it may end in `~act/<action>`: that action only.
String? artifactPatternFault(String pattern, {bool writes = false}) {
  if (pattern.length > ArtifactLimits.keyLength) {
    return 'it is longer than ${ArtifactLimits.keyLength} characters';
  }
  var parts = pattern.split('/');
  if (writes && parts.length > 2 && parts[parts.length - 2] == _act) {
    if (!isPlainSegment(parts.last)) {
      return 'it names no action after `$_act`';
    }
    parts = parts.sublist(0, parts.length - 2);
  }
  if (parts.length < 3 || parts.first != 'wy') {
    return 'it does not start with `wy/<site>/<section>`';
  }
  if (parts.length > ArtifactLimits.segments) {
    return 'it has more than ${ArtifactLimits.segments} segments';
  }
  for (final s in parts) {
    if (s != '*' && s != '**' && !isPlainSegment(s)) {
      return 'the segment `${shownPlain(s)}` is not a name, `*` or `**`';
    }
  }
  if (parts.where((s) => s == '**').length > ArtifactLimits.doubleWildcards) {
    return 'it has more than ${ArtifactLimits.doubleWildcards} `**`';
  }
  return null;
}

/// The name of a stored query an artifact asks for: `dql:<name>`.
String? artifactQueryName(String query) => switch (query.split(':')) {
  ['dql', final name] when isPlainSegment(name) => name,
  _ => null,
};

/// The site's DQL link, which answers the stored query [name].
String dqlQueryKey(String site, String name) => 'wy/$site/downstream/dql/$name';

/// The patterns of [declared] that read as patterns, at most
/// [ArtifactLimits.patterns] of them; the rest allow nothing.
Iterable<String> _usable(Iterable<String> declared, {bool writes = false}) =>
    declared
        .take(ArtifactLimits.patterns)
        .where((p) => artifactPatternFault(p, writes: writes) == null);

/// Whether a key [pattern] matches is at [key] or below it.
bool leadsTo(String pattern, String key) =>
    _leads(pattern.split('/'), key.split('/'));

bool _leads(List<String> p, List<String> k) {
  for (var i = 0; i < k.length; i++) {
    if (i == p.length) {
      return false;
    }
    if (p[i] == '**') {
      return true;
    }
    if (p[i] != '*' && p[i] != k[i]) {
      return false;
    }
  }
  return true;
}

/// The action the pattern [p] of `writes` ends in (`~act/<action>`); null:
/// it names nodes.
String? _actionOf(String p) => switch (p.split('/')) {
  [..., _act, final action] => action,
  _ => null,
};

/// The nodes the pattern [p] names, without its action.
String _nodeOf(String p) => switch (p.split('/')) {
  [...final node, _act, _] => node.join('/'),
  _ => p,
};

/// The segments of [key] when it is a node an artifact may name
/// ([isArtifactKey]); null when it is none.
List<String>? _keyParts(String key) {
  if (key.length > ArtifactLimits.keyLength) {
    return null;
  }
  final parts = key.split('/');
  return parts.length >= 3 &&
          parts.length <= ArtifactLimits.segments &&
          parts.first == 'wy' &&
          parts.every(isPlainSegment)
      ? parts
      : null;
}

/// A pattern of `writes`, read: the nodes it names, and the one action it
/// allows (null: to set them and to run any action of them).
final class _Write {
  _Write(String pattern)
    : node = _nodeOf(pattern).split('/'),
      action = _actionOf(pattern);

  final List<String> node;
  final String? action;
}

/// What the declaration of an artifact lets it do, with its patterns read
/// once. A host keeps one: a page names keys by the hundred in a message,
/// and reading up to [ArtifactLimits.patterns] patterns again for each key
/// is work the page would choose the amount of.
final class ArtifactGate {
  ArtifactGate(ViewArtifact a)
    : _reads = [for (final p in _usable(a.reads)) p.split('/')],
      _writes = [for (final p in _usable(a.writes, writes: true)) _Write(p)],
      _queries = a.queries.toSet();

  final List<List<String>> _reads;
  final List<_Write> _writes;
  final Set<String> _queries;

  /// It may read the value of [key] and its history.
  bool mayRead(String key) => switch (_keyParts(key)) {
    null => false,
    final k => _reads.any((p) => _matches(p, k)),
  };

  /// It may be told that [key] is there: it may read it or something
  /// below it.
  bool maySee(String key) => switch (_keyParts(key)) {
    null => false,
    final k => _reads.any((p) => _leads(p, k)),
  };

  /// It may set [key].
  bool maySet(String key) => switch (_keyParts(key)) {
    null => false,
    final k => _writes.any((w) => w.action == null && _matches(w.node, k)),
  };

  /// It may run [action] of [key].
  bool mayInvoke(String key, String action) => switch (_keyParts(key)) {
    final k? when isPlainSegment(action) => _writes.any(
      (w) => (w.action == null || w.action == action) && _matches(w.node, k),
    ),
    _ => false,
  };

  /// It may read the stored query [query] (`dql:<name>`).
  bool mayQuery(String query) =>
      artifactQueryName(query) != null && _queries.contains(query);
}

/// What the declaration of an artifact lets it do, asked once; a host asks
/// its [ArtifactGate].
extension ArtifactAllows on ViewArtifact {
  /// It may read the value of [key] and its history.
  bool mayRead(String key) => ArtifactGate(this).mayRead(key);

  /// It may be told that [key] is there: it may read it or something
  /// below it.
  bool maySee(String key) => ArtifactGate(this).maySee(key);

  /// It may set [key].
  bool maySet(String key) => ArtifactGate(this).maySet(key);

  /// It may run [action] of [key].
  bool mayInvoke(String key, String action) =>
      ArtifactGate(this).mayInvoke(key, action);

  /// It may read the stored query [query] (`dql:<name>`).
  bool mayQuery(String query) => ArtifactGate(this).mayQuery(query);
}

/// The nodes the pattern [p] of a declaration names, for the viewer's own
/// rights on them.
String nodesOf(String p) => _nodeOf(p);

/// The one action the pattern [p] of `writes` names; null: it names nodes,
/// to set and to run any action of.
String? actionOf(String p) => _actionOf(p);

/// [pattern] as a node a session for one project takes (ADR 0078): what is
/// before its first wildcard, and everything below when it has one.
String widenedPattern(String pattern) {
  final node = _nodeOf(pattern).split('/');
  final wild = node.indexWhere((s) => s.contains('*'));
  return wild < 0 ? node.join('/') : '${node.sublist(0, wild).join('/')}/**';
}

/// The segments a pattern must spell before its first wildcard to go into a
/// session for one project: `wy/<site>/<section>/<name>`.
const _cutDepth = 4;

/// Why the pattern [pattern] of a declaration goes into no session for one
/// project (ADR 0078); null when it does. Such a session takes nodes and
/// trees, so a pattern is widened to what is before its first wildcard
/// ([widenedPattern]): with a wildcard for the site, the section or the
/// name below it that would be every site, a whole site or a whole
/// section, and the session would bound nothing.
String? artifactCutFault(String pattern) {
  final node = _nodeOf(pattern).split('/');
  final wild = node.indexWhere((s) => s.contains('*'));
  return wild >= 0 && wild < _cutDepth
      ? 'it has a wildcard before `wy/<site>/<section>/<name>`'
      : null;
}

/// [key] matches [pattern] of a declaration, as `keyMatches` reads one, but
/// a wildcard never stands for a segment that begins with `~` or `@` (an
/// action, a value, a verbatim chunk): the pattern has to spell that one.
bool artifactMatches(String pattern, String key) {
  if (!pattern.contains('*')) {
    return pattern == key;
  }
  return _matches(pattern.split('/'), key.split('/'));
}

/// The same, of a pattern and a key in segments.
bool _matches(List<String> p, List<String> k) {
  bool plain(int j) => !k[j].startsWith('~') && !k[j].startsWith('@');
  bool at(int i, int j) {
    if (i == p.length) {
      return j == k.length;
    }
    if (p[i] == '**') {
      for (var n = j; ; n++) {
        if (at(i + 1, n)) {
          return true;
        }
        if (n == k.length || !plain(n)) {
          return false;
        }
      }
    }
    if (j == k.length) {
      return false;
    }
    return (p[i] == '*' ? plain(j) : p[i] == k[j]) && at(i + 1, j + 1);
  }

  return at(0, 0);
}
