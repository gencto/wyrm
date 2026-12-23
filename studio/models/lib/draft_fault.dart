import 'package:freezed_annotation/freezed_annotation.dart';

import 'view_check_level.dart';

part 'draft_fault.freezed.dart';

/// One thing wrong with a draft, said the same to the person and to the
/// author ([text] is English, as the checks of a view are).
@freezed
abstract class DraftFault with _$DraftFault {
  const factory DraftFault({
    /// [ViewCheckLevel.bad]: the draft cannot be accepted.
    required ViewCheckLevel level,
    required String text,

    /// The change it is in, from 0; null: the draft as a whole.
    int? change,

    /// The field of the draft (`changes[0].base`), when it did not read.
    String? at,

    /// The part of the page and the key it is about, if any.
    String? part,
    String? key,
  }) = _DraftFault;
}
