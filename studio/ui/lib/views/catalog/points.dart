import 'package:genui/genui.dart';
import 'package:json_schema_builder/json_schema_builder.dart' as jsb;
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../view_alarm_list.dart';
import '../view_card.dart';
import '../view_image.dart';
import '../view_lamp.dart';
import '../view_style.dart';
import '../view_symbol.dart';
import '../view_trend.dart';
import '../view_value.dart';
import 'bind.dart';
import 'schemas.dart';

/// The figures of [value] with [decimals]; a text as it is.
String figuresOf(ViewDatum value, int? decimals) => switch (value) {
  DatumNone() => '—',
  DatumNumber(value: final n) => n.toStringAsFixed(
    decimals ?? (n is int ? 0 : 1),
  ),
  DatumFlag(value: true) => '1',
  DatumFlag(value: false) => '0',
  DatumText(:final text) => text,
  DatumNodes(:final text) || DatumOther(:final text) => text,
};

/// The state of a number against the document's limits ([data]'s
/// `warnAbove`, `warnBelow`, `badAbove`, `badBelow`) and the quality the
/// bridge wrote.
ViewState stateOf(double? value, ViewQuality quality, PartData data) {
  if (value == null || quality.unreadable) {
    return .off;
  }
  bool above(String name) {
    final l = numberOf(data.datumAt(name));
    return l != null && value > l;
  }

  bool below(String name) {
    final l = numberOf(data.datumAt(name));
    return l != null && value < l;
  }

  if (above('badAbove') || below('badBelow')) {
    return .alarm;
  }
  if (quality == .uncertain || above('warnAbove') || below('warnBelow')) {
    return .warn;
  }
  return .normal;
}

/// `Value`: one figure of a point. Unit and decimals fall back to the
/// point's `~meta`; the limits colour it by state.
final jsb.Schema valueSchema = part(
  {
    'label': jsb.S.string(),
    'value': boundValue,
    'unit': jsb.S.string(),
    'decimals': jsb.S.integer(),
    'size': sizeSchema,
    'warnAbove': jsb.S.number(),
    'warnBelow': jsb.S.number(),
    'badAbove': jsb.S.number(),
    'badBelow': jsb.S.number(),
    'rules': rulesSchema,
  },
  ['value'],
);

final valueItem = CatalogItem(
  name: 'Value',
  dataSchema: valueSchema,
  widgetBuilder: (item) {
    final data = PartData.of(item);
    final bound = data.propAt('value');
    final rules = data.rulesAt('rules');
    return ViewBind(
      dataContext: item.dataContext,
      props: [bound, ...metaOf(item.dataContext, bound), ...ruleProps(rules)],
      builder: (context, v) {
        final quality = ViewQuality.of(v[3]);
        final text = v[0] is DatumText;
        final number = text ? null : numberOf(v[0]);
        final own = text && quality != .none
            ? ViewState.normal
            : stateOf(number, quality, data);
        // A value that cannot be read says so whatever a rule says.
        final state = quality.unreadable
            ? own
            : ruleState(rules, v.sublist(4)) ?? own;
        final value = ViewValue(
          vm: ViewValueVm(
            label: data.textAt('label') ?? '',
            value: figuresOf(
              v[0],
              integerOf(data.datumAt('decimals')) ?? integerOf(v[2]),
            ),
            unit: data.textAt('unit') ?? v[1].shown ?? '',
            state: state,
            size: .fromWire(data.textAt('size')),
            note: switch (quality) {
              .none => S.current.viewsNoData,
              .bad => S.current.viewsBadQuality,
              .uncertain => S.current.viewsUncertain,
              .good => '',
            },
          ),
        );
        return ViewCardScope.inside(context) ? value : ViewCard(child: value);
      },
    );
  },
);

/// `Lamp`: a two-state point. `on` is a bool, or a number that is on above
/// `onAbove` (above zero without it).
final jsb.Schema lampSchema = part(
  {
    'label': jsb.S.string(),
    'on': boundValue,
    'onAbove': jsb.S.number(),
    'onText': jsb.S.string(),
    'offText': jsb.S.string(),
    'rules': rulesSchema,
  },
  ['on'],
);

