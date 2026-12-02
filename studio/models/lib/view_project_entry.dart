import 'package:freezed_annotation/freezed_annotation.dart';

part 'view_project_entry.freezed.dart';

/// A view project kept by Studio (docs/studio.md §7.9): what lists name it
/// (the tray's menu), without its documents.
@freezed
abstract class ViewProjectEntry with _$ViewProjectEntry {
  const factory ViewProjectEntry({
    /// The manifest's `id`.
    required String id,

    /// The manifest's `title`.
    required String title,

    /// When Studio first kept it (UTC). Saving it again keeps this.
    required DateTime created,
  }) = _ViewProjectEntry;
}
