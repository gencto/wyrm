// Prototype data of ADR 0076 (progress steps), kept as one test fixture.
// ignore_for_file: lines_longer_than_80_chars

import 'package:ui/flows/block_palette.dart';
import 'package:ui/flows/field_inspector.dart';
import 'package:ui/flows/flow_block_view.dart';
import 'package:ui/flows/flow_canvas.dart';
import 'package:ui/flows/flow_pipeline_view.dart';
import 'package:ui/flows/flow_progress.dart';
import 'package:ui/flows/flow_status.dart';
import 'package:ui/indicators/app_icon.dart';
import 'package:ui/indicators/flow_state_tag.dart';
import 'package:ui/pages/flow_editor_page.dart';
import 'package:ui/pages/flows_page.dart';

// The progress of a dataflow (ADR 0076, studio/docs/design/specs/
// flow-progress.md): the bar of each flow on Flows, and the pipeline popup
// of the flow editor, from fixed data. Nothing here runs.

const _m = 16.0;

typedef _S = FlowStepStateVm;

Duration _s(int seconds) => Duration(seconds: seconds);

// --- the flow `rollout`: one site's brokers configured in five stages ---

/// The twelve instances of `Configure brokers` (a repeat over the rows of
/// a broker list, rows 0 to 11 labelled by the broker's name): seven done, one failed, two
/// running, two not started.
List<FlowStepInstanceVm> _brokers() => [
  for (var i = 1; i <= 12; i++)
    FlowStepInstanceVm(
      row: i - 1,
      label: 'edge-${i.toString().padLeft(2, '0')}',
      state: switch (i) {
        7 => _S.failed,
        9 || 10 => _S.running,
        11 || 12 => _S.pending,
        _ => _S.done,
      },
      duration: switch (i) {
        11 || 12 => null,
        7 => _s(9),
        9 || 10 => _s(21),
        _ => _s(14 + i * 3),
      },
      message: i == 7
          ? 'edge-07 refused the profile: allow_config is off on its upstream'
          : null,
    ),
];

/// The same step made by an instance with a list (`each`): a copy per
/// site, its item as the label (flow-editor.md §31).
List<FlowStepInstanceVm> _copies() => [
  for (final (n, i) in _brokers().take(5).indexed)
    FlowStepInstanceVm(
      row: n,
      label: const ['edge', 'plant-1', 'plant-2', 'hq.eu', 'lab'][n],
      state: const [_S.done, _S.done, _S.failed, _S.running, _S.pending][n],
      duration: n == 4 ? null : i.duration,
      message: n == 2 ? 'plant-2: no link package for armv7' : null,
      copy: true,
    ),
];

/// `rollout` with `Configure brokers` made once per site of a list.
FlowRunVm rolloutCopies() => FlowRunVm(
  number: 12,
  state: FlowRunStateVm.running,
  elapsed: _s(201),
  steps: _rollout(
    check: _S.done,
    checkTime: _s(4),
    backup: _S.done,
    backupTime: _s(72),
    firmware: _S.done,
    firmwareTime: _s(38),
    notify: _S.done,
    notifyTime: _s(2),
    brokers: _S.running,
    brokersTime: _s(125),
    instances: _copies(),
  ),
);

