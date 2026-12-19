// Counts the patterns that `.claude/skills/studio-rules` forbids, per file,
// and compares them with `tool/rules_baseline.json`: a count may only go
// down, and a file that is not in the baseline must have none.
//
//   dart run tool/check_rules.dart           check (CI)
//   dart run tool/check_rules.dart --lower   write the counts that went down
//   dart run tool/check_rules.dart --init    write the baseline from scratch
//
// Run from `studio/`. No dependencies beyond `dart:io`.

import 'dart:convert';
import 'dart:io';

/// One rule: a name, the folders it covers, the folders it leaves out, the
/// files of those folders it counts all the same, and how a file is counted.
final class Rule {
  const Rule(
    this.name,
    this.roots,
    this.count, {
    this.except = const [],
    this.still = const [],
    this.countAt,
  });

  final String name;
  final List<String> roots;
  final List<String> except;

  /// Files inside [except] that are counted: a file that sits where the
  /// rule's exception is (a decoder's folder) and does not yet do what the
  /// exception is for. Its hits stay in the baseline until it does.
  final List<String> still;
  final int Function(String text) count;

  /// As [count], for a rule that must know which file the text is: what a
  /// file imports is resolved from its own place.
  final int Function(String path, String text)? countAt;

  int hits(String path, String text) =>
      countAt == null ? count(text) : countAt!(path, text);

  bool covers(String path) =>
      roots.any(path.startsWith) &&
      (!except.any(path.startsWith) || still.contains(path));
}

int _matches(String text, RegExp re) => re.allMatches(text).length;

/// Code without line comments, so a rule quoted in a comment is not counted.
String _code(String text) => text
    .split('\n')
    .map((l) {
      final i = l.indexOf('//');
      return i < 0 ? l : l.substring(0, i);
    })
    .join('\n');

final _rules = <Rule>[
  // 1. no `unawaited` around a dispatch
  Rule('unawaited-dispatch', ['app/lib/', 'business/lib/', 'ui/lib/'], (t) {
    final c = _code(t);
    return _matches(
          c,
          RegExp(r'unawaited\(\s*(?:\w+\.)?dispatch\w*(?:<[^>]*>)?\('),
        ) +
        // `dispatchAll([x])` of one action is `dispatch(x)` with its Future
        // dropped where `discarded_futures` cannot see it (audit of #115)
        _matches(
          c,
          RegExp(r'dispatchAll\w*\(\s*\[(?!\s*(?:for|if)\b)[^\],\[]*\]\s*\)'),
        ) +
        // a list built by `for`/`if` can hold one action just the same
        _matches(c, RegExp(r'dispatchAll\w*\(\s*\[\s*(?:for|if)\b'));
  }),
  // 2. enums, not strings: switch arms and cases on string literals
  Rule(
    'string-case',
    ['app/lib/', 'business/lib/', 'ui/lib/'],
    (t) => _stringCaseAt('', t),
    countAt: _stringCaseAt,
    except: ['business/lib/wyrm/decode/'],
  ),
  // 2. a closed set carried as text: string ids and records of strings
  // (owner, 2026-11-15: `id: 'git'`, `List<(String, String)>`)
  Rule('string-id', ['app/lib/', 'business/lib/', 'ui/lib/'], (t) {
    final c = _code(t);
    return _matches(c, RegExp(r"\bid:\s*'")) +
        _matches(c, RegExp(r'\((?:\s*String\??\s*,)+\s*String\??\s*,?\s*\)')) +
        // the same pair with named fields (`({String key, String scope})`):
        // a record of two or more strings, every field a String
        _matches(
          c,
          RegExp(
            r'\(\{(?:\s*String\??\s+\w+\s*,)+\s*String\??\s+\w+\s*,?\s*\}\)',
          ),
        );
  }, except: ['business/lib/wyrm/decode/']),
  // 2, 7. a record with named fields used as a type (`({String key, bool
  // reads})`, a `typedef X = ({…})`): an ad-hoc model with no name, no
  // constructor and no place for its rule (audit of #137). Not a named
  // parameter list: that one follows a name (`f({int a})`).
  //
  // Also a positional record (`(Uri, int)`, `(int, {String a})`), a field
  // of a prefixed type (`({p.Kind kind})`) or of a function type
  // (`({void Function() onTap})`), and a record in a record (audit of
  // #137): the type is read by [_recordTypes], not by one expression.
  const Rule('record-type', [
    'app/lib/',
    'business/lib/',
    'ui/lib/',
  ], _recordTypes),
  // 3. connectors map, they do not compute: their size
  Rule('connector-lines', [
    'app/lib/connectors/',
  ], (t) => '\n'.allMatches(t).length),
  // 4. no BuildContext in connectors or business
  Rule(
    'context-in-connector',
    [
      'app/lib/connectors/',
      'app/lib/mappers/',
      'app/lib/common/',
      'business/lib/',
    ],
    (t) {
      // A connector's own `Widget build(BuildContext context)` is how a
      // connector is a widget, not a context leaking into it (owner decision
      // 2026-11-15): it is not counted.
      final c = _code(t);
      return _matches(c, RegExp(r'\bBuildContext\b')) -
          _matches(c, RegExp(r'\bWidget\s+build\(\s*BuildContext\b'));
    },
  ),
  // 5. text belongs to localization and ui
  Rule('l10n-in-connector', [
    'app/lib/connectors/',
    'app/lib/mappers/',
    'app/lib/common/',
    'business/lib/',
  ], (t) => _matches(_code(t), RegExp(r'\bS\.(?:current|of\()'))),
  // 6. tokens, not numbers
  const Rule(
    'number-literal',
    ['ui/lib/', 'app/lib/'],
    _numberLiteral,
    except: ['ui/lib/theme/'],
  ),
  // 7. callbacks have shared types
  Rule(
    'ad-hoc-callback',
    ['app/lib/', 'ui/lib/'],
    (t) => _matches(
      _code(t),
      RegExp(r'final\s+[\w<>?, ]+\s+Function\([^)]*\)\??\s+\w+;'),
    ),
    except: ['ui/lib/models/'],
  ),
  // 8. one typed decode boundary
  Rule(
    'untyped-wire',
    // `ui/lib` too: a cast moved out of a connector into a widget is the same
    // untyped read (audit of #123)
    ['app/lib/', 'business/lib/', 'ui/lib/'],
    _untypedWire,
    countAt: _untypedWireAt,
    except: [
      'business/lib/wyrm/decode/',
      'business/lib/wyrm/mappers/values.dart',
      // the decode boundary of the views catalog in `ui`: genui hands a
      // part its props, its data model values and an event's context as
      // `Object?` (genui's contract), and `ui` does not depend on
      // `business` (decision of 2026-12-02 under ADR 0029)
      'ui/lib/views/catalog/part_data.dart',
    ],
  ),
  // 9. one intent, one dispatch
  const Rule('multi-dispatch', [
    'app/lib/connectors/',
    'app/lib/pages/',
    'app/lib/dialogs/',
    'app/lib/common/',
  ], _multiDispatch),
  // 9. a rebuild is decided: a view-model compares what is drawn. A plain
  // List/Set/Map made in `fromStore` is never equal to the last one (the
  // screen is built on every dispatch in the app); an optional callback is
  // compared as `onX != null`, or a view-model kept as equal holds a
  // callback of a moment that has passed (audit of 2026-11-16)
  const Rule('vm-equality', ['app/lib/', 'ui/lib/'], _vmEquality),
  // 9. a view-model made of the clock is new on every dispatch (and stale
  // between them): the time a screen shows is state (`clock.now`, ticked by
  // `TickClockAction`), not `DateTime.now()` in `fromStore`
  Rule('vm-clock', [
    'app/lib/connectors/',
    'app/lib/mappers/',
  ], (t) => _matches(_code(t), RegExp(r'\bDateTime\.now\('))),
  // 1, 9. a dispatch whose Future is dropped behind a method of its own
  // (`void _start(a) => dispatch(a);`): `unawaited` by another name. A
  // service listener's own callback (an `@override` of a class that
  // implements a `…ServiceListener`) is the edge rule 1 names: a stream
  // listener or a timer does not wait, it dispatches and returns.
  const Rule('dispatch-wrapper', [
    'app/lib/',
    'business/lib/',
    'ui/lib/',
  ], _dispatchWrapper),
  // 9. one intent, one state, inside an action too: a `dispatchSync` that
  // tells the screen (no `notify: false`) and is followed by another such
  // dispatch or by a returned state with no `await` between them is two
  // states in one turn, two rebuilds, and the first one is drawn half
  // applied. A `dispatchSync` in `after()` is a second state right after
  // the action's own (owner, 2026-12-05: "no extra rebuilds").
  const Rule('action-states', ['app/lib/', 'business/lib/'], _actionStates),
  // 9. one dispatch per intent: a cascade of dispatches is several states,
  // each one built (a cascade of one dispatch is one state)
  const Rule('dispatch-cascade', [
    'app/lib/',
    'business/lib/',
    'ui/lib/',
  ], _dispatchCascade),
  // 6. text is set in tokens: a font size, a line height, a letter spacing
  // written as a number (also behind `?:`, and in the argument of
  // `mono`/`boardText`/`wordmark`, whose types refuse it too), and a field
  // or a parameter that carries one as a bare `double`
  const Rule(
    'raw-type',
    ['ui/lib/', 'app/lib/'],
    _rawType,
    except: ['ui/lib/theme/'],
  ),
  // 2, 6. an icon is a case of `AppIcon`: not a file name of the set, not
  // a text field named for an icon, not a Material glyph or an `IconData`
  // of its own, and it is drawn at a size of `IconSizes`/`AppSizes`
  const Rule(
    'icon-id',
    ['app/lib/', 'business/lib/', 'ui/lib/', 'models/lib/'],
    _iconId,
    except: [
      'ui/lib/indicators/app_icon.dart',
      'ui/lib/indicators/app_icon_view.dart',
      // the one drawing made in code: its strands are chosen by `compact`
      // and its stroke is a parameter, so it is no file of the set
      'ui/lib/indicators/biometric_icon.dart',
      // where `IconSize` is made
      'ui/lib/theme/sizes.dart',
    ],
  ),
];

