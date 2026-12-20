import 'package:models/live_value.dart';
import 'package:models/plain_value.dart';
import 'package:models/traffic_sample.dart';

import 'decoded.dart';

/// One [TrafficSample] from the live values of the six rate keys of `sys`
/// by key (`messages_in_per_second`, `messages_out…`, `frames_in…`,
/// `frames_out…`, `data_in…`, `data_out…`, in that order), at the newest
/// of their times. Null (valid) while one has not arrived; a value that is
/// not a number is [Invalid] with its key.
Decoded<TrafficSample?> trafficSampleOf(Map<String, LiveValue?> rates) {
  final n = <double>[];
  for (final MapEntry(:key, value: v) in rates.entries) {
    switch (v?.value) {
      case null:
        return const Valid(null);
      case PlainValueNumber(value: final x):
        n.add(x.toDouble());
      default:
        return Invalid('sys', key, 'not a number');
    }
  }
  if (n.length != 6) {
    return const Invalid('sys', '', 'not six rates');
  }
  final time = rates.values
      .map((r) => r!.time)
      .reduce((a, b) => a.isAfter(b) ? a : b);
  return Valid(
    TrafficSample(
      time: time,
      messagesIn: n[0],
      messagesOut: n[1],
      framesIn: n[2],
      framesOut: n[3],
      dataIn: n[4],
      dataOut: n[5],
    ),
  );
}
