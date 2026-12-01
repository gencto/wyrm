import 'package:freezed_annotation/freezed_annotation.dart';
import 'package:wyrm_core/wyrm_core.dart' show StatusCode;

part 'audit_entry.freezed.dart';

/// One record of `sys/audit` ▸ `tail`: a `set` or an `invoke` a link
/// checked, or a login (Explorer › Audit, filtered by the node's key).
@freezed
abstract class AuditEntry with _$AuditEntry {
  const factory AuditEntry({
    required DateTime time,

    /// `set`, `invoke`, `login`, …
    required String op,

    /// The key it was on (`…/~set`, `…/~act/<a>`).
    required String key,

    /// Who did it (`user:admin`, `claimed:flow:<id>`).
    required String who,

    /// 0 = done; else the status code of its answer.
    @Default(0) int status,
  }) = _AuditEntry;

  const AuditEntry._();

  /// The call was refused: its status is in the error group (`>= 0x20`).
  /// A status below `0x20` is a success or a close, never a refusal
  /// (spec 04; docs/links.md §1, "A refusal is an error").
  bool get refused => StatusCode(status).isError;
}