/// Untyped reads of a wire value (rule 8), in a sample that has no place.
int _untypedWire(String text) => _untypedWireAt('', text);

/// Untyped reads of a wire value (rule 8) in the file at [path].
int _untypedWireAt(String path, String t) {
  final c = _code(t);
  return _matches(
        c,
        RegExp(r'\bas\s+(?:String|int|double|num|bool|Map|List)\b\??'),
      ) +
      _matches(c, RegExp(r'Map<Object\?,\s*Object\?>')) +
      // a cast written as a pattern (`case final Map<String, Object?> m`)
      // is the same untyped read (audit of #117)
      _matches(c, RegExp(r'\bcase\s+final\s+(?:Map|List)<')) +
      // and so is a scalar pattern (`case final String s`): the value
      // it tests is still untyped (audit of #135)
      _matches(
        c,
        RegExp(r'\bcase\s+final\s+(?:String|int|double|bool|num)\b'),
      ) +
      // the same test as an arm of a switch expression, which has no
      // `case` (`final String u => …`, `final Map<…> m when … =>`): a
      // getter is `T get x =>`, a closure has its `)` before the `=>`
      // (audit of #135)
      _matches(
        c,
        RegExp(
          r'(?<![\w.<])(?:final\s+)?'
          r'(?:String|int|double|bool|num|(?:Map|List)<[^=;{}]*>)\??\s+\w+'
          r'\s*(?:when\b[^;{}]*?)?=>',
        ),
      ) +
      // a value read through `JsonValue` outside a decoder is the same
      // untyped read in another spelling (re-audit of #135)
      _matches(c, RegExp(r'\bJsonValue\.(?:of|tryOf)\(')) +
      _matches(c, RegExp(r'\btoDart\(')) +
      // the loose readers of values.dart, outside a decoder: their
      // names, in a file that can call them. A file that does not import
      // `values.dart` cannot (`ui` does not depend on `business` at
      // all), so `String text(…)` of its own or an enum value
      // `number(…)` there is no read of the wire (audit of #172).
      (_seesWireHelpers(path, c)
          ? _matches(c, RegExp('(?<![\\w.])$_wireReaders\\('))
          : 0) +
      // and through a prefix: `import '…/values.dart' as v;` … `v.text(…)`
      // (audit of #172)
      [
        for (final p in _wireHelperPrefixes(path, c))
          _matches(
            c,
            RegExp('(?<![\\w.])${RegExp.escape(p)}\\.$_wireReaders\\('),
          ),
      ].fold<int>(0, (a, b) => a + b) +
      // handing the readers on to the files that import this one opens
      // them to code this rule would no longer see
      _matches(c, _wireHelpersExport) +
      // a wire Value taken apart by hand, outside a decoder
      _matches(c, RegExp(r'\bV(?:Map|Str|Int|Float|Bool|Array|Bytes|Null)\('));
}

/// The names of the loose readers of `values.dart`.
const _wireReaders = '(?:str|text|integer|number|boolean|strings|time)';

/// The file of the loose readers handed on by an `export`, by any path
/// (`'values.dart'` beside it, `'../mappers/values.dart'`,
/// `'package:business/wyrm/mappers/values.dart'`). A file named
/// `live_values.dart` is another file.
final _wireHelpersExport = RegExp(
  r"""^\s*export\s+['"](?:[^'"]*/)?values\.dart['"]""",
  multiLine: true,
);

/// The file of the loose readers.
const _wireHelpersPath = 'business/lib/wyrm/mappers/values.dart';

/// A `part of` directive: the file is a piece of a library and sees what
/// that library imports. It is taken as a file that imports the readers:
/// which library it belongs to is not followed.
final _partOf = RegExp(r'^\s*part\s+of\s', multiLine: true);

/// The files that hand the loose readers on: [_wireHelpersPath] and every
/// file that exports one of these, in an excluded folder of the rule too
/// (a decoder's `export '../mappers/values.dart';` opens the readers to
/// whoever imports that decoder). Set by [_measure] before it counts.
Set<String> _wireCarriers = const {_wireHelpersPath};

/// The files of [files] (path to text) that export the readers, directly
/// or through one another.
Set<String> _carriersOf(Map<String, String> files) {
  final exports = {
    for (final e in files.entries)
      e.key: _directives(e.key, _code(e.value), 'export').toSet(),
  };
  final out = {_wireHelpersPath};
  var grew = true;
  while (grew) {
    grew = false;
    for (final e in exports.entries) {
      if (!out.contains(e.key) && e.value.any(out.contains)) {
        out.add(e.key);
        grew = true;
      }
    }
  }
  return out;
}

/// The files that the [kind] (`import`, `export`) directives of [code]
/// name, as paths from the repository's `studio/`: a relative URI from the
/// place of [path], `package:<name>/x.dart` as `<name>/lib/x.dart`.
Iterable<String> _directives(String path, String code, String kind) sync* {
  final re = RegExp('^\\s*$kind\\s+[\'"]([^\'"]+)[\'"]', multiLine: true);
  for (final m in re.allMatches(code)) {
    final uri = m.group(1)!;
    final package = RegExp(r'^package:([^/]+)/(.*)$').firstMatch(uri);
    if (package != null) {
      yield '${package.group(1)}/lib/${package.group(2)}';
    } else if (!uri.contains(':')) {
      yield Uri.parse(path).resolve(uri).path;
    }
  }
}

