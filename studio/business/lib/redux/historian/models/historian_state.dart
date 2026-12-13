import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';
import 'package:models/hist_detail.dart';
import 'package:models/hist_point.dart';
import 'package:models/hist_window.dart';
import 'package:models/live_set.dart';
import 'package:models/trend_range.dart';
import 'package:models/watch_group.dart';

part 'historian_state.freezed.dart';

@freezed
abstract class HistorianState with _$HistorianState {
  const factory HistorianState({
    @Default(IListConst([])) IList<WatchGroup> groups,
    String? selected,
    @Default(TrendRange.day) TrendRange range,
    @Default(IMapConst({})) IMap<String, IList<HistPoint>> series,
    @Default(IMapConst({})) IMap<String, String> stats,
    @Default(IListConst([])) IList<String> points,
    LiveSet? follow,
    HistWindow? window,
    HistDetail? detail,
    @Default(IMapConst({})) IMap<String, IList<HistPoint>> low,
    @Default(IMapConst({})) IMap<String, IList<HistPoint>> high,
    @Default(ISetConst({})) ISet<String> hidden,
    @Default(0) int trendGen,
    DateTime? seriesAt,
    @Default(IListConst([])) IList<String> readable,
    @Default(false) bool readableCapped,
  }) = _HistorianState;
}
