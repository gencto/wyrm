import 'dart:io';
import 'dart:typed_data';

import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/flow_editor/actions/close_pipeline_action.dart';
import 'package:business/redux/flow_editor/actions/leave_block_action.dart';
import 'package:business/redux/flow_editor/actions/open_instance_action.dart';
import 'package:business/redux/flow_editor/actions/open_pipeline_action.dart';
import 'package:business/redux/flow_editor/actions/open_repeat_row_action.dart';
import 'package:business/redux/flow_editor/actions/pick_step_action.dart';
import 'package:business/redux/flow_editor/actions/set_flow_ports_action.dart';
import 'package:business/redux/flow_editor/actions/set_watch_refused_action.dart';
import 'package:business/redux/flow_editor/actions/show_repeat_row_action.dart';
import 'package:business/wyrm/decode/decoded.dart';
import 'package:business/wyrm/decode/flow_def.dart';
import 'package:business/wyrm/decode/flow_progress.dart';
import 'package:business/wyrm/decode/live_value.dart';
import 'package:business/wyrm/decode/plain_value.dart';
import 'package:business/wyrm/flow_run.dart';
import 'package:business/wyrm/flow_steps.dart';
import 'package:business/wyrm/flow_view/flow_view.dart';
import 'package:business/wyrm/flow_view/row_bar_view.dart';
import 'package:business/wyrm/mappers/flow_blocks.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/flow_draft.dart';
import 'package:models/flow_progress.dart';
import 'package:models/flow_run_state.dart';
import 'package:models/flow_step_state.dart';
import 'package:models/freshness.dart';
import 'package:models/live_value.dart';
import 'package:models/repeat_progress.dart';
import 'package:models/repeat_row.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'support/fake_wyrm.dart';