/// One `import` of a file: the file it names (as [_directives] gives it,
/// or the URI as written when it is no file of `studio/`), and its prefix
/// (`as x`), or null.
typedef _Import = ({String target, String? prefix});

/// The `import` directives of [code], from the place of [path].
Iterable<_Import> _imports(String path, String code) sync* {
  final re = RegExp(
    r"""^\s*import\s+['"]([^'"]+)['"]\s*(?:deferred\s+)?(?:as\s+(\w+))?""",
    multiLine: true,
  );
  for (final m in re.allMatches(code)) {
    final uri = m.group(1)!;
    final package = RegExp(r'^package:([^/]+)/(.*)$').firstMatch(uri);
    final target = package != null
        ? '${package.group(1)}/lib/${package.group(2)}'
        : uri.contains(':')
        ? uri
        : Uri.parse(path).resolve(uri).path;
    yield (target: target, prefix: m.group(2));
  }
}

/// Whether [i] names the loose readers or a file that hands them on (the
/// readers by any path: a file named `values.dart`).
bool _bringsWireHelpers(_Import i) =>
    _wireCarriers.contains(i.target) ||
    RegExp(r'(?:^|/)values\.dart$').hasMatch(i.target);

/// Whether the code of the file at [path] can call the loose readers by
/// their own names: it imports them, or a file that hands them on, with no
/// prefix, or it is a part of a library.
bool _seesWireHelpers(String path, String code) =>
    _partOf.hasMatch(code) ||
    _imports(path, code).any((i) => i.prefix == null && _bringsWireHelpers(i));

/// The prefixes under which the file at [path] imports the loose readers
/// (`import '../mappers/values.dart' as v;`).
Set<String> _wireHelperPrefixes(String path, String code) => {
  for (final i in _imports(path, code))
    if (i.prefix != null && _bringsWireHelpers(i)) i.prefix!,
};

/// A text constant declared at the top of a file, which another file can
/// import: `const blockInputsId = '~in';`.
final _topStringConst = RegExp(
  r"""^const\s+(?:String\s+)?([A-Za-z]\w*)\s*=\s*['"]""",
  multiLine: true,
);

/// A text constant anywhere in a file: at the top, private, or `static`.
final _anyStringConst = RegExp(r"""\bconst\s+(?:String\s+)?(\w+)\s*=\s*['"]""");

/// The text constants each file declares at its top or hands on by an
/// `export` (path to names). Set by [_measure] before it counts.
Map<String, Set<String>> _stringConsts = const {};

/// [_stringConsts] of [files] (path to text).
Map<String, Set<String>> _stringConstsOf(Map<String, String> files) {
  final own = {
    for (final e in files.entries)
      e.key: {
        for (final m in _topStringConst.allMatches(_code(e.value))) m.group(1)!,
      },
  };
  final exports = {
    for (final e in files.entries)
      e.key: _directives(e.key, _code(e.value), 'export').toList(),
  };
  Set<String> of(String path, Set<String> seen) => {
    ...?own[path],
    for (final x in exports[path] ?? const <String>[])
      if (seen.add(x)) ...of(x, seen),
  };
  return {
    for (final p in files.keys) p: of(p, {p}),
  };
}

/// A string switch (rule 2) in the file at [path]: arms and cases on text
/// literals, and on text constants the file declares or imports.
int _stringCaseAt(String path, String t) {
  final c = _code(t);
  return _matches(c, RegExp(r"'[^'\n]*'(?:\s*\|\|\s*'[^'\n]*')*\s*=>")) +
      _matches(c, RegExp(r"^\s*case\s+'[^'\n]*'", multiLine: true)) +
      _constStringCases(c, {
        for (final i in _imports(path, c))
          for (final n in _stringConsts[i.target] ?? const <String>{})
            i.prefix == null ? n : '${i.prefix}.$n',
      });
}

/// The argument list of each call of [head] in [code] (`head` is a regular
/// expression that ends before the `(`).
Iterable<String> _args(String code, String head) sync* {
  for (final m in RegExp('$head\\(').allMatches(code)) {
    var depth = 1;
    var j = m.end;
    while (j < code.length && depth > 0) {
      final ch = code[j];
      if (ch == '(') {
        depth++;
      } else if (ch == ')') {
        depth--;
      }
      j++;
    }
    yield code.substring(m.end, j - 1);
  }
}

/// A number written in the value of the argument: `12`, `1.5`, `-.26`,
/// `dense ? 12 : 13`, `size + 2`, and the same after the line break the
/// formatter puts behind a long name. A token (`FontSizes.sm`) has no
/// digit that stands alone. The value ends at the `,` or the `)` that
/// closes it.
const _numberValue = r'\s*:[^,;{})]*?(?<![\w.])\.?\d';

/// As [_numberValue], but a `0` alone is not a size: `width: none ? 0 : w`
/// folds a box away and `leading > 0` asks a question.
const _sizeValue = r'\s*:[^,;{})]*?(?<![\w.])(?!0(?![\d.]))\.?\d';

/// [args] without what is nested in it: `width: 3, child: Text(…)` keeps
/// `width: 3, child: Text`.
String _ownLevel(String args) {
  var s = args;
  final nested = RegExp(r'\([^()]*\)');
  while (nested.hasMatch(s)) {
    s = s.replaceAll(nested, '');
  }
  return s;
}

/// Sizes, gaps, radii and colours written as numbers (rule 6).
int _numberLiteral(String text) {
  final c = _code(text);
  var n =
      _matches(c, RegExp(r'fontSize:\s*\d')) +
      // `TextStyle.apply`: a size moved by a number is a size of its own
      _matches(c, RegExp(r'\bfontSize(?:Delta|Factor)\s*:\s*-?\.?\d')) +
      _matches(c, RegExp(r'EdgeInsets(?:Directional)?\.\w+\([^)]*\b\d')) +
      // the same in dot shorthand: `padding: const .all(3)`,
      // `.symmetric(horizontal: 6)`, `.only(top: 2)`, `.fromLTRB(…)`. A
      // border's `.all(color: …)` and a radius' `.only(topLeft: …)` are
      // not insets.
      _matches(
        c,
        RegExp(
          r'(?<![\w.)\]])\.(?:all|symmetric|only|fromLTRB|fromSTEB)\('
          r'(?!\s*(?:color|width|style)\s*:)(?![^)]*circular)[^)]*\b\d',
        ),
      ) +
      // a radius, with its class or in dot shorthand (`.circular(10)`)
      _matches(c, RegExp(r'\.(?:circular|elliptical)\(\s*\d')) +
      _matches(c, RegExp(r'\bColor\(0x')) +
      // a size kept as a number of the file's own, then passed on
      // (`static const double _inset = 2;` … `.all(_inset)`)
      _matches(c, RegExp(r'\bconst\s+double\s+\w+\s*=\s*-?\.?\d'));
  // a box sized by a number, whichever constructor and whichever argument
  // comes first: `SizedBox(key: k, width: 13)`, `SizedBox.square(
  // dimension: 20)`, `SizedBox.fromSize(size: Size(200, 30))`
  final sizeOf = RegExp(r'\bSize(?:\.\w+)?\(\s*\d');
  for (final a in _args(c, r'\bSizedBox(?:\.\w+)?')) {
    final own = _ownLevel(a);
    if (RegExp('\\b(?:width|height|dimension)$_sizeValue').hasMatch(own) ||
        (RegExp(r'\bsize\s*:').hasMatch(own) && sizeOf.hasMatch(a))) {
      n++;
    }
  }
  return n;
}

