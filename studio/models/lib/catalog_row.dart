import 'package:freezed_annotation/freezed_annotation.dart';

import 'catalog_form.dart';
import 'link_direction.dart';

part 'catalog_row.freezed.dart';

/// One row of `attr.catalog` on `sys/links` (ADR 0043 §7): what the broker
/// says of one item of its `install` / `install_repo` choices. An empty
/// text is a field the broker left out; a null [form] too.
@freezed
abstract class CatalogRow with _$CatalogRow {
  const factory CatalogRow({
    /// `driver:<code>` or `package:<code>`.
    required String id,
    @Default('') String title,
    @Default('') String summary,
    @Default('') String category,
    @Default('') String version,
    CatalogForm? form,

    /// Where its data goes (ADR 0056), from its category; null when the
    /// broker sent none (built before ADR 0056) or a word Studio does not
    /// know.
    LinkDirection? direction,
    @Default(false) bool official,
  }) = _CatalogRow;
}