/// The steps of a flow and the progress of their runs (ADR 0076): the
/// progress map decoded at its one boundary, the steps found in `~def`
/// before any run, their columns and lanes, the run laid over them as the
/// broker sends it (stale and unknown kept apart), and the editor's
/// pipeline popup.
void main() {
  /// A spec fixture's sample, decoded as it arrives (spec/fixtures).
  LiveValue fixture(String name) {
    final hex = File(
      '../../spec/fixtures/$name.cbor.hex',
    ).readAsStringSync().trim();
    final bytes = Uint8List.fromList([
      for (var i = 0; i < hex.length; i += 2)
        int.parse(hex.substring(i, i + 2), radix: 16),
    ]);
    return liveValueOf(Sample.fromCbor(bytes));
  }

  FlowDraft draft(Map<String, Object?> def) =>
      switch (flowReadOf(def['id']! as String, Value.from(def))) {
        Valid(:final value) => value.draft,
        final Invalid<FlowRead> i => fail('$i'),
      };

  const ts = 1760000000123456; // TS of spec/fixtures/gen.py
  DateTime at(int us) => DateTime.fromMicrosecondsSinceEpoch(us, isUtc: true);

  group('the decoder', () {
    test('the fixture of a run: its steps, times, message and count', () {
      final p = flowProgressOf(fixture('val_flow_progress').value).orNull!;
      expect(
        (p.pipeline, p.run, p.state, p.start, p.end),
        ('main', 3, FlowRunState.running, at(ts), null),
      );
      expect(p.steps.keys.toList()..sort(), ['backup', 'j1/copy', 'notify']);
      final backup = p.steps['backup']!;
      expect(
        (backup.state, backup.start, backup.end),
        (FlowStepState.done, at(ts), at(ts + 400000)),
      );
      final copy = p.steps['j1/copy']!;
      expect(
        (copy.state, copy.message, copy.count, copy.total),
        (FlowStepState.running, 'file 2 of 5', 1, 5),
      );
      expect(p.steps['notify']!.state, FlowStepState.pending);
      expect(p.repeated, isEmpty);
    });

    test('the fixture of a repeat: the instances and their aggregate', () {
      final p = flowProgressOf(
        fixture('val_flow_progress_repeat').value,
      ).orNull!;
      expect(
        p.repeated['r/work'],
        RepeatProgress(
          state: FlowStepState.running,
          instances: 3,
          done: 1,
          failed: 1,
          running: 1,
          rows: const [
            RepeatRow(row: 0, step: 'r/0/work', label: 'a'),
            RepeatRow(row: 1, step: 'r/1/work', label: 'a'),
            RepeatRow(row: 2, step: 'r/2/work'),
          ].lock,
        ),
      );
      expect(p.steps['r/1/work']!.message, 'timeout');
    });

    test('rows come in row order, whatever order the map gives', () {
      final p = flowProgressOf(
        plainValueOf({
          'pipeline': 'main',
          'run': 1,
          'state': 'running',
          'steps': <String, Object?>{},
          'repeated': {
            'r/work': {
              'state': 'running',
              'instances': 3,
              'done': 0,
              'failed': 0,
              'running': 0,
              'rows': [
                {'row': 10, 'step': 'r/10/work'},
                {'row': 2, 'step': 'r/2/work', 'label': 'x'},
                {'row': 0, 'step': 'r/0/work', 'label': 'x'},
              ],
            },
          },
        }),
      ).orNull!;
      expect([for (final r in p.repeated['r/work']!.rows) r.row], [0, 2, 10]);
    });

    test('a field of another type is refused with its name', () {
      final good = <String, Object?>{
        'pipeline': 'main',
        'run': 1,
        'state': 'running',
        'steps': {
          'backup': {'state': 'done'},
        },
      };
      for (final (change, field, reason)
          in <
            (
              Map<String, Object?>,
              String,
              String,
            )
          >[
            ({'pipeline': 3}, 'pipeline', 'not a text'),
            ({'run': '1'}, 'run', 'not a whole number'),
            ({'state': 'cancelled'}, 'state', 'not a known name'),
            ({'state': null}, 'state', 'missing'),
            ({'start': 'now'}, 'start', 'not a whole number'),
            ({'steps': 'all'}, 'steps', 'not a map'),
            (
              {
                'steps': {
                  'backup': {'state': 'skipped'},
                },
              },
              'steps.backup.state',
              'not a known name',
            ),
            (
              {
                'steps': {
                  'backup': {'state': 'done', 'message': 4},
                },
              },
              'steps.backup.message',
              'not a text',
            ),
            (
              {
                'repeated': {
                  'r/work': {
                    'state': 'running',
                    'instances': 'three',
                    'done': 0,
                    'failed': 0,
                    'running': 0,
                    'rows': <Object?>[],
                  },
                },
              },
              'repeated.r/work.instances',
              'not a whole number',
            ),
            (
              {
                'repeated': {
                  'r/work': {
                    'state': 'running',
                    'instances': 1,
                    'done': 0,
                    'failed': 0,
                    'running': 1,
                    'rows': [
                      {'row': 0, 'step': 1},
                    ],
                  },
                },
              },
              'repeated.r/work.rows[0].step',
              'not a text',
            ),
            (
              {
                'repeated': {
                  'r/work': {
                    'state': 'running',
                    'instances': 1,
                    'done': 0,
                    'failed': 0,
                    'running': 1,
                    'rows': [
                      {'step': 'r/0/work'},
                    ],
                  },
                },
              },
              'repeated.r/work.rows[0].row',
              'missing',
            ),
            (
              {
                'repeated': {
                  'r/work': {
                    'state': 'running',
                    'instances': 1,
                    'done': 0,
                    'failed': 0,
                    'running': 1,
                    'rows': {'a': 'r/a/work'},
                  },
                },
              },
              'repeated.r/work.rows',
              'not a list',
            ),
          ]) {
        final value = {...good, ...change}..removeWhere((_, v) => v == null);
        final got = flowProgressOf(plainValueOf(value));
        expect(got, isA<Invalid<FlowProgress>>(), reason: '$change');
        final i = got as Invalid<FlowProgress>;
        expect((i.field, i.reason), (field, reason), reason: '$change');
      }
      expect(
        flowProgressOf(plainValueOf('running')),
        const Invalid<FlowProgress>('flow progress', '', 'not a map'),
      );
      expect(flowProgressOf(plainValueOf(good)), isA<Valid<FlowProgress>>());
    });
  });

  group('the steps of a definition', () {
    test('step blocks, reporters and action blocks, before any run', () {
      final steps = flowStepsOf(
        draft({
          'id': 'f',
          'nodes': {
            'start': {'type': 'run'},
            'backup': {
              'type': 'step',
              'id': 'backup',
              'title': 'Back up config',
              'total': 3,
            },
            'fetch': {
              'type': 'invoke',
              'target': 'downstream/m/x',
              'action': 'fetch',
              'step': 'fetch',
            },
            'fetch_step': {'type': 'step', 'id': 'fetch'},
            'report': {'type': 'step_report', 'step': 'backup'},
            'night': {'type': 'step', 'id': 'night', 'pipeline': 'nightly'},
          },
          'edges': [
            ['start.start', 'backup.running'],
            ['backup.state', 'fetch.trigger'],
          ],
        }),
      );
      expect(
        [for (final s in steps.steps) (s.name, s.pipeline, s.column)],
        [('backup', 'main', 0), ('fetch', 'main', 1), ('night', 'nightly', 0)],
      );
      expect(steps.steps.first.title, 'Back up config');
      expect(steps.steps.first.total, 3);
      // the title defaults to the id
      expect(steps.steps[1].title, 'fetch');
      expect(steps.reports.unlock, {
        'backup': 'backup',
        'fetch_step': 'fetch',
        'night': 'night',
        'fetch': 'fetch',
        'report': 'backup',
      });
    });

    test('a flow without step blocks has none', () {
      expect(
        flowStepsOf(
          draft({
            'id': 'f',
            'nodes': {
              'a': {'type': 'add'},
            },
          }),
        ),
        FlowSteps.none,
      );
    });

    test('steps inside a custom block, and a step id given by an input', () {
      final steps = flowStepsOf(
        draft({
          'id': 'f',
          'nodes': {
            'j1': {
              'type': 'block:job',
              'values': {'which': 'outer'},
            },
            'outer': {'type': 'step', 'id': 'outer'},
          },
          'blocks': {
            'job': {
              'inputs': [
                {'name': 'which', 'to': 'tell.step'},
              ],
              'outputs': <Object?>[],
              'nodes': {
                'copy': {'type': 'step', 'id': 'copy'},
                'tell': {'type': 'step_report'},
                'own': {'type': 'step_report', 'step': 'copy'},
              },
              'edges': <Object?>[],
            },
          },
        }),
      );
      expect(
        [for (final s in steps.steps) s.name]..sort(),
        ['j1/copy', 'outer'],
      );
      // drawn as the instance on the canvas
      expect(steps.steps.firstWhere((s) => s.name == 'j1/copy').block, 'j1');
      expect(steps.reports['j1/own'], 'j1/copy');
      expect(steps.reports['j1/tell'], 'outer');
    });

    test('a step inside a repeat is one row for all its instances', () {
      final steps = flowStepsOf(
        draft({
          'id': 'f',
          'nodes': {
            'r': {'type': 'repeat', 'block': 'per_device'},
          },
          'blocks': {
            'per_device': {
              'inputs': <Object?>[],
              'outputs': <Object?>[],
              'nodes': {
                'work': {'type': 'step', 'id': 'work'},
              },
              'edges': <Object?>[],
            },
          },
        }),
      );
      expect(steps.steps.single.name, 'r/work');
      expect(steps.steps.single.repeated, isTrue);
      expect(steps.steps.single.block, 'r');
    });

    test('a named stage is one column at the least depth of its steps; '
        'lanes go by depth, then the canvas from the top', () {
      final steps = flowStepsOf(
        draft({
          'id': 'f',
          'nodes': {
            'go': {'type': 'run'},
            'a': {'type': 'step', 'id': 'a', 'stage': 'prepare'},
            'b': {'type': 'step', 'id': 'b'},
            'c': {'type': 'step', 'id': 'c', 'stage': 'prepare'},
            'd': {'type': 'step', 'id': 'd'},
            'e': {'type': 'step', 'id': 'e'},
          },
          'edges': [
            ['go.start', 'a.running'],
            ['a.state', 'b.running'],
            ['b.state', 'c.running'],
            ['go.start', 'd.running'],
            ['go.start', 'e.running'],
          ],
          'layout': {
            'd': [0, 300],
            'e': [0, 100],
          },
        }),
      );
      String where(String n) {
        final s = steps.steps.firstWhere((x) => x.name == n);
        return '${s.column}.${s.lane} ${s.stage ?? '-'}';
      }

      // `prepare` stands at the depth of `a` (1), before `d`/`e` there
      expect(where('a'), '0.0 prepare');
      expect(where('c'), '0.1 prepare');
      expect(where('e'), '1.0 -');
      expect(where('d'), '1.1 -');
      expect(where('b'), '2.0 -');
    });
  });

  group('the run over the steps', () {
    final steps = flowStepsOf(
      draft({
        'id': 'f',
        'nodes': {
          'backup': {'type': 'step', 'id': 'backup'},
          'later': {'type': 'step', 'id': 'later'},
          'r': {'type': 'repeat', 'block': 'b'},
        },
        'edges': [
          ['backup.state', 'later.running'],
        ],
        'blocks': {
          'b': {
            'inputs': <Object?>[],
            'outputs': <Object?>[],
            'nodes': {
              'work': {'type': 'step', 'id': 'work'},
            },
            'edges': <Object?>[],
          },
        },
      }),
    );
    final value = LiveValue(
      time: at(ts + 900000),
      value: plainValueOf({
        'pipeline': 'main',
        'run': 2,
        'state': 'running',
        'start': ts,
        'steps': {
          'backup': {'state': 'done', 'start': ts, 'end': ts + 400000},
          'r/0/work': {'state': 'running', 'start': ts + 400000},
        },
        'repeated': {
          'r/work': {
            'state': 'running',
            'instances': 1,
            'done': 0,
            'failed': 0,
            'running': 1,
            'rows': [
              {'row': 0, 'step': 'r/0/work', 'label': 'a'},
            ],
          },
        },
      }),
    );

    test('live: as the broker sends it, durations at the clock', () {
      final run = flowRunOf(
        steps.steps,
        value: value,
        freshness: Freshness.live,
        now: at(ts + 1000000),
      )!;
      expect(
        (run.number, run.state, run.stale, run.elapsed, run.ticking),
        (2, FlowRunState.running, false, const Duration(seconds: 1), true),
      );
      final byName = {for (final s in run.steps) s.step.name: s};
      expect(byName['backup']!.state, FlowStepState.done);
      expect(byName['backup']!.duration, const Duration(milliseconds: 400));
      // a step the map does not name has not been reached
      expect(byName['later']!.state, FlowStepState.pending);
      final r = byName['r/work']!;
      expect(r.state, FlowStepState.running);
      expect(
        (r.instances.single.row, r.instances.single.label),
        (0, 'a'),
      );
      expect(r.instances.single.duration, const Duration(milliseconds: 600));
    });

    test('stale: the number, times and messages kept, every state not '
        'known (offline.md §2 rule 1), times at the value', () {
      final run = flowRunOf(
        steps.steps,
        value: value,
        freshness: Freshness.stale,
        now: at(ts + 9000000),
      )!;
      expect(
        (run.number, run.state, run.stale, run.ticking),
        (2, null, true, false),
      );
      expect(run.elapsed, const Duration(milliseconds: 900));
      expect({for (final s in run.steps) s.state}, {null});
      expect(run.steps.first.duration, const Duration(milliseconds: 400));
      final r = run.steps.firstWhere((s) => s.step.repeated);
      expect(r.instances.single.state, isNull);
      expect(stepMarksOf(steps, run)['backup'], const StepMark(null));
    });

    test('unknown freshness: not drawn as stale, every state not known', () {
      final run = flowRunOf(
        steps.steps,
        value: value,
        freshness: Freshness.unknown,
        now: at(ts),
      )!;
      expect((run.number, run.state, run.stale), (null, null, false));
      expect({for (final s in run.steps) s.state}, {null});
    });

    test('no value, or one Studio cannot read: every state not known', () {
      for (final v in [
        null,
        LiveValue(time: at(ts), value: plainValueOf({'run': 'x'})),
      ]) {
        final run = flowRunOf(
          steps.steps,
          value: v,
          freshness: Freshness.live,
          now: at(ts),
        )!;
        expect(run.state, isNull);
        expect(run.number, isNull);
        expect({for (final s in run.steps) s.state}, {null});
      }
    });

    test('never run: no number; idle', () {
      final run = flowRunOf(
        steps.steps,
        value: LiveValue(
          time: at(ts),
          value: plainValueOf({
            'pipeline': 'main',
            'run': 0,
            'state': 'idle',
            'steps': <String, Object?>{},
          }),
        ),
        freshness: Freshness.live,
        now: at(ts),
      )!;
      expect((run.number, run.state), (null, FlowRunState.idle));
    });

    test('a block that reports into a step takes its state', () {
      final run = flowRunOf(
        steps.steps,
        value: value,
        freshness: Freshness.live,
        now: null,
      );
      final marks = stepMarksOf(steps, run);
      expect(marks['backup'], const StepMark(FlowStepState.done));
      expect(marks['later'], const StepMark(FlowStepState.pending));
      expect(marks['r/work'], const StepMark(FlowStepState.running));
      expect(stepMarksOf(steps, null), isEmpty);
    });

    test('progress keys', () {
      const base = 'wy/p/dataflows';
      expect(progressPattern(base), 'wy/p/dataflows/*/progress/*');
      expect(flowProgressPattern(base, 'f'), 'wy/p/dataflows/f/progress/*');
      expect(isProgressKey(base, '$base/f/progress/main'), isTrue);
      expect(isProgressKey(base, '$base/f'), isFalse);
      expect(isProgressKey(base, '$base/f/nodes/n'), isFalse);
      expect(isProgressKey(base, '$base/f/progress/main/x'), isFalse);
    });
  });

  group('the editor', () {
    final deployed = draft({
      'id': 'f',
      'version': 2,
      'nodes': {
        'backup': {'type': 'step', 'id': 'backup'},
        'r': {'type': 'repeat', 'block': 'b'},
      },
      'blocks': {
        'b': {
          'inputs': <Object?>[],
          'outputs': <Object?>[],
          'nodes': {
            'work': {'type': 'step', 'id': 'work'},
          },
          'edges': <Object?>[],
        },
      },
    });

    AppState opened(AppState s) => s.copyWith.flowEditor(
      flowId: 'f',
      route: 'f',
      draft: deployed,
      deployed: deployed,
    );

    test('it follows its progress while open; a new flow from its first '
        'deploy', () {
      final s = opened(AppState.initial()).copyWith.site(name: 'p');
      expect(
        followOf(s, flowBaseOf(s, 'f')).watch,
        contains('wy/p/dataflows/f/progress/*'),
      );
      final fresh = s.copyWith.flowEditor(route: newFlowId, deployed: null);
      expect(
        followOf(
          fresh,
          flowBaseOf(fresh, newFlowId),
        ).watch.where((k) => k.contains('/progress/')),
        isEmpty,
      );
      final deployedNew = fresh.copyWith.flowEditor(
        deployed: deployed.copyWith(id: 'night'),
      );
      expect(
        followOf(deployedNew, flowBaseOf(deployedNew, newFlowId)).watch,
        contains('wy/p/dataflows/night/progress/*'),
      );
    });

    test('the pipeline: open, a repeated pill opens in place, a step pill '
        'selects its block and closes', () {
      final store = fakeStore(initial: opened(AppState.initial()));
      expect(SelectFlowEditor(store.state).run!.steps.length, 2);

      store.dispatchSync(OpenPipelineAction());
      expect(store.state.flowEditor.pipelineOpen, isTrue);
      expect(store.state.clock.now, isNotNull);

      store.dispatchSync(PickStepAction('r/work'));
      expect(store.state.flowEditor.pipelineRow, 'r/work');
      expect(store.state.flowEditor.pipelineOpen, isTrue);
      store.dispatchSync(PickStepAction('r/work'));
      expect(store.state.flowEditor.pipelineRow, isNull);

      store.dispatchSync(PickStepAction('backup'));
      expect(store.state.flowEditor.pipelineOpen, isFalse);
      expect(store.state.flowEditor.selectedBlock, 'backup');
      expect(SelectFlowEditor(store.state).pipelineSelected, 'backup');

      store
        ..dispatchSync(OpenPipelineAction())
        ..dispatchSync(ClosePipelineAction());
      expect(store.state.flowEditor.pipelineOpen, isFalse);
      // a step no longer in the flow: nothing
      final before = store.state;
      store.dispatchSync(PickStepAction('gone'));
      expect(identical(store.state, before), isTrue);
    });

    test('step blocks take their step state on the canvas; stale leaves '
        'them not known', () {
      final base = opened(
        AppState.initial(),
      ).copyWith.site(name: 'p', connected: true);
      AppState withRun(AppState s, {bool restored = false}) => s.copyWith.live(
        values: s.live.values.add(
          'wy/p/dataflows/f/progress/main',
          LiveValue(
            time: at(ts),
            value: plainValueOf({
              'pipeline': 'main',
              'run': 1,
              'state': 'running',
              'steps': {
                'backup': {'state': 'done'},
              },
              'repeated': {
                'r/work': {
                  'state': 'running',
                  'instances': 0,
                  'done': 0,
                  'failed': 0,
                  'running': 0,
                  'rows': <Object?>[],
                },
              },
            }),
          ),
        ),
        restored: restored
            ? s.live.restored.add('wy/p/dataflows/f/progress/main')
            : s.live.restored,
      );
      StepMark? markOf(AppState s, String block) {
        final store = fakeStore(initial: s);
        return flowViewOf(
          store.state,
          Waiting(store.isWaiting),
          'f',
        ).blocks.firstWhere((b) => b.id == block).step;
      }

      // no progress read yet: not known, drawn as such
      expect(markOf(base, 'backup'), const StepMark(null));
      expect(
        markOf(withRun(base), 'backup'),
        const StepMark(FlowStepState.done),
      );
      expect(
        markOf(withRun(base, restored: true), 'backup'),
        const StepMark(null),
      );
    });

    test('a flow never deployed has no steps: the button is off', () {
      final s = AppState.initial().copyWith.flowEditor(
        draft: deployed,
        route: newFlowId,
      );
      expect(SelectFlowEditor(s).run, isNull);
    });
    group('a row of the repeat (spec 06 0.2.44)', () {
      LiveValue v(Object? x) => LiveValue(time: at(ts), value: plainValueOf(x));
      RowBarView? bar(Store<AppState> s) => SelectFlowEditor(s.state).rowBar;

      test(
        'a repeat opens at row 0; the picker, the values, gone and back',
        () {
          final store = fakeStore(
            initial: opened(AppState.initial()).copyWith.site(name: 'p'),
          );
          final r = flowViewOf(
            store.state,
            Waiting(store.isWaiting),
            'f',
          ).blocks.firstWhere((b) => b.id == 'r');
          expect((r.openable, r.opensRow), (true, true));
          expect(bar(store), isNull);

          store.dispatchSync(OpenInstanceAction('r'));
          final frames = store.state.flowEditor.frames;
          expect((frames.single.instance, frames.single.row), ('r', 0));
          expect(frames.single.block, 'b');
          expect(engineIdOf(frames, 'work'), 'r/0/work');
          expect(watchNodesOf(frames).unlock, ['r/0', 'r']);
          expect(
            followOf(store.state, flowBaseOf(store.state, 'f')).nodes.unlock,
            ['r/0', 'r'],
            reason: 'what the watch shows follows the frames',
          );
          expect(
            bar(store),
            const RowBarView(
              repeat: 'r',
              block: 'b',
              row: 0,
              state: RowRunState.waiting,
            ),
          );

          store.dispatchSync(
            SetFlowPortsAction({
              'param:r.block': v('b'),
              'out:r.count': v(3),
              'param:r/0/work.id': v('work'),
            }),
          );
          expect(bar(store)!.state, RowRunState.running);
          expect((bar(store)!.count, bar(store)!.hasNext), (3, true));
          expect(bar(store)!.hasPrevious, isFalse);

          store.dispatchSync(SetFlowPortsAction(const {}, gone: {'r/0/work'}));
          expect(bar(store)!.state, RowRunState.stopped, reason: 'not stale');
          expect(
            store.state.flowEditor.ports.containsKey('param:r/0/work.id'),
            isFalse,
          );

          store.dispatchSync(ShowRepeatRowAction(2));
          expect(store.state.flowEditor.frames.single.row, 2);
          expect(watchNodesOf(store.state.flowEditor.frames).unlock, [
            'r/2',
            'r',
          ]);
          expect(
            bar(store)!.state,
            RowRunState.waiting,
            reason: "the row before's values go",
          );
          final before = store.state;
          store
            ..dispatchSync(ShowRepeatRowAction(2))
            ..dispatchSync(ShowRepeatRowAction(-1));
          expect(identical(store.state, before), isTrue);

          store.dispatchSync(SetWatchRefusedAction(Status.invalidParameter));
          expect(bar(store)!.state, RowRunState.unseen);

          store.dispatchSync(LeaveBlockAction());
          expect(store.state.flowEditor.frames, isEmpty);
          expect(watchNodesOf(store.state.flowEditor.frames), isEmpty);
          expect(bar(store), isNull);
        },
      );

      test('a row picked in the pipeline opens there, also from inside a '
          'block', () {
        final store = fakeStore(initial: opened(AppState.initial()));
        final work = editorStepsOf(
          store.state,
        ).steps.firstWhere((s) => s.name == 'r/work');
        expect(work.repeat.unlock, ['r']);
        expect(
          editorStepsOf(
            store.state,
          ).steps.firstWhere((s) => s.name == 'backup').repeat,
          isEmpty,
        );
        store
          ..dispatchSync(OpenPipelineAction())
          ..dispatchSync(PickStepAction('r/work'))
          ..dispatchSync(OpenRepeatRowAction.ofStep('r/work', 4));
        final fe = store.state.flowEditor;
        expect((fe.pipelineOpen, fe.pipelineRow), (false, null));
        expect(fe.frames.single.row, 4);

        store.dispatchSync(OpenRepeatRowAction.ofStep('r/work', 1));
        expect(store.state.flowEditor.frames.single.row, 1);

        final before = store.state;
        store
          ..dispatchSync(OpenRepeatRowAction.ofStep('backup', 1))
          ..dispatchSync(OpenRepeatRowAction.ofStep('nope', 1));
        expect(identical(store.state, before), isTrue);
      });

      test(
        "the row's label: from the progress, else the repeat's out table",
        () {
          final base = opened(
            AppState.initial(),
          ).copyWith.site(name: 'p', connected: true);
          final store = fakeStore(
            initial: base.copyWith.live(
              values: base.live.values.add(
                'wy/p/dataflows/f/progress/main',
                v({
                  'pipeline': 'main',
                  'run': 1,
                  'state': 'running',
                  'steps': <String, Object?>{},
                  'repeated': {
                    'r/work': {
                      'state': 'running',
                      'instances': 2,
                      'done': 0,
                      'failed': 0,
                      'running': 2,
                      'rows': [
                        {'row': 0, 'step': 'r/0/work'},
                        {'row': 4, 'step': 'r/4/work', 'label': 'edge-04'},
                      ],
                    },
                  },
                }),
              ),
            ),
          )..dispatchSync(OpenRepeatRowAction.ofStep('r/work', 4));
          expect(bar(store)!.label, 'edge-04');

          store
            ..dispatchSync(ShowRepeatRowAction(0))
            ..dispatchSync(
              SetFlowPortsAction({
                'out:r.out': v({
                  'columns': ['index', 'id', 'ok'],
                  'rows': [
                    [0, 'tank-0', true],
                    [1, 'tank-1', false],
                  ],
                }),
              }),
            );
          expect(bar(store)!.label, 'tank-0', reason: 'the key column, id');
          store.dispatchSync(ShowRepeatRowAction(7));
          expect(bar(store)!.label, isNull);
        },
      );

      test('a repeat inside an instance of a custom block: its path', () {
        final nested = draft({
          'id': 'g',
          'nodes': {
            'm': {'type': 'block:outer'},
          },
          'blocks': {
            'outer': {
              'inputs': <Object?>[],
              'outputs': <Object?>[],
              'nodes': {
                'r': {'type': 'repeat', 'block': 'b'},
              },
              'edges': <Object?>[],
            },
            'b': {
              'inputs': <Object?>[],
              'outputs': <Object?>[],
              'nodes': {
                'work': {'type': 'step', 'id': 'work'},
              },
              'edges': <Object?>[],
            },
          },
        });
        expect(
          flowStepsOf(nested).steps.single.repeat.unlock,
          ['m', 'r'],
        );
        final store = fakeStore(
          initial: AppState.initial().copyWith.flowEditor(
            flowId: 'g',
            route: 'g',
            draft: nested,
            deployed: nested,
          ),
        )..dispatchSync(OpenRepeatRowAction(['m', 'r'].lock, 2));
        final frames = store.state.flowEditor.frames;
        expect(
          [for (final f in frames) (f.instance, f.row)],
          [
            ('m', null),
            ('r', 2),
          ],
        );
        expect(engineIdOf(frames, 'work'), 'm/r/2/work');
        expect(watchNodesOf(frames).unlock, ['m/r/2', 'm/r']);
        expect(SelectFlowEditor(store.state).rowBar!.repeat, 'r');
      });
    });
  });
}