/// Typography written as numbers.
int _rawType(String text) {
  final c = _code(text);
  // these two are text wherever they are written
  var n = _matches(c, RegExp('\\b(?:fontSize|letterSpacing)$_numberValue'));
  // a height and a size are text inside a text style
  final inStyle = RegExp('\\b(?:height|size|tracking)$_numberValue');
  for (final a in _args(
    c,
    r'(?:\bTextStyle|\bStrutStyle|\bmono|\bboardText|\bwordmark)',
  )) {
    n += _matches(a, inStyle);
  }
  // `style.copyWith(height: 1.5)`: a `copyWith` that names a text field
  for (final a in _args(c, r'\.copyWith')) {
    if (RegExp(
      r'\b(?:fontSize|fontWeight|fontFamily|letterSpacing|decoration)\s*:',
    ).hasMatch(a)) {
      n += _matches(a, RegExp('\\bheight$_numberValue'));
    }
  }
  n += _matches(c, RegExp('\\.copyWith\\(\\s*height$_numberValue'));
  // a carrier of a size typed as a bare number
  return n +
      _matches(
        c,
        RegExp(
          r'\bdouble\??\s+(?:fontSize|textSize|lineHeight|letterSpacing|'
          r'tracking)\b',
        ),
      ) +
      // a number made into a token by a cast: the types are closed by
      // their private constructors, and `13.0 as FontSize` opens them
      _matches(c, RegExp(r'\bas\s+(?:FontSize|LineHeight|Tracking)\b'));
}

