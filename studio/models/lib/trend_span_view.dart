import 'package:freezed_annotation/freezed_annotation.dart';

part 'trend_span_view.freezed.dart';

/// The range and window of a trend (µs since the epoch): the range its
/// rows cover, the window drawn on it, the narrowest window it may be
/// zoomed to, and whether the window follows now.
@freezed
abstract class TrendSpanView with _$TrendSpanView {
  const factory TrendSpanView({
    required int rangeStart,
    required int rangeEnd,
    required int windowStart,
    required int windowEnd,
    required int minWindow,
    required bool following,
  }) = _TrendSpanView;
}
