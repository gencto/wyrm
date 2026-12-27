import 'package:freezed_annotation/freezed_annotation.dart';

part 'known_broker.freezed.dart';

/// What a log-in taught Studio of a broker, kept by the origin of its main
/// gateway (docs/design/specs/login.md §3.1): its site, and its second
/// address behind Cloudflare Tunnel.
@freezed
abstract class KnownBroker with _$KnownBroker {
  const factory KnownBroker({
    /// The site the gateway serves.
    required String site,

    /// `https://<name>` of the same gateway from the internet (ADR 0080),
    /// as a session on it said; null without a tunnel.
    String? tunnel,

    /// [tunnel] is this broker for certain: a session of the main gateway
    /// was good there too. Until then it is only one more way to this
    /// broker, and what Studio keeps under that address stays its own.
    @Default(false) bool proven,

    /// When a log-in last succeeded, seconds since the Unix epoch.
    @Default(0) int at,
  }) = _KnownBroker;
}