/// The file names of the icon set (`ui/assets/svg/icons/<name>.svg`).
final Set<String> _iconFiles = () {
  final dir = Directory('ui/assets/svg/icons');
  return {
    if (dir.existsSync())
      for (final f in dir.listSync().whereType<File>())
        if (f.path.endsWith('.svg'))
          f.path.replaceAll(r'\', '/').split('/').last.replaceAll('.svg', ''),
  };
}();

/// Icons named or sized outside `AppIcon`.
int _iconId(String text) {
  final c = _code(text);
  var n = 0;
  // a file name of the set, as text
  for (final m in RegExp(r"'([a-z0-9_]+)'").allMatches(c)) {
    if (_iconFiles.contains(m.group(1))) {
      n++;
    }
  }
  // a path into the set, built by hand
  n += _matches(c, RegExp(r'assets/svg/icons/'));
  // a drawing of its own, beside the set (`SvgPicture.string`, `.asset`)
  n += _matches(c, RegExp(r'\bSvgPicture\b'));
  // an icon size made of a number by a cast
  n += _matches(c, RegExp(r'\bas\s+IconSize\b'));
  // an icon carried as text
  n += _matches(c, RegExp(r'\bString\??\s+\w*[iI]con(?:Name|Id)?\b'));
  // a Material glyph, an `IconData`, an `Icon` of its own
  n += _matches(c, RegExp(r'(?<![\w.])Icons\.\w'));
  n += _matches(c, RegExp(r'\bIconData\b'));
  n += _matches(c, RegExp(r'(?<![\w.])Icon\('));
  // an icon drawn at a size that is a number
  for (final a in _args(c, r'\bAppIconView')) {
    n += _matches(a, RegExp('\\bsize$_numberValue'));
  }
  return n;
}

/// A string switch written through names: each `case` label and each
/// switch-expression arm that is a constant this file declares as a text
/// (`const _stateLeaf = 'state';` … `case _stateLeaf:`). It is the same
/// closed set carried as text (audit of #135).
///
/// [imported] are the names the file's imports bring (a prefixed one as
/// `p.name`): a constant of another file is the same text (audit of #135:
/// `Boundary.of` switched on `blockInputsId` of `flow_blocks.dart`).
int _constStringCases(String c, [Set<String> imported = const {}]) {
  final names = {
    for (final m in _anyStringConst.allMatches(c)) m.group(1)!,
    ...imported,
  };
  if (names.isEmpty) {
    return 0;
  }
  final any = names.map(RegExp.escape).join('|');
  return _matches(
        c,
        RegExp('^\\s*case\\s+(?:$any)(?![\\w.])', multiLine: true),
      ) +
      _matches(
        c,
        RegExp(
          '^\\s*(?:$any)(?:\\s*\\|\\|\\s*[\\w.]+)*\\s*=>',
          multiLine: true,
        ),
      );
}

/// The index of the bracket that closes the one opened at [open] in [c]
/// (`(`, `{`, `[` or `<`, each counted by its own kind), or -1.
int _closing(String c, int open) {
  const pairs = {'(': ')', '{': '}', '[': ']', '<': '>'};
  final o = c[open];
  final x = pairs[o]!;
  var depth = 0;
  for (var j = open; j < c.length; j++) {
    if (c[j] == o) {
      depth++;
    } else if (c[j] == x && !(x == '>' && j > 0 && c[j - 1] == '=')) {
      depth--;
      if (depth == 0) {
        return j;
      }
    }
  }
  return -1;
}

/// [s] split at the commas of its own level (not inside `()`, `{}`, `[]`
/// or `<>`), or null when its brackets do not pair up.
List<String>? _topLevel(String s) {
  final out = <String>[];
  var depth = 0;
  var from = 0;
  for (var j = 0; j < s.length; j++) {
    final ch = s[j];
    if ('({[<'.contains(ch)) {
      depth++;
    } else if (')}]>'.contains(ch)) {
      if (ch == '>' && j > 0 && s[j - 1] == '=') {
        return null;
      }
      depth--;
      if (depth < 0) {
        return null;
      }
    } else if (ch == ',' && depth == 0) {
      out.add(s.substring(from, j).trim());
      from = j + 1;
    }
  }
  if (depth != 0) {
    return null;
  }
  out.add(s.substring(from).trim());
  return out;
}

/// A type: a name, maybe with a prefix (`p.Kind`) and type arguments, a
/// function type (`void Function(int)`), or a record type in brackets;
/// each maybe `?`.
bool _isType(String s) {
  var t = s.trim();
  if (t.endsWith('?')) {
    t = t.substring(0, t.length - 1).trimRight();
  }
  if (t.startsWith('(') && _closing(t, 0) == t.length - 1) {
    return _isRecordBody(t.substring(1, t.length - 1));
  }
  if (RegExp(
    r'^(?:.+\s)?Function\s*(?:<.*>)?\s*\(.*\)$',
    dotAll: true,
  ).hasMatch(t)) {
    return true;
  }
  final m = RegExp(
    r'^(?:[a-z_]\w*\.)?(?:_?[A-Z]\w*|int|double|num|bool|void|dynamic)'
    r'\s*(<.*>)?$',
    dotAll: true,
  ).firstMatch(t);
  if (m == null) {
    return false;
  }
  final args = m.group(1);
  if (args == null) {
    return true;
  }
  final parts = _topLevel(args.substring(1, args.length - 1));
  return parts != null && parts.every(_isType);
}

/// A field of a record: a type, maybe followed by a name.
bool _isField(String s, {required bool named}) {
  final m = RegExp(r'^(.*\S)\s+([A-Za-z_]\w*)$', dotAll: true).firstMatch(s);
  if (m != null && _isType(m.group(1)!)) {
    return true;
  }
  return !named && _isType(s);
}

/// The inside of `( … )` is the field list of a record type: two or more
/// positional fields, or one with a trailing comma, or named fields in
/// `{ … }` (after positional ones or alone).
bool _isRecordBody(String body) {
  final parts = _topLevel(body);
  if (parts == null) {
    return false;
  }
  final trailing = parts.length > 1 && parts.last.isEmpty;
  if (trailing) {
    parts.removeLast();
  }
  var named = <String>[];
  if (parts.isNotEmpty &&
      parts.last.startsWith('{') &&
      _closing(parts.last, 0) == parts.last.length - 1) {
    final group = parts.removeLast();
    final inner = _topLevel(group.substring(1, group.length - 1));
    if (inner == null) {
      return false;
    }
    named = [
      for (final f in inner)
        if (f.isNotEmpty) f,
    ];
    if (named.isEmpty) {
      return false;
    }
  }
  if (parts.any((p) => p.isEmpty)) {
    return false;
  }
  final enough =
      named.isNotEmpty || parts.length >= 2 || (parts.length == 1 && trailing);
  return enough &&
      parts.every((p) => _isField(p, named: false)) &&
      named.every(
        (f) => !f.startsWith('required ') && _isField(f, named: true),
      );
}

/// Record types written as types (rule 2, 7): `({String key, bool reads})`,
/// `(Uri, int)`, `(int, {String a})`. Not an argument or a parameter list
/// (they follow a name, a `>` or a `?`), not the parameters of a closure
/// (`(int a, String b) =>`, `… {`), and not a pattern (`case (int a, …)`,
/// `final (String a, int b) = r;`, `for (final (a, b) in …)`).
int _recordTypes(String text) {
  final c = _code(text);
  var n = 0;
  for (var i = 0; i < c.length; i++) {
    if (c[i] != '(') {
      continue;
    }
    if (i > 0 && RegExp(r'[\w>?\])]').hasMatch(c[i - 1])) {
      continue;
    }
    final end = _closing(c, i);
    if (end < 0 || !_isRecordBody(c.substring(i + 1, end))) {
      continue;
    }
    final before = c.substring(i < 16 ? 0 : i - 16, i).trimRight();
    if (RegExp(r'\b(?:case|when)$').hasMatch(before)) {
      continue;
    }
    final after = c
        .substring(end + 1, end + 17 > c.length ? c.length : end + 17)
        .trimLeft();
    final rest = after.startsWith('?') ? after.substring(1).trimLeft() : after;
    if (RegExp(r'^(?:=>|=(?!=)|\{|:|(?:async|sync|in|when)\b)')
        .hasMatch(rest)) {
      continue;
    }
    n++;
  }
  return n;
}

/// Each method whose whole body is a dispatch, but a service listener's
/// own callback.
int _dispatchWrapper(String text) {
  // `dispatchSync` gives its status at once: no Future is dropped
  const call = r'(?:\w+\.)?dispatch(?:AndWait\w*|All\w*)?(?:<[^>]*>)?\(';
  const head = r'^[ \t]*(?:[\w<>?,]+[ \t]+)?_?\w+\([^()]*\)\s*';
  final c = _code(text);
  final listener = RegExp(r'implements\s+\w*ServiceListener\b').hasMatch(c);
  var n = 0;
  for (final re in [
    RegExp('$head=>\\s*$call', multiLine: true),
    // the same with a body of one statement: `void f() { dispatch(x); }`
    RegExp('$head\\{\\s*$call[^;]*;\\s*\\}', multiLine: true),
    // a dispatch behind a condition is the whole body all the same:
    // `=> cond ? dispatch(x) : null` and `{ if (cond) dispatch(x); }`
    // (the condition at the body's own level: its parentheses close
    // before the `?`, so a ternary inside an argument is not this)
    RegExp(
      '$head=>[^;{}()]*(?:\\([^()]*\\)[^;{}()]*)*\\?\\s*$call',
      multiLine: true,
    ),
    RegExp(
      '$head\\{\\s*if\\s*\\([^{};]*\\)\\s*\\{?\\s*$call[^;]*;\\s*\\}?\\s*\\}',
      multiLine: true,
    ),
  ]) {
    for (final m in re.allMatches(c)) {
      final before = c.substring(0, m.start).trimRight();
      if (listener && before.endsWith('@override')) {
        continue;
      }
      n++;
    }
  }
  return n;
}

/// Each dispatch of a cascade after the first in the same statement.
int _actionStates(String text) {
  final c = _code(text);
  var n = 0;
  bool tells(String body, int at) {
    final open = at - 1;
    final close = _closing(body, open);
    final arg = close < 0 ? '' : body.substring(open, close);
    // `notify:` with anything but `true` is a decision already made
    // (`notify: !run`): only a dispatch that tells by default is counted.
    return !arg.contains(RegExp(r'\bnotify:\s*(?!true\b)'));
  }

  // In `reduce`: D (a dispatch that tells), A (`await`), R (a state
  // returned), E (an end that is not a state: `return null`, `return;`, a
  // `throw`/`rethrow` that leaves the action, a `break`/`continue` that
  // leaves the path, a branch boundary `case`/`else`/`default`/`=>`). A D
  // whose next event is a D or an R is counted.
  final events = RegExp(
    r'\bdispatchSync\(|\bawait\b|\breturn\b([^;]*);'
    r'|\bcase\b|\belse\b|\bdefault\s*:|=>|\brethrow\b|\bthrow\b'
    r'|\bbreak\b|\bcontinue\b',
  );
  for (final m in RegExp(r'\breduce\(\)\s*(?:async\s*)?\{').allMatches(c)) {
    final close = _closing(c, m.end - 1);
    if (close < 0) {
      continue;
    }
    final body = c.substring(m.end - 1, close);
    final seen = <String>[];
    for (final e in events.allMatches(body)) {
      final t = e.group(0)!;
      if (t.startsWith('dispatchSync')) {
        if (tells(body, e.end)) {
          seen.add('D');
        }
      } else if (t == 'await') {
        seen.add('A');
      } else if (t.startsWith('return')) {
        final r = e.group(1)!.trim();
        seen.add(r.isEmpty || r == 'null' ? 'E' : 'R');
      } else {
        seen.add('E');
      }
    }
    for (var k = 0; k < seen.length - 1; k++) {
      if (seen[k] == 'D' && (seen[k + 1] == 'D' || seen[k + 1] == 'R')) {
        n++;
      }
    }
  }
  for (final m in RegExp(r'\bvoid\s+after\(\)\s*\{').allMatches(c)) {
    final close = _closing(c, m.end - 1);
    if (close < 0) {
      continue;
    }
    final body = c.substring(m.end - 1, close);
    for (final e in RegExp(r'\bdispatchSync\(').allMatches(body)) {
      if (tells(body, e.end)) {
        n++;
      }
    }
  }
  return n;
}

int _dispatchCascade(String text) {
  final c = _code(text);
  var n = 0;
  var last = -1;
  for (final m in RegExp(r'\.\.\s*dispatch\w*\(').allMatches(c)) {
    if (last >= 0 && !c.substring(last, m.start).contains(';')) {
      n++;
    }
    last = m.end;
  }
  return n;
}

/// The body of each `class … extends Vm { … }` in [text].
Iterable<String> _vmBodies(String text) sync* {
  for (final m in RegExp(r'class\s+\w+\s+extends\s+Vm\s*\{').allMatches(text)) {
    var depth = 1;
    var j = m.end;
    while (j < text.length && depth > 0) {
      final ch = text[j];
      if (ch == '{') {
        depth++;
      } else if (ch == '}') {
        depth--;
      }
      j++;
    }
    yield text.substring(m.end, j);
  }
}

/// In a view-model: each field that is a plain collection, and each
/// optional callback its `equals` does not hold as `name != null`.
int _vmEquality(String text) {
  var n = 0;
  for (final body in _vmBodies(_code(text))) {
    // a plain collection, and a type that compares by identity
    n += _matches(
      body,
      RegExp(
        r'^\s*final\s+(?:List|Set|Map|Iterable|Object|dynamic|Future|Stream|'
        r'Function)\b[^;(]*;',
        multiLine: true,
      ),
    );
    final equals =
        RegExp(r'equals:\s*\[([\s\S]*?)\]').firstMatch(body)?.group(1) ?? '';
    for (final f in RegExp(
      r'^\s*final\s+(?:VoidCallback|ValueChanged<[^;]*>|[\w<>?, ]*'
      r'Function\([^;]*\))\?\s+(\w+);',
      multiLine: true,
    ).allMatches(body)) {
      if (!RegExp('\\b${f.group(1)}\\s*!=\\s*null').hasMatch(equals)) {
        n++;
      }
    }
  }
  return n;
}

/// Samples each rule must count ([bad], at least once) and must not
/// ([good]): a change to a pattern that stops seeing what it is for fails
/// here, not in review.
const _probes = <String, ({String bad, String good})>{
  'record-type': (
    bad: '''
  ({String key, bool reads})? typedChip(String text) => null;
typedef ReadFail = ({ReadFailure what, String reason});
  final List<({int start, int end})> spans;
''',
    good: '''
  TypedChip? typedChip(String text) => null;
  void onTick(int n, {required bool on}) {}
  const TaskRow({required this.key, this.label = ''});
  Future<void> open(Uri gateway, {String? user, String? device}) async {}
''',
  ),
  'string-case': (
    bad: '''
const _stateLeaf = 'state';
void f(String leaf) {
  switch (leaf) {
    case _stateLeaf:
      break;
  }
}
''',
    good: '''
const _limit = 12;
void f(Leaf leaf, int n) {
  switch (leaf) {
    case Leaf.state:
      break;
  }
  switch (n) {
    case _limit:
      break;
  }
}
''',
  ),
  'untyped-wire': (
    bad: '''
    if (p.defaultValue case final String prefilled when prefilled.isNotEmpty)
    if (JsonValue.tryOf(json['type']) case JsonText(text: final t)) {}
''',
    good: '''
    if (p.defaultValue case JsonText(text: final prefilled))
''',
  ),
  'vm-equality': (
    bad: '''
class _Vm extends Vm {
  _Vm({required this.rows, this.onTap}) : super(equals: [rows]);
  final List<RowVm> rows;
  final VoidCallback? onTap;
  final Object? extra;
  final Future<int> later;
}
''',
    good: '''
class _Vm extends Vm {
  _Vm({required this.rows, this.onTap})
    : super(equals: [rows, onTap != null]);
  final IList<RowVm> rows;
  final VoidCallback? onTap;
  final ValueChanged<String> onPick;
}
''',
  ),
  'vm-clock': (
    bad: '''
  _Vm fromStore() => _vm(now: DateTime.now());
''',
    good: '''
  _Vm fromStore() => _vm(now: clock.now);
''',
  ),
  'dispatch-wrapper': (
    bad: '''
  void _start(ReduxAction<AppState> action) => dispatch(action);
  void _load(String id) =>
      _store.dispatchAndWait(LoadAction(id));
  void _read(String id) {
    _store.dispatch(ReadAction(id));
  }
  void report(Object e) =>
      fresh(e)
      ? store.dispatch(ReportAction(e))
      : null;
  void _maybe(String id) {
    if (id.isNotEmpty) {
      _store.dispatch(ReadAction(id));
    }
  }
class D implements TasksServiceListener {
  void _load(String id) => _store.dispatch(LoadAction(id));
}
''',
    good: '''
      onShow: () => dispatch(ShowAction()),
      onPick: (k) => dispatchSync(PickAction(k)),
  void _toggle(String id, {required bool on}) => _store.dispatchSync(
    ToggleAction(id, on: on),
  );
class D implements TasksServiceListener {
  @override
  void onTask(String id) => _store.dispatch(ReadAction(id));
}
  Future<void> run() async => await dispatchAndWait(RunAction());
''',
  ),
  'dispatch-cascade': (
    bad: '''
    store
      ..dispatchSync(AAction())
      ..dispatchSync(BAction());
''',
    good: '''
    store.dispatchSync(OneAction());
    final store = AppStore.of(context)
      ..dispatchSync(OpenAction());
    other
      ..dispatchSync(NextAction());
''',
  ),
  'raw-type': (
    bad: '''
  style: mono(size: 12, color: c.text3),
  style: TextStyle(fontSize: dense ? 12 : 13, height: 1.5),
  style: boardText(height: 1.55, tracking: -0.28),
  style: base.copyWith(letterSpacing: .66),
  style: mono(color: c.text1).copyWith(height: 1.1),
  final double fontSize;
''',
    good: '''
  style: mono(size: FontSizes.sm, color: c.text3),
  style: TextStyle(
    fontSize: dense ? FontSizes.sm : FontSizes.md,
    height: LineHeights.body,
  ),
  style: boardText(height: LineHeights.prose, tracking: Trackings.faultTitle),
  style: mono(color: c.text1).copyWith(height: LineHeights.glyph),
  final FontSize fontSize;
  child: SizedBox(height: box.height, width: w2),
  final next = box.copyWith(height: h);
''',
  ),
  'icon-id': (
    bad: '''
  final String icon;
  icon: Icon(Icons.close, size: 18),
  final IconData glyph;
  child: AppIconView(AppIcon.uiClose, size: 16),
  SvgPicture.asset('assets/svg/icons/\$name.svg'),
''',
    good: '''
  final AppIcon icon;
  child: AppIconView(AppIcon.uiClose, size: IconSizes.md, color: c.text3),
  child: AppIconView(icon, size: AppSizes.flowPinIcon),
  child: BiometricIcon(kind: kind),
  await askOne(api, root, 'node_types'),
''',
  ),
};

/// Forms a rule must count one by one (each sample at least once), and
/// forms it must leave alone (each sample not at all): the forms an audit
/// found a rule blind to stay seen.
const _forms = <String, ({List<String> counted, List<String> left})>{
  'untyped-wire': (
    counted: [
      // the loose readers, in a file that imports them (by any path)
      "import '../mappers/values.dart';\nfinal name = text(m['name']);",
      "import 'values.dart';\nString _text(Value v) => text(v) ?? '';",
      "import 'package:business/wyrm/mappers/values.dart';\n"
          "final n = integer(m['n']);",
      "import '../mappers/values.dart' show number;\nfinal x = number(v);",
      "export '../mappers/values.dart';",
      // a part of a library sees the library's imports
      "part of 'calls.dart';\nfinal name = text(m['name']);",
      'final name = vm.value as String?;',
      'value: toDart(s.v),',
      'return const VNull();',
      // a switch-expression arm tests the type as `case final` does
      // (audit of #135)
      'final unit = switch (v) {\n  final String u => u,\n  _ => null,\n};',
      'switch (v) {\n  final String? u when u.isNotEmpty => u,\n  _ => \'\',\n}',
      'switch (v) {\n  final Map<String, Object?> m => m.length,\n  _ => 0,\n}',
      'switch (v) {\n  int n => n,\n  _ => 0,\n}',
    ],
    left: [
      // the same names declared or called where the readers are not
      // imported: no value of the wire is read
      '  String text(String site, UnlockMethod method) => switch (this) {',
      "enum ValueType {\n  number('number', '.0'),\n}",
      'Widget _copyButton(String Function() text) => Button(\n'
          '  onPressed: () => _copy(id, text()),\n);',
      "import '../decode/live_values.dart';\nfinal s = p.text(r.detail);",
      "import 'live_values.dart';\nString text(String detail) => detail;",
      // a getter and a closure are no arms
      'String get unit => _unit;',
      'onPick: (String id) => pick(id),',
      'list.map((int n) => n + 1);',
    ],
  ),
  'record-type': (
    counted: [
      // positional fields, and positional before named ones (audit of
      // #137)
      '  (Uri, int) parse(String s) => (Uri(), 0);',
      'final List<(int, {String a})> rows;',
      '  Future<(String,)> one() async => ("",);',
      // a field of a prefixed type, of a function type
      '  ({m.Quality q, int n})? read() => null;',
      'typedef Tap = ({void Function() onTap, String label});',
      'final ({String Function(int) format, int n}) f;',
      // a record in a record
      'final ({(int, int) span, String a}) s;',
      'final (int, (String, bool)) pair;',
      'typedef Pair = (int a, String b);',
      'final (int, String) pair = f();',
    ],
    left: [
      // parameters: of a method, a constructor, a function type, a closure
      '  void onTick(int n, {required bool on}) {}',
      '  Future<void> open(Uri gateway, {String? user}) async {}',
      'final void Function(int, String) onPick;',
      'onPick: (int a, String b) => pick(a, b),',
      'onPick: (int a, String b) {\n  pick(a, b);\n},',
      'onPick: (int a, String b) async {\n  await pick(a, b);\n},',
      'final f = ({int a}) => a;',
      // patterns and expressions
      'if (r case (int a, String b)) {}',
      'switch (r) {\n  case (int a, String b):\n    break;\n}',
      'final x = switch (r) {\n  (int a, String b) => a,\n};',
      'final (String a, int b) = r;',
      'for (final (int a, String b) in rows) {}',
      'return (a, b);',
      'if (a < b && c > d) {}',
      'f((x, y));',
      'catch (e, s) {}',
    ],
  ),
  'number-literal': (
    counted: [
      'padding: const EdgeInsets.all(12),',
      'padding: const EdgeInsetsDirectional.only(start: 12),',
      'padding: const .all(3),',
      'padding: const .symmetric(horizontal: 6, vertical: 2),',
      'margin: const .only(top: 2),',
      'borderRadius: const .all(.circular(10)),',
      'borderRadius: BorderRadius.circular(13),',
      'static const double _inset = 2;',
      'const SizedBox(height: 10),',
      'SizedBox(key: k, width: 13),',
      'SizedBox(width: wide ? 0.5 : w),',
      'SizedBox.square(dimension: 20, child: mark),',
      'SizedBox.fromSize(size: const Size(200, 30), child: field),',
      'SizedBox(\n  height:\n      36,\n  child: row,\n)',
      'style: base.apply(fontSizeDelta: 2),',
      'color: const Color(0xFF1A1110),',
    ],
    left: [
      'padding: Insets.dialog,',
      'border: .all(color: c.line1),',
      'borderRadius: Radii.card,',
      'SizedBox(height: AppSizes.pointsBar, child: Text(n, maxLines: 2)),',
      'SizedBox.square(dimension: AppSizes.stepMark, child: mark),',
      'static const double rowHeight = AppSizes.flowBlockRow;',
      'padding: i == 0 ? EdgeInsets.zero : Insets.factValueNext,',
      'SizedBox(width: toasts.isEmpty ? 0 : ToastStack.width, child: c),',
      'SizedBox(height: lead > 0 ? AppSizes.heroStacked : h, child: c),',
    ],
  ),
  'raw-type': (
    counted: [
      'style: mono(size: 12),',
      'style: TextStyle(\n  height:\n      1.5,\n),',
      'style: boardText(\n  tracking:\n      -0.28,\n),',
      'letterSpacing:\n    0.72,',
      'final size = 13.0 as FontSize;',
      'height: 1.5 as LineHeight,',
      'final t = x as Tracking;',
    ],
    left: [
      'style: mono(size: FontSizes.sm),',
      'style: TextStyle(\n  height:\n      LineHeights.body,\n),',
      'child: Container(height: 40, child: Text(s, style: mono())),',
    ],
  ),
  'icon-id': (
    counted: [
      "SvgPicture.string(_triangle, width: 18, height: 18),",
      'child: AppIconView(icon, size: 16),',
      'child: AppIconView(\n  icon,\n  size:\n      16,\n),',
      'final s = 16.0 as IconSize;',
      'final String iconName;',
    ],
    left: [
      'child: AppIconView(AppIcon.uiCaution, size: IconSizes.lg),',
      'final IconSize size;',
    ],
  ),
};

/// Trees of files (path to text) for a form no single file shows: with
/// what the tree itself declares and hands on (the carriers of the loose
/// readers, the text constants), the files named in `counted` must be
/// counted by `rule`, each at least once, and those in `left` not at all.
/// With `byTree`, a file of `counted` is counted only because of the
/// tree: alone it is not.
const _trees =
    <
      ({
        String rule,
        Map<String, String> files,
        List<String> counted,
        List<String> left,
        bool byTree,
      })
    >[
      // the readers handed on by an `export` in an excluded folder, called
      // in a file that imports only that folder's file (second audit of
      // #172)
      (
        rule: 'untyped-wire',
        byTree: true,
        left: [],
        files: {
          'business/lib/wyrm/decode/handed.dart':
              "export '../mappers/values.dart';",
          'business/lib/wyrm/mappers/via_export.dart':
              "import '../decode/handed.dart';\nfinal name = text(m['name']);",
          'app/lib/mappers/via_package.dart':
              "import 'package:business/wyrm/decode/handed.dart';\n"
              "final n = integer(m['n']);",
          // through two exports
          'business/lib/wyrm/decode/again.dart': "export 'handed.dart';",
          'business/lib/wyrm/mappers/via_two.dart':
              "import '../decode/again.dart';\nfinal x = number(v);",
        },
        counted: [
          'business/lib/wyrm/mappers/via_export.dart',
          'app/lib/mappers/via_package.dart',
          'business/lib/wyrm/mappers/via_two.dart',
        ],
      ),
      // the readers under a prefix, directly or through a file that hands
      // them on (audit of #172); a prefix of another file is no reader
      (
        rule: 'untyped-wire',
        byTree: false,
        files: {
          'business/lib/wyrm/decode/handed.dart':
              "export '../mappers/values.dart';",
          'business/lib/wyrm/mappers/as_direct.dart':
              "import 'values.dart' as v;\nfinal name = v.text(m['name']);",
          'app/lib/mappers/as_handed.dart':
              "import 'package:business/wyrm/decode/handed.dart' as h;\n"
              "final n = h.integer(m['n']);",
          'business/lib/wyrm/mappers/as_other.dart':
              "import 'package:models/quality.dart' as m;\n"
              "final q = m.text(r);",
          // a prefixed import alone does not open the bare names
          'business/lib/wyrm/mappers/as_own.dart':
              "import 'values.dart' as v;\nString text(String s) => s;\n"
              "final t = text('a');",
        },
        counted: [
          'business/lib/wyrm/mappers/as_direct.dart',
          'app/lib/mappers/as_handed.dart',
        ],
        left: [
          'business/lib/wyrm/mappers/as_other.dart',
          'business/lib/wyrm/mappers/as_own.dart',
        ],
      ),
      // a text constant of another file, imported bare, under a prefix or
      // through an export (audit of #135: `Boundary.of`)
      (
        rule: 'string-case',
        byTree: true,
        files: {
          'business/lib/wyrm/mappers/ids.dart':
              "const blockInputsId = '~in';\nconst blockOutputsId = '~out';",
          'business/lib/wyrm/mappers/all.dart': "export 'ids.dart';",
          'business/lib/wyrm/flow_view/bare.dart':
              "import '../mappers/ids.dart';\n"
              'Side? of(String id) => switch (id) {\n'
              '  blockInputsId => Side.inputs,\n'
              '  _ => null,\n'
              '};',
          'business/lib/wyrm/flow_view/prefixed.dart':
              "import '../mappers/ids.dart' as ids;\n"
              'void f(String id) {\n'
              '  switch (id) {\n'
              '    case ids.blockOutputsId:\n'
              '      break;\n'
              '  }\n'
              '}',
          'app/lib/mappers/exported.dart':
              "import 'package:business/wyrm/mappers/all.dart';\n"
              'Side? of(String id) => switch (id) {\n'
              '  blockInputsId || blockOutputsId => Side.inputs,\n'
              '  _ => null,\n'
              '};',
          // the name of another file's constant, not imported here
          'business/lib/wyrm/flow_view/unrelated.dart':
              'Side? of(Leaf l) => switch (l) {\n'
              '  blockInputsId => Side.inputs,\n'
              '  _ => null,\n'
              '};',
        },
        counted: [
          'business/lib/wyrm/flow_view/bare.dart',
          'business/lib/wyrm/flow_view/prefixed.dart',
          'app/lib/mappers/exported.dart',
        ],
        left: ['business/lib/wyrm/flow_view/unrelated.dart'],
      ),
    ];

/// The files of [_trees] that their rule does not count as it must.
List<String> _failedTrees() {
  final keptCarriers = _wireCarriers;
  final keptConsts = _stringConsts;
  final out = <String>[];
  for (final t in _trees) {
    final rule = _rules.firstWhere((r) => r.name == t.rule);
    _wireCarriers = _carriersOf(t.files);
    _stringConsts = _stringConstsOf(t.files);
    for (final path in t.counted) {
      if (!rule.covers(path) || rule.hits(path, t.files[path]!) == 0) {
        out.add('${rule.name}: not counted: $path');
      }
    }
    for (final path in t.left) {
      if (rule.hits(path, t.files[path]!) != 0) {
        out.add('${rule.name}: counted: $path');
      }
    }
    if (t.byTree) {
      // the same files, with nothing handed on by the tree
      _wireCarriers = const {_wireHelpersPath};
      _stringConsts = const {};
      for (final path in t.counted) {
        if (rule.hits(path, t.files[path]!) != 0) {
          out.add('${rule.name}: counted without the tree: $path');
        }
      }
    }
  }
  _wireCarriers = keptCarriers;
  _stringConsts = keptConsts;
  return out;
}

/// Runs [_probes], [_forms] and [_trees]; the names of the rules that fail
/// them.
List<String> _failedProbes() => [
  ..._failedTrees(),
  for (final e in _probes.entries)
    for (final r in _rules)
      if (r.name == e.key &&
          (r.count(e.value.bad) == 0 || r.count(e.value.good) != 0))
        r.name,
  for (final e in _forms.entries)
    for (final r in _rules)
      if (r.name == e.key) ...[
        for (final s in e.value.counted)
          if (r.count(s) == 0) '${r.name}: not counted: $s',
        for (final s in e.value.left)
          if (r.count(s) != 0) '${r.name}: counted: $s',
      ],
];

/// Callback bodies with two or more dispatches: one intent is one action
/// (rule 9). A callback is a closure passed as an argument — positional or
/// named, `(…) { … }` or `(…) async { … }` after `(`, `,` or `name:` — not a
/// method body, an `if` or a `switch` block (owner decision 2026-11-15).
int _multiDispatch(String text) {
  final c = _code(text);
  final open = RegExp(r'(?:[(,]|\w\s*:)\s*\([^(){};]*\)\s*(?:async\s*)?\{');
  final call = RegExp(r'(?<![\w.])(?:\w+\.)?dispatch\w*(?:<[^>]*>)?\(');
  var n = 0;
  for (final m in open.allMatches(c)) {
    var depth = 1;
    var j = m.end;
    while (j < c.length && depth > 0) {
      final ch = c[j];
      if (ch == '{') {
        depth++;
      } else if (ch == '}') {
        depth--;
      }
      j++;
    }
    final body = c.substring(m.end, j);
    // only the body's own level: a nested callback is counted by itself
    final own = body.replaceAll(RegExp(r'\{[^{}]*\}'), '');
    if (call.allMatches(own).length >= 2) {
      n++;
    }
  }
  return n;
}

const _baselinePath = 'tool/rules_baseline.json';

Map<String, Map<String, int>> _measure() {
  final out = <String, Map<String, int>>{for (final r in _rules) r.name: {}};
  final files = <String, String>{};
  for (final root in ['app/lib', 'business/lib', 'ui/lib', 'models/lib']) {
    final dir = Directory(root);
    if (!dir.existsSync()) {
      continue;
    }
    for (final f in dir.listSync(recursive: true).whereType<File>()) {
      final path = f.path.replaceAll(r'\', '/');
      if (!path.endsWith('.dart') ||
          path.endsWith('.g.dart') ||
          path.endsWith('.freezed.dart') ||
          path.endsWith('.gr.dart') ||
          path.contains('/generated/')) {
        continue;
      }
      files[path] = f.readAsStringSync();
    }
  }
  // every file, the excluded folders of a rule too: an export there hands
  // the readers on to files the rule counts
  _wireCarriers = _carriersOf(files);
  _stringConsts = _stringConstsOf(files);
  for (final e in files.entries) {
    for (final r in _rules) {
      if (r.covers(e.key)) {
        final n = r.hits(e.key, e.value);
        if (n > 0) {
          out[r.name]![e.key] = n;
        }
      }
    }
  }
  return out;
}

Map<String, Map<String, int>> _readBaseline() {
  final f = File(_baselinePath);
  if (!f.existsSync()) {
    return {};
  }
  final raw = jsonDecode(f.readAsStringSync()) as Map<String, dynamic>;
  return {
    for (final e in raw.entries)
      e.key: {
        for (final f in (e.value as Map<String, dynamic>).entries)
          f.key: f.value as int,
      },
  };
}

void _write(Map<String, Map<String, int>> counts) {
  final sorted = {
    for (final r in _rules)
      r.name: Map.fromEntries(
        (counts[r.name] ?? {}).entries.toList()
          ..sort((a, b) => a.key.compareTo(b.key)),
      ),
  };
  File(_baselinePath).writeAsStringSync(
    '${const JsonEncoder.withIndent('  ').convert(sorted)}\n',
  );
}

void main(List<String> args) {
  final probes = _failedProbes();
  if (probes.isNotEmpty) {
    stderr.writeln('studio rules: probes not counted right: $probes');
    exitCode = 1;
    return;
  }
  final now = _measure();
  if (args.contains('--init')) {
    _write(now);
    stdout.writeln('baseline written: $_baselinePath');
    return;
  }
  final base = _readBaseline();
  final over = <String>[];
  final lowered = <String, Map<String, int>>{};
  for (final r in _rules) {
    final b = base[r.name] ?? const {};
    final n = now[r.name]!;
    for (final e in n.entries) {
      final was = b[e.key] ?? 0;
      if (e.value > was) {
        over.add('${r.name}  ${e.key}: ${e.value} (baseline $was)');
      }
    }
    lowered[r.name] = {
      for (final e in b.entries)
        if ((n[e.key] ?? 0) > 0)
          e.key: (n[e.key]! < e.value ? n[e.key]! : e.value),
    };
  }
  if (args.contains('--lower')) {
    if (over.isNotEmpty) {
      stderr.writeln('not lowered: counts above the baseline first');
    } else {
      _write(lowered);
      stdout.writeln('baseline lowered: $_baselinePath');
      return;
    }
  }
  if (over.isEmpty) {
    final total = now.values.fold<int>(
      0,
      (s, m) => s + m.values.fold<int>(0, (a, b) => a + b),
    );
    stdout.writeln('studio rules: no count above the baseline ($total left)');
    return;
  }
  stderr
    ..writeln('studio rules: counts above the baseline')
    ..writeln('(see .claude/skills/studio-rules/SKILL.md)')
    ..writeAll(over.map((o) => '  $o\n'));
  exitCode = 1;
}