/// The steps of `rollout` with the given states, in stage order. With
/// [named], every step has a stage name and the columns are titled.
List<FlowStepVm> _rollout({
  bool named = false,
  _S check = _S.pending,
  _S backup = _S.pending,
  _S firmware = _S.pending,
  _S notify = _S.pending,
  _S brokers = _S.pending,
  _S verify = _S.pending,
  _S report = _S.pending,
  Duration? checkTime,
  Duration? backupTime,
  Duration? firmwareTime,
  Duration? notifyTime,
  Duration? brokersTime,
  String? firmwareMessage,
  List<FlowStepInstanceVm> instances = const [],
}) => [
  FlowStepVm(
    id: 'check_inputs',
    title: 'Check inputs',
    state: check,
    stageName: named ? 'Check' : null,
    duration: checkTime,
    message: check == _S.done ? '12 brokers, 1 firmware, site plant' : null,
  ),
  FlowStepVm(
    id: 'back_up_config',
    title: 'Back up config',
    state: backup,
    stage: 1,
    stageName: named ? 'Prepare' : null,
    duration: backupTime,
    message: switch (backup) {
      _S.done => 'backup-2026-12-20T14-03.wyrm-backup · 41 MiB',
      _S.running => 'part 7 of 12',
      _ => null,
    },
  ),
  FlowStepVm(
    id: 'fetch_firmware',
    title: 'Fetch firmware',
    state: firmware,
    stage: 1,
    stageName: named ? 'Prepare' : null,
    lane: 1,
    duration: firmwareTime,
    message: firmwareMessage,
  ),
  FlowStepVm(
    id: 'notify_the_team',
    title: 'Notify the team',
    state: notify,
    stage: 1,
    stageName: named ? 'Prepare' : null,
    lane: 2,
    duration: notifyTime,
    message: notify == _S.done ? 'sent to #plant-ops' : null,
  ),
  FlowStepVm(
    id: 'configure_brokers',
    title: 'Configure brokers',
    state: brokers,
    stage: 2,
    stageName: named ? 'Configure' : null,
    duration: brokersTime,
    instances: instances.isEmpty ? _pendingBrokers : instances,
  ),
  FlowStepVm(
    id: 'verify_the_line',
    title: 'Verify the line',
    state: verify,
    stage: 3,
    stageName: named ? 'Verify' : null,
  ),
  FlowStepVm(
    id: 'write_the_report',
    title: 'Write the report',
    state: report,
    stage: 4,
    stageName: named ? 'Report' : null,
  ),
];

final List<FlowStepInstanceVm> _pendingBrokers = [
  for (var i = 1; i <= 12; i++)
    FlowStepInstanceVm(
      row: i - 1,
      label: 'edge-${i.toString().padLeft(2, '0')}',
      state: _S.pending,
    ),
];

/// `rollout` while it runs: the parallel stage done, `Configure brokers`
/// at 7 of 12 with one failed. With [named], its stages have names.
FlowRunVm rolloutRunning({bool named = false}) => FlowRunVm(
  number: 12,
  state: FlowRunStateVm.running,
  elapsed: _s(201),
  steps: _rollout(
    named: named,
    check: _S.done,
    checkTime: _s(4),
    backup: _S.done,
    backupTime: _s(72),
    firmware: _S.done,
    firmwareTime: _s(38),
    notify: _S.done,
    notifyTime: _s(2),
    brokers: _S.running,
    brokersTime: _s(125),
    instances: _brokers(),
  ),
);

/// The five moments of one run of `rollout`, from its start to its end
/// (spec §4): all pending; the first stage runs; the parallel stage runs
/// with one step done; one fails while another still runs; the run ends
/// failed once nothing runs, and the steps never reached stay pending (no
/// run is cancelled, ADR 0076).
FlowRunVm rolloutAt(int moment) => switch (moment) {
  1 => FlowRunVm(
    number: 13,
    state: FlowRunStateVm.running,
    elapsed: Duration.zero,
    steps: _rollout(),
  ),
  2 => FlowRunVm(
    number: 13,
    state: FlowRunStateVm.running,
    elapsed: _s(2),
    steps: _rollout(check: _S.running, checkTime: _s(2)),
  ),
  3 => FlowRunVm(
    number: 13,
    state: FlowRunStateVm.running,
    elapsed: _s(44),
    steps: _rollout(
      check: _S.done,
      checkTime: _s(4),
      backup: _S.running,
      backupTime: _s(40),
      firmware: _S.running,
      firmwareTime: _s(40),
      notify: _S.done,
      notifyTime: _s(2),
    ),
  ),
  4 => FlowRunVm(
    number: 13,
    state: FlowRunStateVm.running,
    elapsed: _s(59),
    steps: _rollout(
      check: _S.done,
      checkTime: _s(4),
      backup: _S.running,
      backupTime: _s(55),
      firmware: _S.failed,
      firmwareTime: _s(51),
      firmwareMessage: 'firmware 7.25.2 for mmips is not on the mirror (404)',
      notify: _S.done,
      notifyTime: _s(2),
    ),
  ),
  _ => FlowRunVm(
    number: 13,
    state: FlowRunStateVm.failed,
    elapsed: _s(76),
    steps: _rollout(
      check: _S.done,
      checkTime: _s(4),
      backup: _S.done,
      backupTime: _s(72),
      firmware: _S.failed,
      firmwareTime: _s(51),
      firmwareMessage: 'firmware 7.25.2 for mmips is not on the mirror (404)',
      notify: _S.done,
      notifyTime: _s(2),
    ),
  ),
};

