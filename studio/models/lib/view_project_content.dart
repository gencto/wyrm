import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';

part 'view_project_content.freezed.dart';

/// A view project as Studio keeps it (docs/studio.md §7.9): the manifest
/// and the A2UI documents its pages name, by file name.
@freezed
abstract class ViewProjectContent with _$ViewProjectContent {
  const factory ViewProjectContent({
    /// The manifest's `id`.
    required String id,

    /// The manifest's `title`.
    required String title,

    /// The file name of the manifest among [docs].
    required String manifest,

    /// File name → its text: the manifest and every page's JSONL.
    required IMap<String, String> docs,
  }) = _ViewProjectContent;
}
