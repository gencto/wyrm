import 'package:localization/localization.dart';

import 'trend.dart';

String _two(int n) => n.toString().padLeft(2, '0');

/// How every trend of Studio writes its times: in local time, with the
/// weekday and month names of the language on screen (spec trend.md §5).
TrendFormat trendFormat() => _LocalFormat(
  days: S.current.trendWeekdays.split(','),
  months: S.current.trendMonths.split(','),
  locale: '${S.current.trendWeekdays} ${DateTime.now().timeZoneOffset}',
);

/// [trendFormat]: local time, with the names of [days] and [months].
final class _LocalFormat extends TrendFormat {
  const _LocalFormat({
    required this.days,
    required this.months,
    required super.locale,
  });

  final List<String> days;
  final List<String> months;

  String _weekday(DateTime l) => days[(l.weekday - 1) % days.length];

  @override
  String clock(DateTime t) {
    final l = t.toLocal();
    return '${_two(l.hour)}:${_two(l.minute)}';
  }

  @override
  String clockSeconds(DateTime t) {
    final l = t.toLocal();
    return '${_two(l.hour)}:${_two(l.minute)}:${_two(l.second)}';
  }

  @override
  String day(DateTime t) {
    final l = t.toLocal();
    return '${_weekday(l)} ${l.day} ${months[(l.month - 1) % months.length]}';
  }

  @override
  String weekday(DateTime t) => _weekday(t.toLocal());
}

/// What a trend's plot draws for a [step]: `15 min avg`, `1 h avg`, `1 d
/// avg`; `raw` for none.
String trendRollup(Duration? step) {
  final s = S.current;
  if (step == null) {
    return s.trendRaw;
  }
  final name = step.inDays >= 1 && step.inHours % 24 == 0
      ? s.trendStepDays('${step.inDays}')
      : step.inHours >= 1 && step.inMinutes % 60 == 0
      ? s.trendStepHours('${step.inHours}')
      : s.trendStepMinutes('${step.inMinutes}');
  return s.trendAvg(name);
}