// --- the canvas: a run block, two action blocks, a step, a step_report ---

/// A row of a block: [ins] / [outs] are `''` (none), `free`, `bound`,
/// `write`.
FieldRowVm _r(
  String name,
  String value, {
  String ins = 'free',
  String outs = 'free',
  ValueTone tone = ValueTone.plain,
  String? label,
}) {
  PortMark mark(String s) => switch (s) {
    'free' => PortMark.free,
    'bound' => PortMark.bound,
    'write' => PortMark.write,
    _ => PortMark.none,
  };
  return FieldRowVm(
    id: name,
    label: label ?? name[0].toUpperCase() + name.substring(1),
    name: name,
    value: value,
    tone: tone,
    inPort: ins.isEmpty ? null : name,
    outPort: outs.isEmpty ? null : name,
    inMark: mark(ins),
    outMark: mark(outs),
  );
}

/// The state of a step in [run], by id.
_S _of(FlowRunVm run, String id) =>
    run.steps.where((s) => s.id == id).firstOrNull?.state ?? _S.pending;

/// What the events of a step's action show at a moment of the run.
({String sent, String ok, String error}) _events(_S state) => switch (state) {
  _S.pending || _S.unknown => (sent: '', ok: '', error: ''),
  _S.running => (sent: '14:02:10', ok: '', error: ''),
  _S.done => (sent: '14:02:10', ok: '14:03:22', error: ''),
  _S.failed => (sent: '14:02:10', ok: '', error: '14:03:01 · not found'),
  _S.cancelled => (sent: '', ok: '', error: ''),
};

List<FlowBlockVm> _canvas(
  FlowRunVm run, {
  String? selected,
  bool steps = true,
}) {
  final backup = _of(run, 'back_up_config');
  final firmware = _of(run, 'fetch_firmware');
  final b = _events(backup);
  final f = _events(firmware);
  final started = run.number != null;
  return [
    FlowBlockVm(
      id: 'go',
      icon: AppIcon.blockSubscribe,
      title: 'go',
      caption: const ['storage/rollout'],
      kind: BlockKindVm.node,
      x: 20 + _m,
      y: 200 + _m,
      width: 200,
      rows: [_r('go', started ? 'true' : 'false', ins: '', outs: 'bound')],
    ),
    if (steps)
      FlowBlockVm(
        id: 'run',
        icon: AppIcon.blockRun,
        title: 'run',
        caption: const ['run'],
        x: 280 + _m,
        y: 390 + _m,
        width: 200,
        selected: selected == 'run',
        rows: [
          _r(
            'start',
            started ? 'true' : '',
            ins: 'bound',
            tone: ValueTone.bound,
          ),
          _r('cancel', ''),
          _r('pipeline', run.pipeline),
          _r('state', run.state.name, ins: ''),
          _r('done', '', ins: ''),
          _r('failed', '', ins: ''),
        ],
      ),
    FlowBlockVm(
      id: 'backup',
      icon: AppIcon.blockInvoke,
      title: 'backup',
      caption: const ['config', 'backup'],
      kind: BlockKindVm.action,
      x: 280 + _m,
      y: 20 + _m,
      width: 210,
      rows: [
        _r(
          'trigger',
          started ? '14:02:10' : '',
          ins: 'write',
          tone: ValueTone.bound,
        ),
        _r('sent', b.sent, ins: '', outs: 'bound'),
        _r('ok', b.ok, ins: '', outs: 'bound'),
        _r('error', b.error, ins: '', outs: 'bound'),
      ],
    ),
    if (steps)
      FlowBlockVm(
        id: 'backup_step',
        icon: AppIcon.blockStep,
        title: 'backup_step',
        caption: const ['step'],
        step: backup,
        x: 560 + _m,
        y: 20 + _m,
        selected: selected == 'backup_step',
        rows: [
          _r('id', 'back_up_config', ins: '', outs: '', label: 'Id'),
          _r('title', 'Back up config', ins: '', outs: ''),
          _r('running', b.sent, ins: 'bound', outs: '', tone: ValueTone.bound),
          _r('done', b.ok, ins: 'bound', outs: '', tone: ValueTone.bound),
          _r('failed', b.error, ins: 'bound', outs: '', tone: ValueTone.bound),
          _r('cancelled', '', outs: ''),
          _r('message', '', outs: ''),
          _r('state', backup.name, ins: ''),
        ],
      ),
    FlowBlockVm(
      id: 'firmware',
      icon: AppIcon.blockInvoke,
      title: 'firmware',
      caption: const ['mirror', 'fetch'],
      kind: BlockKindVm.action,
      x: 280 + _m,
      y: 200 + _m,
      width: 210,
      rows: [
        _r(
          'trigger',
          started ? '14:02:10' : '',
          ins: 'write',
          tone: ValueTone.bound,
        ),
        _r('sent', f.sent, ins: '', outs: 'bound'),
        _r('ok', f.ok, ins: '', outs: 'bound'),
        _r('error', f.error, ins: '', outs: 'bound'),
      ],
    ),
    if (steps)
      FlowBlockVm(
        id: 'fw_report',
        icon: AppIcon.blockStepReport,
        title: 'fw_report',
        caption: const ['step_report'],
        step: firmware,
        x: 560 + _m,
        y: 320 + _m,
        rows: [
          _r('step', 'fetch_firmware', ins: '', outs: ''),
          _r('running', f.sent, ins: 'bound', outs: '', tone: ValueTone.bound),
          _r('done', f.ok, ins: 'bound', outs: '', tone: ValueTone.bound),
          _r('failed', f.error, ins: 'bound', outs: '', tone: ValueTone.bound),
          _r('cancelled', '', outs: ''),
          _r(
            'message',
            f.error,
            ins: 'bound',
            outs: '',
            tone: ValueTone.bound,
          ),
        ],
      ),
  ];
}

