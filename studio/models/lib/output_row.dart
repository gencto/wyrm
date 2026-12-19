import 'package:freezed_annotation/freezed_annotation.dart';

import 'catalog_category.dart';
import 'link_direction.dart';

part 'output_row.freezed.dart';

/// One row of `attr.outputs` on `sys/upstream` (ADR 0056): a link whose
/// data leaves the site. Its state is not in the row: it is read from the
/// link's own `sys/links/<id>` and from its node.
@freezed
abstract class OutputRow with _$OutputRow {
  const factory OutputRow({
    /// The link id: its tree is `downstream/<link>`.
    required String link,

    /// Its driver (`pkg:<name>` for a package).
    @Default('') String driver,

    /// The broker's title of it; empty when it has none (`ui` then names
    /// the output by its link).
    @Default('') String title,

    /// Its category; null when the broker named none.
    CatalogCategory? category,

    /// `out` or `both`.
    @Default(LinkDirection.out) LinkDirection direction,
  }) = _OutputRow;
}