final lampItem = CatalogItem(
  name: 'Lamp',
  dataSchema: lampSchema,
  widgetBuilder: (item) {
    final data = PartData.of(item);
    final bound = data.propAt('on');
    final rules = data.rulesAt('rules');
    return ViewBind(
      dataContext: item.dataContext,
      props: [bound, metaOf(item.dataContext, bound)[2], ...ruleProps(rules)],
      builder: (context, v) {
        final above = numberOf(data.datumAt('onAbove'));
        final on = ViewQuality.of(v[1]).unreadable
            ? null
            : above != null
            ? switch (numberOf(v[0])) {
                final n? => n > above,
                null => null,
              }
            : boolOf(v[0]);
        return ViewLamp(
          vm: ViewLampVm(
            label: data.textAt('label') ?? '',
            text: switch (on) {
              true => data.textAt('onText') ?? '',
              false => data.textAt('offText') ?? '',
              null => S.current.viewsNoData,
            },
            state: on == null
                ? .off
                : ruleState(rules, v.sublist(2)) ?? (on ? .on : .normal),
          ),
        );
      },
    );
  },
);

/// `Symbol`: a process symbol coloured by its state (a pump, a tank with
/// its `level` in percent, a valve, a motor, a fan).
final jsb.Schema symbolSchema = part(
  {
    'kind': jsb.S.string(
      enumValues: [
        for (final k in SymbolKind.values)
          if (k != SymbolKind.plain) k.wire,
      ],
    ),
    'running': boundBool,
    'fault': boundBool,
    'value': boundValue,
    'unit': jsb.S.string(),
    'level': boundNumber,
    'size': sizeSchema,
    'rules': rulesSchema,
  },
  ['kind'],
);

final symbolItem = CatalogItem(
  name: 'Symbol',
  dataSchema: symbolSchema,
  widgetBuilder: (item) {
    final data = PartData.of(item);
    final bound = data.propAt('value');
    final rules = data.rulesAt('rules');
    return ViewBind(
      dataContext: item.dataContext,
      props: [
        data.propAt('running'),
        data.propAt('fault'),
        bound,
        ...metaOf(item.dataContext, bound).take(2),
        data.propAt('level'),
        ...ruleProps(rules),
      ],
      builder: (context, v) {
        final kind = SymbolKind.fromWire(data.textAt('kind'));
        final running = boolOf(v[0]);
        final fault = boolOf(v[1]) ?? false;
        final s = S.current;
        final (own, word) = fault
            ? (ViewState.alarm, s.viewsFault)
            : switch (running) {
                // a valve is open or closed, the others run or stand
                true when kind == .valve => (ViewState.on, s.viewsOpen),
                false when kind == .valve => (ViewState.off, s.viewsClosed),
                true => (ViewState.on, s.viewsRunning),
                false => (ViewState.off, s.viewsStopped),
                // a tank does not run: without `running` it has no word
                null when kind == .tank && !data.has('running') => (
                  ViewState.normal,
                  '',
                ),
                null => (ViewState.off, s.viewsNoData),
              };
        return ViewSymbol(
          vm: ViewSymbolVm(
            kind: kind,
            // percent of the vessel
            level: switch (numberOf(v[5])) {
              final n? => n / 100,
              null => null,
            },
            state: ruleState(rules, v.sublist(6)) ?? own,
            word: word,
            value: v[2] is DatumNone ? '' : figuresOf(v[2], integerOf(v[4])),
            unit: data.textAt('unit') ?? v[3].shown ?? '',
            size: .fromWire(data.textAt('size')),
          ),
        );
      },
    );
  },
);

/// `Image`: a picture from an `http(s)` address, kept in a cache; with
/// `refresh` (seconds) it is read again on that period
/// (docs/design/specs/genui-views.md §3.6). The address may be a key's
/// value.
final jsb.Schema imageSchema = part(
  {
    'src': boundText,
    'fit': jsb.S.string(enumValues: ['contain', 'cover', 'fill']),
    'refresh': jsb.S.integer(minimum: 1),
  },
  ['src'],
);