/// The wires of the canvas; without [steps], only the two action blocks.
List<FlowWireVm> _wires({bool steps = true}) => [
  const FlowWireVm('go', 'go', 'backup', 'trigger', writes: true),
  const FlowWireVm('go', 'go', 'firmware', 'trigger', writes: true),
  if (steps) ..._stepWires,
];

const _stepWires = [
  FlowWireVm('go', 'go', 'run', 'start'),
  FlowWireVm('backup', 'sent', 'backup_step', 'running'),
  FlowWireVm('backup', 'ok', 'backup_step', 'done'),
  FlowWireVm('backup', 'error', 'backup_step', 'failed'),
  FlowWireVm('firmware', 'sent', 'fw_report', 'running'),
  FlowWireVm('firmware', 'ok', 'fw_report', 'done'),
  FlowWireVm('firmware', 'error', 'fw_report', 'failed'),
  FlowWireVm('firmware', 'error', 'fw_report', 'message'),
];

const _palette = [
  PaletteEntryVm(
    title: 'Subscribe',
    icon: AppIcon.blockSubscribe,
    kind: PaletteKindVm.input,
    category: 'Sources',
  ),
  PaletteEntryVm(title: 'If', icon: AppIcon.blockIf, category: 'Logic'),
  PaletteEntryVm(
    title: 'Event gate',
    icon: AppIcon.blockEventGate,
    category: 'Logic',
  ),
  PaletteEntryVm(
    title: 'Run',
    icon: AppIcon.blockRun,
    category: 'Progress',
    description:
        'Starts a run of the pipeline; every step goes back to pending.',
  ),
  PaletteEntryVm(
    title: 'Step',
    icon: AppIcon.blockStep,
    category: 'Progress',
    description:
        'One step: running, done, failed or cancelled, with a message.',
  ),
  PaletteEntryVm(
    title: 'Step report',
    icon: AppIcon.blockStepReport,
    category: 'Progress',
    description: 'Reports into a step of this flow, picked by its id.',
  ),
  PaletteEntryVm(
    title: 'Action',
    icon: AppIcon.blockInvoke,
    kind: PaletteKindVm.output,
    category: 'Sinks',
  ),
  PaletteEntryVm(
    title: 'Publish',
    icon: AppIcon.blockPublish,
    kind: PaletteKindVm.output,
    category: 'Sinks',
  ),
];

void _none(Object? _) {}

