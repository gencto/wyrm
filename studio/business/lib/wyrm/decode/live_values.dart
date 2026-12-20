import 'package:models/driver_status.dart';
import 'package:models/flow_summary.dart';
import 'package:models/json_value.dart';
import 'package:models/link_state.dart';
import 'package:models/live_value.dart';
import 'package:models/plain_value.dart';

import '../mappers/value_text.dart';
import 'decoded.dart';
import 'live_fields.dart';
import 'plain_value.dart';

// Live samples as Explorer reads them. `LiveValue.value` holds a sample
// typed ([PlainValue], `liveValueOf`); the shapes below are read from it,
// once, here.

/// A sample's value as JSON (a port's value of the flow engine, ADR 0044:
/// a number, a text, a map, a table …); null when it is no JSON (a value
/// of the wire may hold bytes) or nests past [JsonValue.maxDepth]. Read
/// once per sample: the same sample is the same instance.
JsonValue? liveJsonOf(LiveValue s) =>
    (_liveJson[s] ??= _Kept(jsonOfPlain(s.value))).value;

final _liveJson = Expando<_Kept<JsonValue?>>('live json');

/// A value kept per sample, null too (an [Expando] holds no null).
final class _Kept<T> {
  const _Kept(this.value);

  final T value;
}

/// `sys/links/<id>/state`: an enum code (wyrm-admin `STATES`) or its name.
Decoded<LinkState> linkStateSampleOf(PlainValue? v) => switch (v) {
  PlainValueNumber(value: final int code) => switch (LinkState.fromCode(code)) {
    final s? => Valid(s),
    null => const Invalid('link state', '', 'not a known code'),
  },
  PlainValueText(text: final name) => switch (LinkState.fromWire(name)) {
    final s? => Valid(s),
    null => const Invalid('link state', '', 'not a known name'),
  },
  _ => const Invalid('link state', '', 'not a code or a name'),
};

/// A broker's `connected`: a bool.
Decoded<bool> brokerConnectedOf(PlainValue? v) => switch (v) {
  PlainValueFlag(:final value) => Valid(value),
  _ => const Invalid('broker connected', '', 'not a bool'),
};

/// A flow's `~val` (`{state, error, version, deployed_by, since}`) as a
/// [FlowSummary] of the flow [id]: state 0 runs, 2 is an error (its
/// `error` as the problem, empty when it gives none: `ui` words that), no
/// state is a draft never deployed; no value at all is one too. `since` is
/// µs since the epoch.
Decoded<FlowSummary> flowSampleOf(
  String id,
  PlainValue? v, {
  String? description,
}) {
  final m = switch (v) {
    null || PlainValueNothing() => const <String, PlainValue>{},
    _ => liveFields(v),
  };
  if (m == null) {
    return const Invalid('flow value', '', 'not a map');
  }
  int? whole(String field) => liveInt(m[field], '', field).orNull;
  String? text(String field) => liveText(m[field], '', field).orNull;
  final state = whole('state');
  final since = whole('since');
  return Valid(
    FlowSummary(
      id: id,
      version: whole('version'),
      deployedBy: switch (text('deployed_by')) {
        final s? when s.isNotEmpty => s,
        _ => null,
      },
      problem: state == 2 ? text('error') ?? '' : null,
      draft: state == null,
      description: description,
      running: state == 0,
      since: since == null
          ? null
          : DateTime.fromMicrosecondsSinceEpoch(since, isUtc: true),
    ),
  );
}

/// A connection's or a device's framework `status` (ADR 0004): an index
/// into [choices] (its enum names) or a name. The name is the driver's own
/// word, kept as it is; the state is the one this client knows by it.
DriverStatusSample driverStatusSampleOf(
  PlainValue v,
  List<String> choices,
) {
  final name = valueText(v, choices: choices);
  return DriverStatusSample(name, DriverStatus.fromName(name));
}

/// A framework `status` as [driverStatusSampleOf] reads it.
final class DriverStatusSample {
  const DriverStatusSample(this.name, this.status);

  /// The driver's own word.
  final String name;

  /// The state this client knows by [name]; null for another word.
  final DriverStatus? status;
}
