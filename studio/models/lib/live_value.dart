import 'package:freezed_annotation/freezed_annotation.dart';

import 'plain_value.dart';
import 'quality.dart';

part 'live_value.freezed.dart';

@freezed
abstract class LiveValue with _$LiveValue {
  /// The last sample of a subscribed key.
  const factory LiveValue({
    required DateTime time,

    /// The value, typed once where the sample enters (a wire value of
    /// `subscribe`, a port's value of the flow engine).
    @Default(PlainValue.nothing()) PlainValue value,
    @Default(Quality.good) Quality quality,
  }) = _LiveValue;
}