/// The flow editor on `rollout`, its canvas coloured by [pipeline]'s run;
/// with [open], the pipeline popup over it. With [selected] =
/// `backup_step`, the inspector shows that step block. A [pipeline] with
/// no steps draws a canvas without step blocks, and the pipeline button
/// is off.
FlowEditorPage rolloutEditor(
  FlowPipelineVm pipeline, {
  bool open = false,
  String? selected,
}) {
  final steps = pipeline.run.steps.isNotEmpty;
  return FlowEditorPage(
    flowName: 'rollout',
    selected: selected,
    version: 3,
    status: FlowStatusVm.deployed,
    onValidate: () {},
    onClose: () {},
    onFlows: () {},
    onLogo: () {},
    paletteTab: PaletteTabVm.blocks,
    onPaletteTab: _none,
    palette: _palette,
    paletteClosed: const {'Sources', 'Sinks'},
    blocks: _canvas(pipeline.run, selected: selected, steps: steps),
    wires: _wires(steps: steps),
    onSelect: _none,
    onBind: _none,
    onRebind: _none,
    onUnbind: _none,
    onClear: () {},
    onMove: _none,
    onFieldChanged: _none,
    onFieldUnbind: _none,
    onFieldBind: _none,
    onProblem: _none,
    inspector: selected == null
        ? null
        : const InspectorHeadVm(
            kind: InspectorKindVm.logic,
            id: 'backup_step',
            icon: AppIcon.blockStep,
            description: "One step of the flow's progress. Wire an action's sent, ok and error into running, done and failed.",
          ),
    inspectorRows: selected == null
        ? const []
        : const [
            InspectorRowVm(
              id: 'id',
              name: 'Id',
              engine: 'id',
              editor: FieldEditorVm.text,
              value: 'back_up_config',
              pinned: true,
            ),
            InspectorRowVm(
              id: 'title',
              name: 'Title',
              engine: 'title',
              editor: FieldEditorVm.text,
              value: 'Back up config',
              pinned: true,
            ),
            InspectorRowVm(
              id: 'total',
              name: 'Total',
              engine: 'total',
              editor: FieldEditorVm.text,
              hint: 'only for a step that repeats',
              pinned: false,
            ),
            InspectorRowVm(
              id: 'stage',
              name: 'Stage',
              engine: 'stage',
              editor: FieldEditorVm.text,
              hint: 'from the graph: 2',
              pinned: false,
            ),
            InspectorRowVm(
              id: 'running',
              name: 'Running',
              engine: 'running',
              editor: FieldEditorVm.bound,
              value: '14:02:10',
              sourceBlock: 'backup',
              inPort: 'running',
              pinned: true,
              pinLocked: true,
            ),
            InspectorRowVm(
              id: 'done',
              name: 'Done',
              engine: 'done',
              editor: FieldEditorVm.bound,
              value: '14:03:22',
              sourceBlock: 'backup',
              inPort: 'done',
              pinned: true,
              pinLocked: true,
            ),
            InspectorRowVm(
              id: 'failed',
              name: 'Failed',
              engine: 'failed',
              editor: FieldEditorVm.bound,
              sourceBlock: 'backup',
              inPort: 'failed',
              pinned: true,
              pinLocked: true,
            ),
            InspectorRowVm(
              id: 'cancelled',
              name: 'Cancelled',
              engine: 'cancelled',
              editor: FieldEditorVm.text,
              inPort: 'cancelled',
              pinned: true,
            ),
            InspectorRowVm(
              id: 'message',
              name: 'Message',
              engine: 'message',
              editor: FieldEditorVm.text,
              inPort: 'message',
              pinned: true,
            ),
            InspectorRowVm(
              id: 'state',
              name: 'State',
              engine: 'state',
              editor: FieldEditorVm.output,
              value: 'done',
              pinned: true,
            ),
            InspectorRowVm(
              id: 'changed',
              name: 'Changed',
              engine: 'changed',
              editor: FieldEditorVm.output,
              pinned: false,
            ),
          ],
    summary: selected == null
        ? const FlowSummaryVm(name: 'rollout', facts: [FactVersion(3)])
        : null,
    pipeline: FlowPipelineHostVm(
      pipeline: pipeline,
      open: open,
      onOpen: () {},
      onClose: () {},
      onStep: _none,
      onRow: (_) {},
    ),
  );
}

// --- a flow of 14 steps in 6 stages, with long titles ---

/// A step id as Studio makes it from the title when the block is added
/// (ADR 0076): lower case, words joined by `_`, at most 32 characters,
/// cut after a whole word.
String _idOf(String title) {
  final id = title
      .toLowerCase()
      .replaceAll(RegExp('[^a-z0-9]+'), '_')
      .replaceAll(RegExp(r'^_+|_+$'), '');
  if (id.length <= 32) {
    return id;
  }
  final cut = id.substring(0, 32);
  return id[32] == '_' ? cut : cut.substring(0, cut.lastIndexOf('_'));
}