final imageItem = CatalogItem(
  name: 'Image',
  dataSchema: imageSchema,
  widgetBuilder: (item) {
    final data = PartData.of(item);
    final refresh = integerOf(data.datumAt('refresh'));
    return ViewBind(
      dataContext: item.dataContext,
      props: [data.propAt('src')],
      builder: (context, v) => ViewImage(
        vm: ViewImageVm(
          src: switch (v[0]) {
            DatumText(:final text) => text,
            _ => '',
          },
          fit: .fromWire(data.textAt('fit')),
          refresh: refresh == null || refresh < 1
              ? null
              : Duration(seconds: refresh),
        ),
      ),
    );
  },
);

/// The unit of a trend's `range`, by its letter.
enum RangeUnit {
  seconds('s'),
  minutes('m'),
  hours('h'),
  days('d');

  const RangeUnit(this.wire);

  /// The letter after the number.
  final String wire;

  /// [n] of this unit.
  Duration times(int n) => switch (this) {
    seconds => Duration(seconds: n),
    minutes => Duration(minutes: n),
    hours => Duration(hours: n),
    days => Duration(days: n),
  };
}

/// `1h`, `24h`, `15m`, `30s` as a duration; an hour for anything else.
Duration rangeOf(String? text) {
  final m = RegExp(r'^(\d+)([smhd])$').firstMatch(text ?? '');
  final n = int.tryParse(m?.group(1) ?? '') ?? 1;
  final unit = RangeUnit.values.where((u) => u.wire == m?.group(2));
  return (unit.firstOrNull ?? RangeUnit.hours).times(n);
}

/// `Trend`: the series over time, drawn by Studio's own trend.
final jsb.Schema trendSchema = part(
  {
    'title': jsb.S.string(),
    'range': jsb.S.string(),
    'series': jsb.S.list(items: pathSchema),
  },
  ['series'],
);

final trendItem = CatalogItem(
  name: 'Trend',
  dataSchema: trendSchema,
  widgetBuilder: (item) {
    final data = PartData.of(item);
    final series = [
      for (final s in data.propsAt('series'))
        if (s is ViewPath) s,
    ];
    return ViewBind(
      dataContext: item.dataContext,
      props: [
        for (final s in series) ...[s, ...metaOf(item.dataContext, s)],
      ],
      builder: (context, v) => _carded(
        context,
        ViewTrend(
          vm: ViewTrendVm(
            title: data.textAt('title') ?? '',
            range: rangeOf(data.textAt('range')),
            series: [
              for (final (i, s) in series.indexed)
                ViewTrendSeriesVm(
                  name: (keyOfProp(item.dataContext, s) ?? '')
                      .split('/')
                      .reversed
                      .take(2)
                      .toList()
                      .reversed
                      .join('/'),
                  value: ViewQuality.of(v[i * 4 + 3]).unreadable
                      ? null
                      : numberOf(v[i * 4]),
                  unit: v[i * 4 + 1].shown ?? '',
                  decimals: integerOf(v[i * 4 + 2]) ?? 1,
                  uncertain: ViewQuality.of(v[i * 4 + 3]) == .uncertain,
                ),
            ],
          ),
        ),
      ),
    );
  },
);

/// [child] in a card of its own unless it already sits in one.
Widget _carded(BuildContext context, Widget child) =>
    ViewCardScope.inside(context) ? child : ViewCard(child: child);

/// `AlarmList`: the active alarms of a source. A placeholder in the
/// prototype: the title and the empty line.
final jsb.Schema alarmListSchema = part({
  'title': jsb.S.string(),
  'source': jsb.S.string(),
  'filter': jsb.S.string(),
  'limit': jsb.S.integer(),
});

final alarmListItem = CatalogItem(
  name: 'AlarmList',
  dataSchema: alarmListSchema,
  widgetBuilder: (item) => Builder(
    builder: (context) {
      final list = ViewAlarmList(
        title: PartData.of(item).textAt('title') ?? '',
      );
      return ViewCardScope.inside(context) ? list : ViewCard(child: list);
    },
  ),
);
