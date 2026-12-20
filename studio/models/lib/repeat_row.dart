import 'package:freezed_annotation/freezed_annotation.dart';

part 'repeat_row.freezed.dart';

/// One instance of a repeated step (spec 06 0.2.44: an item of
/// `repeated.<step>.rows`): the row number it runs for (from 0), its own
/// step (`<repeat>/<row>/<id>`, in `steps`) and the label the repeat's
/// `key` column gives it. A label only names the row; two rows may share
/// one.
@freezed
abstract class RepeatRow with _$RepeatRow {
  const factory RepeatRow({
    required int row,
    required String step,
    String? label,
  }) = _RepeatRow;
}