/// The repeat step of [manySteps] (one instance per tank controller),
/// with 16 instances: open it to scroll the popup down.
const manyRepeat = 'load_setpoints_into_every_tank';

FlowRunVm manySteps() {
  FlowStepVm s(
    String title,
    _S state,
    int stage, {
    int lane = 0,
    int? seconds,
    String? message,
    List<FlowStepInstanceVm> instances = const [],
  }) => FlowStepVm(
    id: _idOf(title),
    instances: instances,
    title: title,
    state: state,
    stage: stage,
    lane: lane,
    duration: seconds == null ? null : _s(seconds),
    message: message,
  );
  return FlowRunVm(
    pipeline: 'commissioning-line-2-with-a-long-pipeline-name',
    number: 104,
    state: FlowRunStateVm.running,
    elapsed: _s(3725),
    steps: [
      s(
        'Read the commissioning sheet from storage',
        _S.done,
        0,
        seconds: 3,
      ),
      s(
        'Check every PLC answers on Modbus TCP',
        _S.done,
        1,
        seconds: 41,
      ),
      s(
        'Check the S7 press and its safety relay',
        _S.done,
        1,
        lane: 1,
        seconds: 58,
      ),
      s(
        'Check BACnet controllers of hall 2',
        _S.done,
        1,
        lane: 2,
        seconds: 77,
      ),
      s(
        'Back up every broker before the change',
        _S.done,
        2,
        seconds: 602,
      ),
      s(
        'Stop the line and wait for the conveyor to empty',
        _S.done,
        2,
        lane: 1,
        seconds: 1210,
      ),
      s('Load recipes into the press', _S.running, 3, seconds: 845),
      s(
        'Load setpoints into every tank controller',
        _S.running,
        3,
        lane: 1,
        seconds: 845,
        instances: [
          for (var i = 1; i <= 16; i++)
            FlowStepInstanceVm(
              row: i - 1,
              label: i == 16 ? null : 'tank-${i.toString().padLeft(2, '0')}',
              state: switch (i) {
                10 => _S.failed,
                11 || 12 => _S.running,
                > 12 => _S.pending,
                _ => _S.done,
              },
              duration: i > 12 ? null : _s(40 + i * 7),
              message: i == 10
                  ? 'tank-10 refused setpoint 82.5 °C: above its limit'
                  : null,
            ),
        ],
      ),
      s(
        'Calibrate the flow meters of line 2',
        _S.failed,
        3,
        lane: 2,
        seconds: 312,
        message: 'meter FT-207 answered 0 for 5 min: check its loop power',
      ),
      s('Update the HMI screens', _S.pending, 3, lane: 3),
      s('Start the line at 10 % speed', _S.pending, 4),
      s('Watch the alarms for 15 min', _S.pending, 4, lane: 1),
      s('Ask the shift lead to sign off', _S.pending, 5),
      s(
        'Write the commissioning report and send it to the plant manager',
        _S.pending,
        5,
        lane: 1,
      ),
    ],
  );
}

/// A short pipeline: the three steps of `nightly-backup`, done.
FlowRunVm shortRun() => FlowRunVm(
  pipeline: 'nightly',
  number: 41,
  state: FlowRunStateVm.done,
  elapsed: _s(48),
  steps: [
    FlowStepVm(
      id: 'estimate',
      title: 'Estimate',
      state: _S.done,
      duration: _s(2),
    ),
    FlowStepVm(
      id: 'create_backup',
      title: 'Create backup',
      state: _S.done,
      stage: 1,
      duration: _s(39),
    ),
    FlowStepVm(
      id: 'send_to_s3',
      title: 'Send to S3',
      state: _S.done,
      stage: 2,
      duration: _s(7),
      message: 'sent as plant-2026-12-20.wyrm-backup',
    ),
  ],
);

// --- Flows: one flow of each kind of run ---

