import 'dart:convert';

import 'package:crypto/crypto.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/draft.dart';
import 'package:models/draft_change.dart';
import 'package:models/draft_fault.dart';
import 'package:models/json_value.dart';

import 'artifact_decl.dart';
import 'view_project.dart';

// A draft (ADR 0058, amendment 2) as its author sends it: JSON of the
// schema `contracts/studio/draft.schema.json`, read here once into a
// [Draft], and written back for Studio's store. The examples of
// `contracts/studio/drafts.json` say what reads and what does not.

/// The most changes one draft holds.
const maxDraftChanges = 16;

/// The largest texts of a draft, in bytes of UTF-8.
const int maxDraftPage = 256 * 1024;
const int maxDraftFlow = 256 * 1024;
const int maxDraftArtifact = 1024 * 1024;
const int maxDraftBytes = 2 * 1024 * 1024;

/// What a change names as its `base`: the SHA-256 of the document's
/// [text], hex.
String documentHash(String text) =>
    sha256.convert(utf8.encode(text)).toString();

/// What [draftOf] read.
sealed class DraftRead {
  const DraftRead();
}

/// The text is a draft of the right shape; whether its pages and keys are
/// right is for the checks.
final class DraftReadable extends DraftRead {
  const DraftReadable(this.draft);

  final Draft draft;
}

/// The text is no draft: every field at fault, each with its place.
final class DraftUnreadable extends DraftRead {
  const DraftUnreadable(this.faults);

  final IList<DraftFault> faults;
}

/// Reads the JSON [text] of a draft.
///
/// [kept]: the text is Studio's own ([draftText]) of a draft it took. The
/// bound of the whole is of what an author sends; Studio writes the same
/// draft in its own words (a number, a field left out), which may be a few
/// bytes longer, and a draft that was taken must read again. Every part
/// keeps its own bound.
DraftRead draftOf(String text, {bool kept = false}) {
  if (!kept && utf8.encode(text).length > maxDraftBytes) {
    return _none('', 'over ${maxDraftBytes >> 20} MiB in all');
  }
  final JsonValue json;
  try {
    json = JsonValue.of(jsonDecode(text));
  } on FormatException catch (e) {
    return _none('', 'not JSON: ${e.message}');
  } on JsonTooDeep catch (e) {
    return _none('', '$e');
  }
  return draftOfJson(json);
}

/// Reads a draft already decoded (the arguments of a tool).
DraftRead draftOfJson(JsonValue json) {
  final faults = <DraftFault>[];
  _finite(json, '', faults);
  if (faults.isNotEmpty) {
    // such a number has no JSON: nothing of the draft is written again
    return DraftUnreadable(faults.lock);
  }
  final r = _Fields.of(json, '', null, faults);
  final draft = r == null ? null : _draft(r, faults);
  return draft == null || faults.isNotEmpty
      ? DraftUnreadable(faults.lock)
      : DraftReadable(draft);
}

/// The most numbers that are not finite one answer names.
const _maxNotFinite = 8;

final _inChange = RegExp(r'^changes\[(\d+)\]');

/// Notes every number of [v] (at [at]) that is not finite: `1e999` reads as
/// infinity, which JSON cannot write, so the draft could be neither checked
/// nor kept.
void _finite(JsonValue v, String at, List<DraftFault> faults) {
  if (faults.length >= _maxNotFinite) {
    return;
  }
  switch (v) {
    case JsonNumber(:final value) when !value.isFinite:
      final change = _inChange.firstMatch(at)?[1];
      faults.add(
        _fault(
          at,
          'no finite number',
          change == null ? null : int.tryParse(change),
        ),
      );
    case JsonMap(:final fields):
      for (final MapEntry(:key, :value) in fields.entries) {
        _finite(value, at.isEmpty ? key : '$at.$key', faults);
      }
    case JsonList(:final items):
      for (final (i, item) in items.indexed) {
        _finite(item, '$at[$i]', faults);
      }
    case JsonNull() || JsonBool() || JsonText() || JsonNumber():
      break;
  }
}

/// [d] as the JSON [draftOf] reads.
String draftText(Draft d) => jsonEncode({
  'title': d.title,
  'why': ?d.why,
  'project': ?d.project,
  'changes': [for (final c in d.changes) _changeJson(c)],
});

