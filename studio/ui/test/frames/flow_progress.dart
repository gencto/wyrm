// Prototype data of ADR 0076 (progress steps), kept as one test fixture.
// ignore_for_file: lines_longer_than_80_chars

import 'package:ui/flows/block_palette.dart';
import 'package:ui/flows/field_inspector.dart';
import 'package:ui/flows/flow_block_view.dart';
import 'package:ui/flows/flow_canvas.dart';
import 'package:ui/flows/flow_progress.dart';
import 'package:ui/flows/flow_progress_strip.dart';
import 'package:ui/flows/flow_status.dart';
import 'package:ui/indicators/flow_state_tag.dart';
import 'package:ui/pages/flow_editor_page.dart';
import 'package:ui/pages/flows_page.dart';

// The progress of a dataflow (ADR 0076, studio/docs/design/specs/
// flow-progress.md): the bar of each flow on Flows, and the strip above
// the canvas of the flow editor, from fixed data. Nothing here runs.

const _m = 16.0;

typedef _S = FlowStepStateVm;

Duration _s(int seconds) => Duration(seconds: seconds);

// --- the flow `rollout`: one site's brokers configured in five stages ---

/// The twelve instances of `Configure brokers` (a repeat over the rows of
/// a broker list, keyed by the row id): seven done, one failed, two
/// running, two not started.
List<FlowStepInstanceVm> _brokers({bool cancelled = false}) => [
  for (var i = 1; i <= 12; i++)
    FlowStepInstanceVm(
      key: 'edge-${i.toString().padLeft(2, '0')}',
      state: switch (i) {
        7 => _S.failed,
        9 || 10 => cancelled ? _S.cancelled : _S.running,
        11 || 12 => cancelled ? _S.cancelled : _S.pending,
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

/// The steps of `rollout` with the given states, in stage order.
List<FlowStepVm> _rollout({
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
    id: 'a1c4',
    title: 'Check inputs',
    state: check,
    duration: checkTime,
    message: check == _S.done ? '12 brokers, 1 firmware, site plant' : null,
  ),
  FlowStepVm(
    id: 'k3f9',
    title: 'Back up config',
    state: backup,
    stage: 1,
    duration: backupTime,
    message: switch (backup) {
      _S.done => 'backup-2026-12-20T14-03.wyrm-backup · 41 MiB',
      _S.running => 'part 7 of 12',
      _ => null,
    },
  ),
  FlowStepVm(
    id: 'x7q2',
    title: 'Fetch firmware',
    state: firmware,
    stage: 1,
    lane: 1,
    duration: firmwareTime,
    message: firmwareMessage,
  ),
  FlowStepVm(
    id: 'n0t1',
    title: 'Notify the team',
    state: notify,
    stage: 1,
    lane: 2,
    duration: notifyTime,
    message: notify == _S.done ? 'sent to #plant-ops' : null,
  ),
  FlowStepVm(
    id: 'tanks/cfg',
    title: 'Configure brokers',
    state: brokers,
    stage: 2,
    duration: brokersTime,
    instances: instances.isEmpty ? _pendingBrokers : instances,
  ),
  FlowStepVm(id: 'v3r1', title: 'Verify the line', state: verify, stage: 3),
  FlowStepVm(id: 'r9p0', title: 'Write the report', state: report, stage: 4),
];

final List<FlowStepInstanceVm> _pendingBrokers = [
  for (var i = 1; i <= 12; i++)
    FlowStepInstanceVm(
      key: 'edge-${i.toString().padLeft(2, '0')}',
      state: _S.pending,
    ),
];

/// `rollout` while it runs: the parallel stage done, `Configure brokers`
/// at 7 of 12 with one failed.
FlowRunVm rolloutRunning() => FlowRunVm(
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
    instances: _brokers(),
  ),
);

/// The five moments of one run of `rollout`, from its start to its end
/// (spec §4): all pending; the first stage runs; the parallel stage runs
/// with one step done; one fails while another still runs; the run ends
/// failed, the stages after it cancelled.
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
      brokers: _S.cancelled,
      verify: _S.cancelled,
      report: _S.cancelled,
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
  _S.pending => (sent: '', ok: '', error: ''),
  _S.running => (sent: '14:02:10', ok: '', error: ''),
  _S.done => (sent: '14:02:10', ok: '14:03:22', error: ''),
  _S.failed => (sent: '14:02:10', ok: '', error: '14:03:01 · not found'),
  _S.cancelled => (sent: '', ok: '', error: ''),
};

List<FlowBlockVm> _canvas(FlowRunVm run, {String? selected}) {
  final backup = _of(run, 'k3f9');
  final firmware = _of(run, 'x7q2');
  final b = _events(backup);
  final f = _events(firmware);
  final started = run.number != null;
  return [
    FlowBlockVm(
      id: 'go',
      title: 'go',
      caption: const ['storage/rollout'],
      kind: BlockKindVm.node,
      x: 20 + _m,
      y: 200 + _m,
      width: 200,
      rows: [_r('go', started ? 'true' : 'false', ins: '', outs: 'bound')],
    ),
    FlowBlockVm(
      id: 'run',
      title: 'run',
      caption: const ['run'],
      x: 280 + _m,
      y: 390 + _m,
      width: 200,
      selected: selected == 'run',
      rows: [
        _r('start', started ? 'true' : '', ins: 'bound', tone: ValueTone.bound),
        _r('cancel', ''),
        _r('pipeline', run.pipeline),
        _r('state', run.state.name, ins: ''),
        _r('done', '', ins: ''),
        _r('failed', '', ins: ''),
      ],
    ),
    FlowBlockVm(
      id: 'backup',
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
    FlowBlockVm(
      id: 'backup_step',
      title: 'backup_step',
      caption: const ['step'],
      step: backup,
      x: 560 + _m,
      y: 20 + _m,
      selected: selected == 'backup_step',
      rows: [
        _r('id', 'k3f9', ins: '', outs: '', label: 'Id'),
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
    FlowBlockVm(
      id: 'fw_report',
      title: 'fw_report',
      caption: const ['step_report'],
      step: firmware,
      x: 560 + _m,
      y: 320 + _m,
      rows: [
        _r('step', 'x7q2 · Fetch firmware', ins: '', outs: ''),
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

const _wires = [
  FlowWireVm('go', 'go', 'run', 'start'),
  FlowWireVm('go', 'go', 'backup', 'trigger', writes: true),
  FlowWireVm('go', 'go', 'firmware', 'trigger', writes: true),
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
    kind: PaletteKindVm.input,
    category: 'Sources',
  ),
  PaletteEntryVm(title: 'If', category: 'Logic'),
  PaletteEntryVm(title: 'Event gate', category: 'Logic'),
  PaletteEntryVm(
    title: 'Run',
    category: 'Progress',
    description:
        'Starts a run of the pipeline; every step goes back to pending.',
  ),
  PaletteEntryVm(
    title: 'Step',
    category: 'Progress',
    description:
        'One step: running, done, failed or cancelled, with a message.',
  ),
  PaletteEntryVm(
    title: 'Step report',
    category: 'Progress',
    description: 'Reports into a step of this flow, picked by its id.',
  ),
  PaletteEntryVm(
    title: 'Action',
    kind: PaletteKindVm.output,
    category: 'Sinks',
  ),
  PaletteEntryVm(
    title: 'Publish',
    kind: PaletteKindVm.output,
    category: 'Sinks',
  ),
];

void _none(Object? _) {}

/// The flow editor on `rollout` with [progress] above the canvas; the
/// canvas follows the run's states. With [selected] = `backup_step`, the
/// inspector shows that step block.
FlowEditorPage rolloutEditor(FlowProgressVm progress, {String? selected}) =>
    FlowEditorPage(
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
      blocks: _canvas(progress.run, selected: selected),
      wires: _wires,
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
                value: 'k3f9',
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
      progress: progress,
      onStep: _none,
      onStripToggle: () {},
      onCancelRun: () {},
    );

// --- a flow of 14 steps in 6 stages, with long titles ---

FlowRunVm manySteps() {
  FlowStepVm s(
    String id,
    String title,
    _S state,
    int stage, {
    int lane = 0,
    int? seconds,
    String? message,
  }) => FlowStepVm(
    id: id,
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
        's01',
        'Read the commissioning sheet from storage',
        _S.done,
        0,
        seconds: 3,
      ),
      s(
        's02',
        'Check every PLC answers on Modbus TCP',
        _S.done,
        1,
        seconds: 41,
      ),
      s(
        's03',
        'Check the S7 press and its safety relay',
        _S.done,
        1,
        lane: 1,
        seconds: 58,
      ),
      s(
        's04',
        'Check BACnet controllers of hall 2',
        _S.done,
        1,
        lane: 2,
        seconds: 77,
      ),
      s(
        's05',
        'Back up every broker before the change',
        _S.done,
        2,
        seconds: 602,
      ),
      s(
        's06',
        'Stop the line and wait for the conveyor to empty',
        _S.done,
        2,
        lane: 1,
        seconds: 1210,
      ),
      s('s07', 'Load recipes into the press', _S.running, 3, seconds: 845),
      s(
        's08',
        'Load setpoints into every tank controller',
        _S.running,
        3,
        lane: 1,
        seconds: 845,
      ),
      s(
        's09',
        'Calibrate the flow meters of line 2',
        _S.failed,
        3,
        lane: 2,
        seconds: 312,
        message: 'meter FT-207 answered 0 for 5 min: check its loop power',
      ),
      s('s10', 'Update the HMI screens', _S.pending, 3, lane: 3),
      s('s11', 'Start the line at 10 % speed', _S.pending, 4),
      s('s12', 'Watch the alarms for 15 min', _S.pending, 4, lane: 1),
      s('s13', 'Ask the shift lead to sign off', _S.pending, 5),
      s(
        's14',
        'Write the commissioning report and send it to the plant manager',
        _S.pending,
        5,
        lane: 1,
      ),
    ],
  );
}

// --- Flows: one flow of each kind of run ---

FlowsPage flowsWithProgress({bool narrow = false}) => FlowsPage(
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
              id: 'b1',
              title: 'Estimate',
              state: _S.done,
              duration: _s(2),
            ),
            FlowStepVm(
              id: 'b2',
              title: 'Create backup',
              state: _S.done,
              stage: 1,
              duration: _s(39),
            ),
            FlowStepVm(
              id: 'b3',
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
          state: FlowRunStateVm.cancelled,
          elapsed: _s(131),
          steps: [
            FlowStepVm(
              id: 'l1',
              title: 'Stop conveyors',
              state: _S.done,
              duration: _s(12),
            ),
            FlowStepVm(
              id: 'l2',
              title: 'Drain tank 1',
              state: _S.cancelled,
              stage: 1,
              duration: _s(119),
              message: 'cancelled by olena',
            ),
            FlowStepVm(
              id: 'l3',
              title: 'Drain tank 2',
              state: _S.cancelled,
              stage: 1,
              lane: 1,
              duration: _s(119),
              message: 'cancelled by olena',
            ),
            const FlowStepVm(
              id: 'l4',
              title: 'Restart',
              state: _S.cancelled,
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
            FlowStepVm(id: 't1', title: 'Read levels', state: _S.pending),
            FlowStepVm(id: 't2', title: 'Compare', state: _S.pending, stage: 1),
            FlowStepVm(
              id: 't3',
              title: 'Raise alarm',
              state: _S.pending,
              stage: 2,
            ),
            FlowStepVm(
              id: 't4',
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