FlowsPage flowsWithProgress() => FlowsPage(
  vm: FlowsVm(
    site: 'plant',
    picked: 'rollout',
    pickedKey: 'wy/plant/dataflows/rollout',
    flows: [
      FlowRowVm(
        id: 'rollout',
        state: FlowStateTag.deployed,
        version: 3,
        blocks: 31,
        reads: const ['wy/plant/storage/rollout/go'],
        writes: const [
          'wy/plant/downstream/edge-01/sys',
          'wy/plant/storage/rollout/report',
        ],
        deployedBy: 'olena',
        run: rolloutRunning(),
      ),
      FlowRowVm(
        id: 'firmware-push-for-every-edge-router-of-hall-2',
        state: FlowStateTag.deployed,
        version: 8,
        blocks: 14,
        reads: const ['wy/plant/storage/fw/go'],
        writes: const ['wy/plant/downstream/mikrotik/hap/~act/run_command'],
        deployedBy: 'ivan',
        run: rolloutAt(5),
      ),
      FlowRowVm(
        id: 'nightly-backup',
        state: FlowStateTag.deployed,
        version: 2,
        blocks: 9,
        reads: const ['wy/plant/downstream/scheduler/night'],
        writes: const ['wy/plant/sys/backups'],
        deployedBy: 'admin',
        run: FlowRunVm(
          number: 41,
          state: FlowRunStateVm.done,
          elapsed: _s(48),
          steps: [
            FlowStepVm(
              id: 'estimate',
              title: 'Estimate',
              state: _S.done,
              duration: _s(2),
            ),
            FlowStepVm(
              id: 'create_backup',
              title: 'Create backup',
              state: _S.done,
              stage: 1,
              duration: _s(39),
            ),
            FlowStepVm(
              id: 'send_to_s3',
              title: 'Send to S3',
              state: _S.done,
              stage: 2,
              duration: _s(7),
              message: 'sent as plant-2026-12-20.wyrm-backup',
            ),
          ],
        ),
      ),
      FlowRowVm(
        id: 'line-reset',
        state: FlowStateTag.deployed,
        version: 5,
        blocks: 12,
        reads: const ['wy/plant/storage/line/reset'],
        writes: const ['wy/plant/downstream/s7-press/line/~set'],
        deployedBy: 'olena',
        run: FlowRunVm(
          number: 5,
          state: FlowRunStateVm.done,
          elapsed: _s(131),
          steps: [
            FlowStepVm(
              id: 'stop_conveyors',
              title: 'Stop conveyors',
              state: _S.done,
              duration: _s(12),
            ),
            FlowStepVm(
              id: 'drain_tank_1',
              title: 'Drain tank 1',
              state: _S.done,
              stage: 1,
              duration: _s(119),
            ),
            const FlowStepVm(
              id: 'drain_tank_2',
              title: 'Drain tank 2',
              state: _S.cancelled,
              stage: 1,
              lane: 1,
              message: 'skipped: tank 2 was already empty',
            ),
            const FlowStepVm(
              id: 'restart',
              title: 'Restart',
              state: _S.done,
              stage: 2,
            ),
          ],
        ),
      ),
      const FlowRowVm(
        id: 'tank-check',
        state: FlowStateTag.deployed,
        version: 1,
        blocks: 7,
        reads: ['wy/plant/downstream/modbus/tank'],
        writes: ['wy/plant/storage/tank/check'],
        deployedBy: 'olena',
        run: FlowRunVm(
          steps: [
            FlowStepVm(
              id: 'read_levels',
              title: 'Read levels',
              state: _S.pending,
            ),
            FlowStepVm(
              id: 'compare',
              title: 'Compare',
              state: _S.pending,
              stage: 1,
            ),
            FlowStepVm(
              id: 'raise_alarm',
              title: 'Raise alarm',
              state: _S.pending,
              stage: 2,
            ),
            FlowStepVm(
              id: 'write_result',
              title: 'Write result',
              state: _S.pending,
              stage: 2,
              lane: 1,
            ),
          ],
        ),
      ),
      const FlowRowVm(
        id: 'boiler-delta',
        state: FlowStateTag.deployed,
        version: 7,
        blocks: 4,
        reads: ['wy/plant/downstream/plc1/t1', 'wy/plant/downstream/plc1/t2'],
        writes: ['wy/plant/storage/boiler/delta'],
        deployedBy: 'admin',
      ),
    ],
  ),
  onNew: () {},
  onRow: _none,
  onEdit: _none,
);

// --- Flows reacting: a flow gains steps, then loses them ---

