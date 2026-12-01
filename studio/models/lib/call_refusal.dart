import 'package:freezed_annotation/freezed_annotation.dart';
import 'package:wyrm_core/wyrm_core.dart' show StatusCode;

part 'call_refusal.freezed.dart';

/// A call the broker refused, kept for the screen that shows it in place:
/// its status, the broker's own words, and the key the call was made on
/// when the screen names it. The screen writes the line.
///
/// It is made only of a refused call (a `WyrmException`): its status is
/// one of the error group. A status below 0x20 is an answer, not a
/// refusal (docs/links.md §1), and is never held here.
@freezed
abstract class CallRefusal with _$CallRefusal {
  const factory CallRefusal({
    /// The status as the broker sent it (`permission_denied`, or a code
    /// this client does not know by name: [StatusCode.name] words it).
    required StatusCode status,

    /// The broker's words, as they came; empty when it sent none.
    @Default('') String message,

    /// The key the call was made on, when the screen names it.
    String? key,
  }) = _CallRefusal;
}
