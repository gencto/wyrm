import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';
import 'package:models/live_value.dart';

part 'live_state.freezed.dart';

@freezed
abstract class LiveState with _$LiveState {
  const factory LiveState({
    @Default(IMapConst({})) IMap<String, LiveValue> values,
    @Default(IMapConst({})) IMap<String, int> watched,
    @Default(IMapConst({})) IMap<String, String> failed,
    @Default(IMapConst({})) IMap<String, int> lists,

    /// The keys of [values] that came from the answer cache and no sample
    /// has confirmed yet: shown stale (docs/design/specs/offline.md §3).
    @Default(ISetConst({})) ISet<String> restored,
  }) = _LiveState;
}
