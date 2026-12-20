import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/grant.dart';
import 'package:wyrm_client/wyrm_client.dart' hide Grant;

import 'decoded.dart';

const _shape = 'link grant';

/// What a link may reach outside its own branch, as `sys/links/<id>` says
/// it to an administrator (`attr.grants`: one `{path, level}` per grant,
/// `{site}` as the broker stores it; ADR 0013). The attribute is absent
/// when the link has none: an empty list. A row that is not one is
/// [Invalid], with its field.
Decoded<IList<Grant>> linkGrantsOf(Map<String, Value>? attr) {
  final rows = attr?['grants'];
  if (rows == null || rows is VNull) {
    return const Valid(IListConst([]));
  }
  if (rows is! VArray) {
    return const Invalid(_shape, 'grants', 'not a list');
  }
  final out = <Grant>[];
  for (final r in rows.v) {
    if (r is! VMap) {
      return const Invalid(_shape, '', 'not a map');
    }
    final path = switch (r.v['path']) {
      VStr(:final v) when v.isNotEmpty => v,
      _ => null,
    };
    if (path == null) {
      return const Invalid(_shape, 'path', 'not a text');
    }
    final level = switch (r.v['level']) {
      VStr(:final v) => Perm.fromWire(v),
      _ => null,
    };
    if (level == null) {
      return const Invalid(_shape, 'level', 'not a level');
    }
    out.add(Grant(key: path, level: level));
  }
  return Valid(out.lock);
}
