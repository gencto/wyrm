import 'package:freezed_annotation/freezed_annotation.dart';

part 'config_closed.freezed.dart';

/// A broker on the way to an install target that does not take config
/// changes from the broker above it: its
/// `sys/upstream/<upstream>/allow_config` is false (ADR 0018). Its router
/// drops a config call from above, so the call would end as
/// `timeout: no reply`.
@freezed
abstract class ConfigClosed with _$ConfigClosed {
  const factory ConfigClosed({
    /// The broker that does not take them.
    required String site,

    /// The broker right above it, whose calls it drops.
    required String upstream,
  }) = _ConfigClosed;
}
