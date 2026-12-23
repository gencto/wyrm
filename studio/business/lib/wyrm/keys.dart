/// [key] matches [pattern], whose segments may be `*` (one segment) or `**`
/// (any number, none included), as in Zenoh key expressions and grants. A
/// wildcard never stands for a segment that begins with `~` or `@` (an
/// action, a value, a verbatim chunk): the pattern has to spell that one.
bool keyMatches(String pattern, String key) {
  if (!pattern.contains('*')) {
    return pattern == key;
  }
  final p = pattern.split('/');
  final k = key.split('/');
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

/// The parents of [key] a path line links to: its section
/// (`wy/<site>/<section>`, only when [sections], the sections the tree
/// lists, has it) and every node under it down to the parent. `wy` and
/// the site are not nodes of the tree, and the key itself is the node on
/// screen.
Set<String> parentLinksOf(String? key, {required Iterable<String> sections}) {
  final parts = key?.split('/') ?? const <String>[];
  if (parts.length < 4 || !sections.contains(parts[2])) {
    return const {};
  }
  return {
    for (var i = 3; i < parts.length; i++) parts.sublist(0, i).join('/'),
  };
}

/// The last segment of [key] when it names a node: null for no key, an
/// empty segment, or the `**` of a pattern (a stream of a whole site).
String? lastNameOf(String? key) {
  final last = key?.split('/').last;
  return last == null || last.isEmpty || last == '**' ? null : last;
}

/// The link a key of a site's `downstream` is under (spec 01:
/// `wy/<site>/downstream/<link>/…`); null for any other key.
String? linkOf(String key) => switch (key.split('/')) {
  ['wy', _, 'downstream', final link, ...] => link,
  _ => null,
};
