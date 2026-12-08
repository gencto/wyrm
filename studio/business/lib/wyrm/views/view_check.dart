import 'package:models/grant.dart';
import 'package:models/json_value.dart';
import 'package:models/view_action_kind.dart';
import 'package:models/view_check.dart';
import 'package:models/view_check_level.dart';
import 'package:models/view_key_state.dart';
import 'package:wyrm_client/wyrm_client.dart' show Perm, Status;

import '../decode/view_doc.dart';
import '../decode/view_schema.dart';
import 'view_project.dart';

/// Checks [doc] before and while it is shown (genui-views.md §4): every part
/// in [catalog] (part name → the JSON schema of its properties) and valid
/// against its schema, every key in [tree] (key → what the broker said of
/// its meta; a key not in it is not answered yet), read right on each key
/// and write right on each action target by [grants].
///
/// A schema is checked strictly: a property the schema does not name is
/// refused, which is how a colour, a font or a pixel size in a document
/// fails (§3.2). genui's own validation lets such properties through
/// (`CatalogItem.dataSchema` forces `additionalProperties: true`).
List<ViewCheck> checkView(
  ViewDoc doc,
  Map<String, JsonMap> catalog,
  Map<String, ViewKeyState> tree,
  List<Grant> grants,
) {
  final out = <ViewCheck>[];
  void bad(String text, {String? part, String? key}) => out.add(
    ViewCheck(level: ViewCheckLevel.bad, text: text, part: part, key: key),
  );
  void warn(String text, {String? part, String? key}) => out.add(
    ViewCheck(level: ViewCheckLevel.warn, text: text, part: part, key: key),
  );
  void ok(String text) =>
      out.add(ViewCheck(level: ViewCheckLevel.ok, text: text));

  for (final f in doc.faults) {
    bad(f);
  }
  if (doc.surfaceId == null) {
    bad('The document creates no surface.');
    return out;
  }
  if (doc.catalogId != viewCatalogId) {
    bad('The catalog is `${doc.catalogId}`; Studio draws `$viewCatalogId`.');
  }
  if (doc.theme) {
    warn('`createSurface.theme` is ignored: colours come from the theme.');
  }
  if (!doc.components.containsKey('root')) {
    bad('There is no component `root`.');
    return out;
  }

  final b = bindingsOf(doc);
  var parts = 0;
  for (final MapEntry(key: id, value: c) in doc.components.entries) {
    final type = partTypeOf(c);
    if (!b.reached.contains(id)) {
      warn('`$id` is not reached from `root`.', part: id);
      continue;
    }
    final schema = type == null ? null : catalog[type];
    if (type == null || schema == null) {
      warn(
        '`${partTypeText(c)}` is not in the catalog: a placeholder is drawn.',
        part: id,
      );
      continue;
    }
    final errors = partErrors(c, schema);
    if (errors.isEmpty) {
      parts++;
    }
    for (final e in errors) {
      bad('$type `$id`: $e', part: id);
    }
    for (final child in childIdsOf(c)) {
      if (!doc.components.containsKey(child)) {
        bad('`$id` names the child `$child`, which is not defined.', part: id);
      }
    }
  }
  for (final e in b.faults.entries) {
    bad(e.value, part: e.key);
  }
  if (parts > 0) {
    ok('Parts in the catalog and valid: $parts.');
  }

  var readable = 0;
  for (final key in b.read.toList()..sort()) {
    switch (tree[key]) {
      case null:
        break;
      case ViewKeyStateOk():
        if (levelOn(key, grants) < Perm.read) {
          bad('You may not read `$key`.', key: key);
        } else {
          readable++;
        }
      case ViewKeyStateRefused(:final status)
          when status.known == Status.notFound:
        bad('`$key` does not exist.', key: key);
      case ViewKeyStateRefused(:final status)
          when status.known == Status.permissionDenied:
        bad('You may not read `$key`.', key: key);
      case ViewKeyStateRefused(:final status):
        warn('`$key` did not answer (${status.name}).', key: key);
      case ViewKeyStateFailed():
        warn('`$key` did not answer (failed).', key: key);
    }
  }
  if (readable > 0) {
    ok('Keys that exist and that you may read: $readable.');
  }

  var writable = 0;
  for (final a in b.actions) {
    final kind = a.kind;
    if (kind == null) {
      bad('The action `${a.name}` is not one Studio runs.', part: a.part);
      continue;
    }
    final key = a.key;
    if (kind == ViewActionKind.open || key == null) {
      continue;
    }
    if (levelOn(key, grants) < Perm.write) {
      bad(
        '`${a.part}` writes `$key`; you have no write right on it.',
        part: a.part,
        key: key,
      );
    } else {
      writable++;
    }
  }
  for (final t in b.templates) {
    for (final rel in t.targets) {
      final key = rel.isEmpty ? '${t.listKey}/*' : '${t.listKey}/*/$rel';
      if (levelOn('${t.listKey}/x${rel.isEmpty ? '' : '/$rel'}', grants) <
          Perm.write) {
        bad(
          '`${t.component}` writes `$key`; you have no write right on it.',
          part: t.component,
          key: key,
        );
      } else {
        writable++;
      }
    }
  }
  if (writable > 0) {
    ok('Action targets you may write: $writable.');
  }
  return out;
}
