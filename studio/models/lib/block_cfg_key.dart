/// The config keys of a flow node that the editor itself reads or tests
/// for (spec 06, docs/flow-blocks.md). Any other key is a parameter the
/// catalog describes, edited by name.
enum BlockCfgKey {
  key('key'),
  keyScope('key_scope'),
  pathScope('path_scope'),
  path('path'),
  target('target'),
  node('node'),
  action('action'),
  on('on'),
  args('args'),
  allowBad('allow_bad'),
  operandValues('values'),
  defaults('defaults'),
  descriptions('descriptions'),
  enabled('enabled'),
  inputs('inputs'),
  outputs('outputs'),
  value('value'),
  intervalMs('interval_ms'),
  autoRun('auto_run'),
  runOnStart('run_on_start'),
  timeZone('time_zone'),
  mapping('mapping'),
  aggregates('aggregates'),
  method('method'),
  delimiter('delimiter'),
  withHeader('with_header'),
  // Parameters the editor names in its own words (flow-editor.md §3).
  k('k'),
  b('b'),
  abs('abs'),
  pct('pct'),
  fn('fn'),
  op('op'),
  expr('expr'),
  msg('msg'),
  ms('ms'),
  meta('meta'),
  maxSamples('max_samples'),
  memoryMb('memory_mb'),
  trigger('trigger'),
  reset('reset'),
  interval('interval'),
  rangeDelimiter('range_delimiter'),
  timeRange('time_range'),
  // Parameters the editor places or orders itself (flow-editor.md §3, §19).
  deadband('deadband'),
  limit('limit'),
  then_('then'),
  else_('else'),
  strict('strict'),
  ignoreNull('ignore_null'),
  singleOutput('single_output'),
  bufferSize('buffer_size'),
  timeWindowS('time_window_s'),
  inputMin('input_min'),
  inputMax('input_max'),
  outputMin('output_min'),
  outputMax('output_max'),
  // Progress steps (ADR 0076): what Studio reads to draw the pipeline.
  stepId('id'),
  title('title'),
  stage('stage'),
  total('total'),
  pipeline('pipeline'),
  step('step'),
  block('block'),
  columns('columns'),
  // An instance made once per item (spec 06 0.2.47).
  each('each'),
  // The companions of a list of conditions (ADR 0077 §3): the editor
  // draws them inside the condition builder.
  match('match'),
  mode('mode');

  const BlockCfgKey(this.wire);

  /// The key as the definition writes it.
  final String wire;

  static final Map<String, BlockCfgKey> _byWire = {
    for (final k in values) k.wire: k,
  };

  /// The key named [s]; null for a key the editor does not read itself.
  static BlockCfgKey? fromWire(String s) => _byWire[s];
}