/// Flows as it reacts to a new deployed version, without a reload (ADR
/// 0076): 1, no flow has steps and there is no Progress column; 2,
/// `tank-check` v2 has steps and the column appears, the other cells
/// empty; 3, `tank-check` v3 has none again and the column goes away.
FlowsPage flowsSteps(int moment) {
  final steps = moment == 2;
  return FlowsPage(
    vm: FlowsVm(
      site: 'plant',
      picked: 'tank-check',
      pickedKey: 'wy/plant/dataflows/tank-check',
      flows: [
        FlowRowVm(
          id: 'tank-check',
          state: FlowStateTag.deployed,
          version: moment,
          blocks: steps ? 11 : 7,
          reads: const ['wy/plant/downstream/modbus/tank'],
          writes: const ['wy/plant/storage/tank/check'],
          deployedBy: 'olena',
          run: steps
              ? const FlowRunVm(
                  steps: [
                    FlowStepVm(
                      id: 'read_levels',
                      title: 'Read levels',
                      state: _S.pending,
                    ),
                    FlowStepVm(
                      id: 'compare',
                      title: 'Compare',
                      state: _S.pending,
                      stage: 1,
                    ),
                    FlowStepVm(
                      id: 'write_result',
                      title: 'Write result',
                      state: _S.pending,
                      stage: 2,
                    ),
                  ],
                )
              : null,
        ),
        const FlowRowVm(
          id: 'boiler-delta',
          state: FlowStateTag.deployed,
          version: 7,
          blocks: 4,
          reads: ['wy/plant/downstream/plc1/t1', 'wy/plant/downstream/plc1/t2'],
          writes: ['wy/plant/storage/boiler/delta'],
          deployedBy: 'admin',
        ),
        const FlowRowVm(
          id: 'hall-lights',
          state: FlowStateTag.deployed,
          version: 2,
          blocks: 6,
          reads: ['wy/plant/downstream/scheduler/hall'],
          writes: ['wy/plant/downstream/knx/hall/~set'],
          deployedBy: 'ivan',
        ),
      ],
    ),
    onNew: () {},
    onRow: _none,
    onEdit: _none,
  );
}

// --- Offline: what is not live is not shown as live ---

/// `rollout` while its site is away (offline.md §2): the run's number,
/// times and messages as the broker last sent them, with the stale mark;
/// no state is taken from a stale value, so every step's is not known.
FlowRunVm rolloutStale() {
  final r = rolloutRunning();
  return FlowRunVm(
    number: r.number,
    state: FlowRunStateVm.stale,
    elapsed: r.elapsed,
    steps: [
      for (final s in r.steps)
        FlowStepVm(
          id: s.id,
          title: s.title,
          state: _S.unknown,
          stage: s.stage,
          lane: s.lane,
          stageName: s.stageName,
          duration: s.duration,
          message: s.message,
          count: s.count,
          total: s.total,
          instances: [
            for (final i in s.instances)
              FlowStepInstanceVm(
                row: i.row,
                label: i.label,
                state: _S.unknown,
                duration: i.duration,
                message: i.message,
              ),
          ],
        ),
    ],
  );
}

/// A flow with steps whose progress is not read yet, or not of its shape:
/// every state not known.
FlowRunVm unknownRun() => FlowRunVm(
  steps: [
    for (final s in shortRun().steps)
      FlowStepVm(
        id: s.id,
        title: s.title,
        state: _S.unknown,
        stage: s.stage,
      ),
  ],
  state: FlowRunStateVm.unknown,
);

/// Flows with the site away: `rollout` stale, `nightly-backup` not known.
FlowsPage flowsOffline() => FlowsPage(
  vm: FlowsVm(
    site: 'plant',
    picked: 'rollout',
    pickedKey: 'wy/plant/dataflows/rollout',
    flows: [
      FlowRowVm(
        id: 'rollout',
        state: FlowStateTag.deployed,
        version: 3,
        blocks: 31,
        reads: const ['wy/plant/storage/rollout/go'],
        writes: const ['wy/plant/storage/rollout/report'],
        deployedBy: 'olena',
        run: rolloutStale(),
      ),
      FlowRowVm(
        id: 'nightly-backup',
        state: FlowStateTag.deployed,
        version: 2,
        blocks: 9,
        reads: const ['wy/plant/downstream/scheduler/night'],
        writes: const ['wy/plant/sys/backups'],
        deployedBy: 'admin',
        run: unknownRun(),
      ),
    ],
  ),
  onNew: () {},
  onRow: _none,
  onEdit: _none,
);
