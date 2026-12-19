import 'package:freezed_annotation/freezed_annotation.dart';

import 'view_check_level.dart';

part 'view_check.freezed.dart';

/// One line of the Checks tab of a view (docs/design/specs/genui-views.md
/// §4): what was checked and how it came out.
@freezed
abstract class ViewCheck with _$ViewCheck {
  const factory ViewCheck({
    /// How it came out.
    required ViewCheckLevel level,

    /// The sentence shown.
    required String text,

    /// The component the line is about, if one.
    String? part,

    /// The key the line is about, if one.
    String? key,
  }) = _ViewCheck;
}
