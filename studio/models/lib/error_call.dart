import 'package:freezed_annotation/freezed_annotation.dart';

import 'call_verb.dart';
import 'known_call.dart';
import 'studio_deed.dart';

part 'error_call.freezed.dart';

/// The call an error is about (docs/design/specs/errors.md §1): a call of
/// the broker Studio knows by name, any other action by the name it has,
/// or a step of Studio's own ([StudioDeed], which has no wire name). Typed
/// where the error is made; a wire name that arrives as data (the action
/// of an `invoke`) is read once, by [ErrorCall.ofWire], and is never a
/// deed.
// No copyWith: a model that holds it under the name `call` would get a
// nested `copyWith.call` getter over its own `copyWith(...)`.
@Freezed(copyWith: false)
sealed class ErrorCall with _$ErrorCall {
  /// A call Studio names.
  const factory ErrorCall.known(KnownCall call) = ErrorCallKnown;

  /// Any other action of a link, or a step of Studio itself (a fault's
  /// action, a panel), by its [name].
  const factory ErrorCall.named(String name) = ErrorCallNamed;

  /// A step Studio takes itself: said in Studio's words.
  const factory ErrorCall.deed(StudioDeed deed) = ErrorCallDeed;

  const ErrorCall._();

  /// The call of the wire name [wire]: the one Studio knows, else the
  /// action as it is named.
  factory ErrorCall.ofWire(String wire) => switch (KnownCall.fromWire(wire)) {
    final c? => ErrorCall.known(c),
    null => ErrorCall.named(wire),
  };

  /// The name of a call in *key › call* and in a title; for a deed, its
  /// own name (a log line only: the screen says a deed in its words).
  String get name => switch (this) {
    ErrorCallKnown(:final call) => call.wire,
    ErrorCallNamed(:final name) => name,
    ErrorCallDeed(:final deed) => deed.name,
  };

  /// What it does, for the title's words.
  CallVerb get verb => switch (this) {
    ErrorCallKnown(:final call) => call.verb,
    ErrorCallNamed() => CallVerb.run,
    ErrorCallDeed(:final deed) => deed.verb,
  };

  /// The call Studio knows it as, or null.
  KnownCall? get known => switch (this) {
    ErrorCallKnown(:final call) => call,
    ErrorCallNamed() || ErrorCallDeed() => null,
  };

  /// The step of Studio's own, or null.
  StudioDeed? get deed => switch (this) {
    ErrorCallDeed(:final deed) => deed,
    ErrorCallKnown() || ErrorCallNamed() => null,
  };
}
