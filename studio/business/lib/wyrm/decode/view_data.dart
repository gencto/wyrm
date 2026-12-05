import 'package:wyrm_client/wyrm_client.dart';

import '../mappers/values.dart';

// What the view bridge writes into a surface's data model
// (docs/design/specs/genui-views.md §3.1, §8 Q2): genui's data model is one
// JSON tree, so a live value is written there as plain JSON, and a key's
// unit and decimals as read from its `~meta`.

/// [v] as the data model of a surface holds it: plain JSON (bytes as
/// bytes).
Object? viewDataOf(Value? v) => toDart(v);

/// The unit and the decimals of a key's `~meta`, which a part falls back
/// to when the document names none.
final class ViewMeta {
  const ViewMeta({this.unit, this.decimals});

  final String? unit;

  /// The node's `precision`.
  final int? decimals;

  @override
  bool operator ==(Object other) =>
      other is ViewMeta && other.unit == unit && other.decimals == decimals;

  @override
  int get hashCode => Object.hash(unit, decimals);
}

/// [m] read for a view: its unit and its `precision` attribute.
ViewMeta viewMetaOf(NodeMeta m) => ViewMeta(
  unit: m.unit?.toString(),
  decimals: integer(attrOf(m, 'precision')),
);
