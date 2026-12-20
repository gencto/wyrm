import 'package:ui/charts/trend.dart';

/// A [TrendFormat] whose words a test chooses: the same text for every time.
final class FixedTrendFormat extends TrendFormat {
  const FixedTrendFormat({
    required super.locale,
    required this.clockOf,
    required this.clockSecondsOf,
    required this.dayOf,
    required this.weekdayOf,
  });

  final String Function(DateTime) clockOf;
  final String Function(DateTime) clockSecondsOf;
  final String Function(DateTime) dayOf;
  final String Function(DateTime) weekdayOf;

  @override
  String clock(DateTime t) => clockOf(t);

  @override
  String clockSeconds(DateTime t) => clockSecondsOf(t);

  @override
  String day(DateTime t) => dayOf(t);

  @override
  String weekday(DateTime t) => weekdayOf(t);
}