Map<String, Object?> _changeJson(DraftChange c) => switch (c) {
  final ProjectDraftChange c => {
    'kind': 'project',
    'base': c.base,
    'title': ?c.title,
    'description': ?c.description,
    'tags': ?c.tags?.unlock,
    'style': ?c.style,
    'home': ?c.home,
    'nav': ?c.nav?.raw,
  },
  final PageDraftChange c => {
    'kind': 'page',
    'page': c.page,
    'base': c.base,
    'title': c.title,
    'doc': [
      for (final line in const LineSplitter().convert(c.doc)) jsonDecode(line),
    ],
  },
  final ArtifactDraftChange c => {
    'kind': 'artifact',
    'file': c.file,
    'base': c.base,
    'title': c.title,
    'html': c.html,
    'reads': c.reads.unlock,
    // as an author leaves them out: nothing is written that was not sent
    if (c.writes.isNotEmpty) 'writes': c.writes.unlock,
    if (c.queries.isNotEmpty) 'queries': c.queries.unlock,
  },
  final FlowDraftChange c => {
    'kind': 'flow',
    'id': c.id,
    'base': c.base,
    'def': c.def.raw,
  },
};

DraftUnreadable _none(String at, String why) =>
    DraftUnreadable([_fault(at, why, null)].lock);

DraftFault _fault(String at, String why, int? change) => DraftFault(
  level: .bad,
  text: at.isEmpty ? 'The draft is $why.' : '`$at` is $why.',
  at: at,
  change: change,
);

final _id = RegExp(r'^[A-Za-z0-9._-]{1,64}$');
final _file = RegExp(r'^[A-Za-z0-9_-]{1,59}\.html$');
final _hash = RegExp(r'^[0-9a-f]{64}$');

Draft? _draft(_Fields r, List<DraftFault> faults) {
  r.only(const {'title', 'why', 'project', 'changes'});
  final title = r.text('title', max: 80, min: 1);
  final why = r.textOr('why', max: 300);
  final project = r.textOr('project', like: _id);
  final list = r.list('changes');
  if (list == null) {
    return null;
  }
  if (list.items.isEmpty || list.items.length > maxDraftChanges) {
    r.bad('changes', 'empty or over $maxDraftChanges');
    return null;
  }
  final changes = <DraftChange>[];
  final seen = <String>{};
  for (final (i, json) in list.items.indexed) {
    final at = 'changes[$i]';
    final f = _Fields.of(json, at, i, faults);
    final c = f == null ? null : _change(f);
    if (f == null || c == null) {
      continue;
    }
    changes.add(c);
    switch (c) {
      case ProjectDraftChange():
        if (!seen.add('project')) {
          f.badWhole('a second change of the project');
        }
      case PageDraftChange(:final page):
        if (!seen.add('page $page')) {
          f.bad('page', 'changed twice in this draft');
        }
      case ArtifactDraftChange(:final file):
        if (!seen.add('file $file')) {
          f.bad('file', 'changed twice in this draft');
        }
      case FlowDraftChange():
        if (list.items.length > 1) {
          f.badWhole('a flow beside another change; send it alone');
        } else if (project != null) {
          r.bad('project', 'given with a flow, which is of no project');
        }
    }
  }
  if (faults.isEmpty && project == null && changes.first is! FlowDraftChange) {
    r.bad('project', 'missing');
  }
  return title == null || faults.isNotEmpty
      ? null
      : Draft(
          title: title,
          why: why,
          project: project,
          changes: changes.lock,
        );
}

DraftChange? _change(_Fields f) => switch (f.text('kind')) {
  'project' => _project(f),
  'page' => _page(f),
  'artifact' => _artifact(f),
  'flow' => _flow(f),
  null => null,
  _ => f.none('kind', 'none of project, page, artifact, flow'),
};

DraftChange? _project(_Fields f) {
  f.only(const {
    'kind',
    'base',
    'title',
    'description',
    'tags',
    'style',
    'home',
    'nav',
  });
  final base = f.base();
  final nav = f.has('nav') ? f.list('nav', max: 64) : null;
  if (nav != null && !readsAsViewNav(nav.raw)) {
    f.bad('nav', 'no menu: an item is {page, each?} or {label, children}');
  }
  return DraftChange.project(
    base: base,
    title: f.textOr('title', max: 80),
    description: f.textOr('description', max: 500),
    tags: f.has('tags') ? f.texts('tags', max: 8, each: 32) : null,
    style: f.textOr('style', max: 64),
    home: f.textOr('home', like: _id),
    nav: nav,
  );
}

DraftChange? _page(_Fields f) {
  f.only(const {'kind', 'page', 'base', 'title', 'doc'});
  final page = f.text('page', like: _id);
  final base = f.base();
  final title = f.text('title', max: 80);
  final doc = f.list('doc');
  if (doc == null) {
    return null;
  }
  if (doc.items.isEmpty) {
    return f.none('doc', 'empty');
  }
  for (final (i, m) in doc.items.indexed) {
    if (m is! JsonMap) {
      return f.none('doc[$i]', 'no object');
    }
  }
  final text = '${[for (final m in doc.items) jsonEncode(m.raw)].join('\n')}\n';
  f.fits('doc', text, maxDraftPage);
  return page == null || title == null
      ? null
      : DraftChange.page(
          page: page,
          base: base,
          title: title,
          // no draft gives an HTML page the permission to write
          doc: withoutPermissions(text),
        );
}

