import 'block_category.dart';

/// The sign of a block of the flow editor (flow-editor.md §26): what the
/// palette and a block's header draw beside its name. One case per type of
/// the engine's catalog (`dataflows` ▸ `node_types`, docs/flow-blocks.md),
/// named as the engine names the type; then one per palette section, for a
/// type the engine adds before the editor draws its sign; then the sign of
/// a type in a section the editor does not know, and of a custom block.
///
/// `business/test/block_glyph_test.dart` fails while a type of the catalog
/// fixture has no case here.
enum BlockGlyph {
  // Sources.
  subscribe.type('subscribe'),
  timer.type('timer'),
  const_.type('const'),
  liveliness.type('liveliness'),
  loadValue.type('load_value'),
  listChildren.type('list_children'),
  loadHistory.type('load_history'),
  getNode.type('get_node'),

  // Variables.
  number.type('number'),
  string.type('string'),
  bool_.type('bool'),
  constant.type('constant'),
  table.type('table'),

  // Math.
  scale.type('scale'),
  deadband.type('deadband'),
  window.type('window'),
  add.type('add'),
  subtract.type('subtract'),
  multiply.type('multiply'),
  divide.type('divide'),
  max.type('max'),
  min.type('min'),
  abs.type('abs'),
  round.type('round'),
  modulo.type('modulo'),
  stats.type('stats'),
  factorial.type('factorial'),
  log.type('log'),
  power.type('power'),
  root.type('root'),
  bound.type('bound'),
  roundUp.type('round_up'),
  roundDown.type('round_down'),

  // Trigonometry.
  sin.type('sin'),
  cos.type('cos'),
  tan.type('tan'),
  cot.type('cot'),
  asin.type('asin'),
  acos.type('acos'),
  atan.type('atan'),
  toDegrees.type('to_degrees'),
  toRadians.type('to_radians'),

  // Statistics.
  average.type('average'),
  median.type('median'),
  mode.type('mode'),
  stdDeviation.type('std_deviation'),
  variance.type('variance'),

  // Logic.
  expression.type('expression'),
  filter.type('filter'),
  latch.type('latch'),
  delay.type('delay'),
  not.type('not'),
  if_.type('if'),
  hub.type('hub'),
  stopwatch.type('stopwatch'),
  trace.type('trace'),
  case_.type('case'),
  changed.type('changed'),
  risingEdge.type('rising_edge'),
  fallingEdge.type('falling_edge'),
  counter.type('counter'),
  toggle.type('toggle'),
  sampleAndHold.type('sample_and_hold'),
  select.type('select'),
  debounce.type('debounce'),
  throttle.type('throttle'),
  router.type('router'),
  eventGate.type('event_gate'),
  catchError.type('catch_error'),

  // Text.
  concat.type('concat'),
  length.type('length'),
  substring.type('substring'),
  replace.type('replace'),
  split.type('split'),
  join.type('join'),
  formatNumber.type('format_number'),
  parseNumber.type('parse_number'),
  left.type('left'),
  right.type('right'),
  trim.type('trim'),

  // Codecs.
  base64Encode.type('base64_encode'),
  base64Decode.type('base64_decode'),
  urlEncode.type('url_encode'),
  urlDecode.type('url_decode'),
  toCamelCase.type('to_camel_case'),
  fromCamelCase.type('from_camel_case'),
  hash.type('hash'),
  jsonParse.type('json_parse'),
  jsonStringify.type('json_stringify'),

  // Data.
  makeObject.type('make_object'),
  makeArray.type('make_array'),
  get.type('get'),

  // Tables.
  tableRecorder.type('table_recorder'),
  tableFromCsv.type('table_from_csv'),
  tableToCsv.type('table_to_csv'),
  tableFromJson.type('table_from_json'),
  tableToJson.type('table_to_json'),
  tableMapColumns.type('table_map_columns'),
  tableSort.type('table_sort'),
  tableFilter.type('table_filter'),
  tableRemoveRows.type('table_remove_rows'),
  tableEditRows.type('table_edit_rows'),
  tableGroupBy.type('table_group_by'),
  tableJoin.type('table_join'),
  tablePage.type('table_page'),
  tableRollup.type('table_rollup'),
  tableAggregate.type('table_aggregate'),
  tableSelectRows.type('table_select_rows'),
  tableSelectColumns.type('table_select_columns'),
  tableColumns.type('table_columns'),
  tableRowCells.type('table_row_cells'),
  tableAddRow.type('table_add_row'),
  tableTranspose.type('table_transpose'),
  tableFromMap.type('table_from_map'),

  // Date and time.
  now.type('now'),
  dateTime.type('date_time'),
  dateFormat.type('date_format'),
  dateParse.type('date_parse'),
  dateMath.type('date_math'),
  dateRange.type('date_range'),

  // Alarms.
  alarm.type('alarm'),

  // Outputs.
  publish.type('publish'),
  set.type('set'),
  invoke.type('invoke'),

  // WASM.
  wasm.type('wasm'),

  // Progress.
  step.type('step'),
  stepReport.type('step_report'),
  run.type('run'),
  repeat.type('repeat'),
  map.type('map'),

  // A type with no sign of its own: its section's.
  groupSources.group(),
  groupVariables.group(),
  groupMath.group(),
  groupTrigonometry.group(),
  groupStatistics.group(),
  groupLogic.group(),
  groupText.group(),
  groupCodecs.group(),
  groupData.group(),
  groupTables.group(),
  groupDateAndTime.group(),
  groupAlarms.group(),
  groupOutputs.group(),
  groupWasm.group(),
  groupProgress.group(),

  /// A type the editor does not know, in a section it does not know.
  generic.group(),

  /// A custom block: an instance, a block of the library, the inputs and
  /// outputs blocks of its inside.
  custom.group();

  const BlockGlyph.type(String this.wire);
  const BlockGlyph.group() : wire = null;

  /// The engine's name of the type whose sign this is; null for a
  /// section's sign, [generic] and [custom].
  final String? wire;

  static final Map<String, BlockGlyph> _byWire = {
    for (final g in values) ?g.wire: g,
  };

  /// The sign of the engine type named [wire]; null for a type with no
  /// sign of its own.
  static BlockGlyph? ofType(String wire) => _byWire[wire];

  /// The sign of a palette section.
  static BlockGlyph ofCategory(BlockCategory category) => switch (category) {
    BlockCategory.sources => groupSources,
    BlockCategory.variables => groupVariables,
    BlockCategory.math => groupMath,
    BlockCategory.trigonometry => groupTrigonometry,
    BlockCategory.statistics => groupStatistics,
    BlockCategory.logic => groupLogic,
    BlockCategory.textual => groupText,
    BlockCategory.codecs => groupCodecs,
    BlockCategory.data => groupData,
    BlockCategory.tables => groupTables,
    BlockCategory.dateAndTime => groupDateAndTime,
    BlockCategory.alarms => groupAlarms,
    BlockCategory.outputs => groupOutputs,
    BlockCategory.wasm => groupWasm,
    BlockCategory.progress => groupProgress,
  };
}
