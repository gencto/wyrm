import 'package:freezed_annotation/freezed_annotation.dart';

import 'view_sample.dart';

part 'view_origin.freezed.dart';

/// Where the document the views lab shows comes from: one of its samples,
/// JSONL pasted into it, or a project Studio keeps (docs/studio.md §7.9).
@freezed
sealed class ViewOrigin with _$ViewOrigin {
  /// A sample of the lab.
  const factory ViewOrigin.sample(ViewSample sample) = ViewOriginSample;

  /// JSONL pasted into the lab.
  const factory ViewOrigin.pasted() = ViewOriginPasted;

  /// A kept project, by its [id], in a preview window.
  const factory ViewOrigin.kept(String id) = ViewOriginKept;
}
