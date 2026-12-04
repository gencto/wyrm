import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/catalog_category.dart';
import 'package:models/link_direction.dart';
import 'package:models/output_row.dart';
import 'package:models/plain_value.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'decoded.dart';
import 'live_leaves.dart';

const _shape = 'output row';

/// The id of the output link built into the broker (`downstream/uplink`,
/// ADR 0035): it shows the leaves per target, one level down.
const uplinkLink = 'uplink';

/// The rows of `attr.outputs` of `sys/upstream` (ADR 0056), in the
/// broker's order; null when the broker sends none (built before ADR 0056,
/// or a reader without the meta). A row that is not one is left out **and
/// logged** with its field.
IList<OutputRow>? outputRowsOf(Map<String, Value>? attr) {
  final rows = attr?['outputs'];
  if (rows is! VArray) {
    return null;
  }
  return [
    for (final r in rows.v) ?outputRowOf(r).orWarn('attr.outputs'),
  ].lock;
}

/// One row of `attr.outputs`: `{link, driver, builtin, title, category,
/// direction}`. A row without a `link`, with a field of another type, or
/// whose direction is not one that leaves the site (`out`, `both`) is
/// [Invalid].
Decoded<OutputRow> outputRowOf(Value r) {
  if (r is! VMap) {
    return const Invalid(_shape, '', 'not a map');
  }
  String? textAt(String k) => switch (r.v[k]) {
    null || VNull() => '',
    VStr(:final v) => v.trim(),
    _ => null,
  };
  final link = textAt('link');
  if (link == null || link.isEmpty) {
    return const Invalid(_shape, 'link', 'missing');
  }
  final builtin = switch (r.v['builtin']) {
    null || VNull() => false,
    VBool(:final v) => v,
    _ => null,
  };
  if (builtin == null) {
    return const Invalid(_shape, 'builtin', 'not a bool');
  }
  final driver = textAt('driver');
  final title = textAt('title');
  final category = textAt('category');
  final direction = textAt('direction');
  for (final (field, value) in [
    ('driver', driver),
    ('title', title),
    ('category', category),
    ('direction', direction),
  ]) {
    if (value == null) {
      return Invalid(_shape, field, 'not a text');
    }
  }
  final leaves = switch (LinkDirection.fromWire(direction!)) {
    final d? when d.leaves => d,
    _ => null,
  };
  if (leaves == null) {
    return const Invalid(_shape, 'direction', 'not out or both');
  }
  return Valid(
    OutputRow(
      link: link,
      driver: driver!,
      builtin: builtin,
      title: title!,
      category: category!.isEmpty ? null : CatalogCategory.of(category),
      direction: leaves,
    ),
  );
}

/// An output's `last_sent` (ADR 0056): the UTC text of its last delivery,
/// `YYYY-MM-DDTHH:MM:SSZ`; null before the first, or when no value came.
Decoded<DateTime?> lastSentSampleOf(PlainValue? v) => switch (v) {
  null || PlainValueNothing() => const Valid(null),
  PlainValueText(:final text) when text.isEmpty => const Valid(null),
  PlainValueText(:final text) => switch (DateTime.tryParse(text)) {
    final t? when t.isUtc => Valid(t),
    _ => const Invalid('output', 'last_sent', 'not a UTC time'),
  },
  _ => const Invalid('output', 'last_sent', 'not a text'),
};

/// An output's `backlog` (ADR 0056): what waits to be sent, a whole
/// number; null when the link does not say.
Decoded<int?> backlogSampleOf(PlainValue? v) => switch (v) {
  null || PlainValueNothing() => const Valid(null),
  PlainValueNumber(:final value) when value >= 0 && value == value.floor() =>
    Valid(value.toInt()),
  _ => const Invalid('output', 'backlog', 'not a whole number'),
};

/// Records [v], the live value of the output leaf [leaf], at [where] when
/// it is not of its shape: where the value arrives (`warnUnreadLive`), so
/// Sites reads it with no record.
void recordOutputLeaf(OutputLeaf leaf, PlainValue? v, String where) =>
    switch (leaf) {
      OutputLeaf.status ||
      OutputLeaf.error => outputWordsSampleOf(v, leaf.wire).record(where),
      OutputLeaf.lastSent => lastSentSampleOf(v).record(where),
      OutputLeaf.backlog => backlogSampleOf(v).record(where),
    };

/// An output's `status` or `error` ([field]): the link's own words; null
/// when it gives none.
Decoded<String?> outputWordsSampleOf(PlainValue? v, String field) =>
    switch (v) {
      null || PlainValueNothing() => const Valid(null),
      PlainValueText(:final text) => Valid(text.isEmpty ? null : text),
      _ => Invalid('output', field, 'not a text'),
    };
