import 'package:freezed_annotation/freezed_annotation.dart';

part 'view_version_entry.freezed.dart';

/// One published version of a view project
/// (docs/design/specs/views-builder.md): a copy of its documents, kept for
/// good; viewers and kiosks show the last one.
@freezed
abstract class ViewVersionEntry with _$ViewVersionEntry {
  const factory ViewVersionEntry({
    /// 1, 2, …: it grows by one with each publish.
    required int number,

    /// Who published it (the gateway user's name).
    required String who,

    /// When (UTC).
    required DateTime published,
  }) = _ViewVersionEntry;
}