DraftChange? _artifact(_Fields f) {
  f.only(const {
    'kind',
    'file',
    'base',
    'title',
    'html',
    'reads',
    'writes',
    'queries',
  });
  final file = f.text('file', like: _file);
  final base = f.base();
  final title = f.text('title', max: 80);
  final html = f.text('html');
  final reads = f.texts('reads', max: 256, each: 512);
  IList<String> or(String name) => f.has(name)
      ? f.texts(name, max: 256, each: 512) ?? const IListConst([])
      : const IListConst([]);
  final (writes, queries) = (or('writes'), or('queries'));
  if (html != null) {
    f.fits('html', html, maxDraftArtifact);
  }
  return file == null || title == null || html == null || reads == null
      ? null
      : DraftChange.artifact(
          file: file,
          base: base,
          title: title,
          html: html,
          reads: reads,
          writes: writes,
          queries: queries,
        );
}

DraftChange? _flow(_Fields f) {
  f.only(const {'kind', 'id', 'base', 'def'});
  final id = f.text('id', like: _id);
  final base = f.version();
  switch (f.field('def')) {
    case final JsonMap def:
      f.fits('def', jsonEncode(def.raw), maxDraftFlow);
      return id == null ? null : DraftChange.flow(id: id, base: base, def: def);
    case null:
      return f.none('def', 'missing');
    default:
      return f.none('def', 'no object');
  }
}

/// The fields of one object of the draft. Every reader returns null for a
/// field that does not read and writes the fault with its place, so one
/// answer names everything that is wrong.
final class _Fields {
  _Fields(this._json, this._at, this._change, this._faults);

  static _Fields? of(
    JsonValue json,
    String at,
    int? change,
    List<DraftFault> faults,
  ) {
    if (json is JsonMap) {
      return _Fields(json, at, change, faults);
    }
    faults.add(_fault(at, 'no object', change));
    return null;
  }

  final JsonMap _json;
  final String _at;
  final int? _change;
  final List<DraftFault> _faults;

  String _place(String name) => _at.isEmpty ? name : '$_at.$name';

  /// Notes [name] as [why].
  void bad(String name, String why) =>
      _faults.add(_fault(_place(name), why, _change));

  /// [bad], and null as what was read.
  T? none<T>(String name, String why) {
    bad(name, why);
    return null;
  }

  /// Notes the object itself as [why].
  void badWhole(String why) => _faults.add(_fault(_at, why, _change));

  bool has(String name) => _json.fields.containsKey(name);

  JsonValue? field(String name) => _json.fields[name];

  void only(Set<String> names) {
    for (final k in _json.fields.keys) {
      if (!names.contains(k)) {
        bad(k, 'not a field of a draft');
      }
    }
  }

  String? text(String name, {int? max, int min = 0, RegExp? like}) => has(name)
      ? textOr(name, max: max, min: min, like: like)
      : none(name, 'missing');

  String? textOr(String name, {int? max, int min = 0, RegExp? like}) {
    switch (field(name)) {
      case null:
        return null;
      case JsonText(:final text):
        final n = text.runes.length;
        if (n < min) {
          return none(name, 'empty');
        }
        if (max != null && n > max) {
          return none(name, 'over $max characters');
        }
        return like == null || like.hasMatch(text)
            ? text
            : none(name, 'not of the form ${like.pattern}');
      default:
        return none(name, 'no text');
    }
  }

  JsonList? list(String name, {int? max}) => switch (field(name)) {
    null => none(name, 'missing'),
    final JsonList l when max != null && l.items.length > max => none(
      name,
      'over $max items',
    ),
    final JsonList l => l,
    _ => none(name, 'no list'),
  };

  IList<String>? texts(String name, {required int max, required int each}) {
    final l = list(name, max: max);
    if (l == null) {
      return null;
    }
    final out = <String>[];
    for (final (i, v) in l.items.indexed) {
      switch (v) {
        case JsonText(:final text) when text.runes.length <= each:
          out.add(text);
        default:
          return none('$name[$i]', 'no text of at most $each characters');
      }
    }
    return out.lock;
  }

  String? base() => switch (field('base')) {
    JsonNull() => null,
    JsonText(:final text) when _hash.hasMatch(text) => text,
    null => none('base', 'missing (null for something new)'),
    _ => none('base', 'no hash: read the document to its end to get it'),
  };

  int? version() => switch (field('base')) {
    JsonNumber(:final int value) when value >= 1 => value,
    JsonNull() => null,
    null => none('base', 'missing (null for a new flow)'),
    _ => none('base', 'no version'),
  };

  void fits(String name, String text, int max) {
    if (utf8.encode(text).length > max) {
      bad(name, 'over ${max >> 10} KiB');
    }
  }
}
