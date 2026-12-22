import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/flow_editor/actions/connect_ports_action.dart';
import 'package:business/redux/flow_editor/actions/disconnect_edge_action.dart';
import 'package:business/redux/flow_editor/actions/edit_each_action.dart';
import 'package:business/redux/flow_editor/actions/enter_block_action.dart';
import 'package:business/redux/flow_editor/actions/leave_block_action.dart';
import 'package:business/redux/flow_editor/actions/open_instance_action.dart';
import 'package:business/redux/flow_editor/actions/open_repeat_row_action.dart';
import 'package:business/redux/flow_editor/actions/paste_blocks_action.dart';
import 'package:business/redux/flow_editor/actions/pick_step_action.dart';
import 'package:business/redux/flow_editor/actions/rebind_field_action.dart';
import 'package:business/redux/flow_editor/actions/remove_blocks_action.dart';
import 'package:business/redux/flow_editor/actions/set_flow_ports_action.dart';
import 'package:business/redux/flow_editor/actions/show_copy_action.dart';
import 'package:business/redux/flow_editor/actions/show_repeat_row_action.dart';
import 'package:business/redux/flow_editor/actions/unbind_field_action.dart';
import 'package:business/redux/flow_editor/actions/undo_flow_action.dart';
import 'package:business/wyrm/decode/decoded.dart';
import 'package:business/wyrm/decode/flow_def.dart';
import 'package:business/wyrm/decode/plain_value.dart';
import 'package:business/wyrm/flow_each.dart';
import 'package:business/wyrm/flow_run.dart';
import 'package:business/wyrm/flow_steps.dart';
import 'package:business/wyrm/flow_view/each_view.dart';
import 'package:business/wyrm/flow_view/flow_view.dart';
import 'package:business/wyrm/flow_view/row_bar_view.dart';
import 'package:business/wyrm/mappers/flow_blocks.dart';
import 'package:business/wyrm/mappers/flow_canvas.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/field_id.dart';
import 'package:models/flow_block.dart';
import 'package:models/flow_draft.dart';
import 'package:models/flow_edge.dart';
import 'package:models/flow_problem.dart';
import 'package:models/flow_problem_kind.dart';
import 'package:models/flow_step_state.dart';
import 'package:models/freshness.dart';
import 'package:models/json_value.dart';
import 'package:models/live_value.dart';
import 'package:models/port_end.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'support/fake_wyrm.dart';

/// List expansion at deploy (spec 06 0.2.47, ADR 0076 amendment
/// 2026-12-21): an instance of a custom block with `each` is made once per
/// item. What Studio writes is what the engine reads (`wyrm-flow`
/// `each/decode.rs`), the items are checked with the engine's rules, the
/// wires of the copies keep their item, and the steps of the copies are
/// one row of the pipeline.
void main() {
  FlowDraft read(Map<String, Object?> def) =>
      switch (flowReadOf(def['id']! as String, Value.from(def))) {
        Valid(:final value) => value.draft,
        Invalid(:final field, :final reason) => fail('$field: $reason'),
      };

  // The engine's own test block (`each/tests.rs` `job`): a step `work`,
  // an action on `wy/{item}/sys/links` that reports into it.
  const job = <String, Object?>{
    'nodes': {
      'work': {'type': 'step', 'id': 'work', 'title': 'Install'},
      'call': {
        'type': 'invoke',
        'path': 'wy/{item}/sys/links',
        'action': 'install',
        'step': 'work',
      },
    },
    'inputs': [
      {'name': 'n', 'to': 'call.in'},
      {'name': 'site', 'to': 'call.arg.site'},
      {'name': 'fixed', 'to': 'call.arg.fixed', 'read_only': true},
    ],
    'outputs': [
      {'name': 'result', 'from': 'call.out'},
    ],
    'edges': <Object?>[],
  };

  Map<String, Object?> fleetDef({
    Object? each = const {
      'items': ['edge', 'plant-1', 'hq.eu'],
      'input': 'site',
    },
    List<List<String>> edges = const [
      ['go.out', 'j.n'],
      ['j/0.result', 'a.in'],
      ['j/2.result', 'c.in'],
    ],
  }) => {
    'id': 'fleet',
    'blocks': {'job': job},
    'nodes': {
      'go': {'type': 'variable'},
      'j': {'type': 'block:job', 'each': ?each},
      'a': {'type': 'hub'},
      'c': {'type': 'hub'},
    },
    'edges': edges,
  };

  final fleet = read(fleetDef());

  group('the definition', () {
    test('each is read from the instance: the items in order, the input', () {
      final each = eachOf(fleet.blocks['j'])!;
      expect(each.items.unlock, ['edge', 'plant-1', 'hq.eu']);
      expect(each.input, 'site');
      expect(copiesOf(fleet.blocks['j']), 3);
      expect(eachOf(fleet.blocks['a']), isNull, reason: 'no instance');
      expect(copiesOf(read(fleetDef(each: null)).blocks['j']), isNull);
    });

    test('an edge of one copy keeps the instance as its block and the '
        "copy's number; it is written back as it came", () {
      final e = fleet.edges[1];
      expect((e.from, e.fromCopy, e.fromPort), ('j', 0, 'result'));
      expect(fleet.edges[2].fromCopy, 2);
      expect(fleet.edges[0].toCopy, isNull, reason: 'into every copy');
      final json = defJsonOf(fleet, 1);
      expect(json['edges'], [
        ['go.out', 'j.n'],
        ['j/0.result', 'a.in'],
        ['j/2.result', 'c.in'],
      ]);
      expect((json['nodes']! as Map)['j'], {
        'type': 'block:job',
        'each': {
          'items': ['edge', 'plant-1', 'hq.eu'],
          'input': 'site',
        },
      });
      // and what was written reads the same again
      expect(defJsonOf(read(json), 1), json);
      expect(read(json).edges, fleet.edges);
    });

    test('an edge into one copy; a path under a node without each stays '
        'as written', () {
      final d = read(
        fleetDef(
          edges: const [
            ['go.out', 'j/1.n'],
            ['a/0.out', 'c.in'],
            ['j/01.result', 'a.in'],
          ],
        ),
      );
      expect((d.edges[0].to, d.edges[0].toCopy), ('j', 1));
      expect((d.edges[1].from, d.edges[1].fromCopy), ('a/0', null));
      expect(
        (d.edges[2].from, d.edges[2].fromCopy),
        ('j/01', null),
        reason: 'the engine numbers a copy without a leading zero',
      );
      expect(defJsonOf(d, 0)['edges'], [
        ['go.out', 'j/1.n'],
        ['a/0.out', 'c.in'],
        ['j/01.result', 'a.in'],
      ]);
    });

    test('what the editor writes is the map the engine reads: items a '
        'list of texts, input a text or absent, no other key', () {
      final b = fleet.blocks['j']!;
      expect(cfgWithEach(b.cfg, const EachCfg()).unlock['each'], {
        'items': <String>[],
      });
      expect(
        cfgWithEach(
          b.cfg,
          EachCfg(items: ['a', 'b'].lock, input: 'n'),
        ).unlock['each'],
        {
          'items': ['a', 'b'],
          'input': 'n',
        },
      );
      expect(cfgWithEach(b.cfg, null).containsKey('each'), isFalse);
    });
  });

  group("the engine's rules, said before it is asked", () {
    test('an item is one key segment, at most 128 bytes, once in the '
        'list (the vectors of each/tests.rs)', () {
      // each one alone is `EachError::Item`
      for (final bad in ['*', '**', r'$*', 'a/b', 'a?b', 'a b', '{item}']) {
        expect(
          eachItemProblems([bad]).single,
          EachItemProblem.illegal,
          reason: bad,
        );
      }
      expect(eachItemProblems(['~meta']).single, EachItemProblem.reserved);
      expect(eachItemProblems(['']).single, EachItemProblem.empty);
      expect(eachItemProblems(['x' * 129]).single, EachItemProblem.long);
      expect(eachItemProblems(['x' * 128]).single, isNull);
      expect(
        eachItemProblems(['é' * 65]).single,
        EachItemProblem.long,
        reason: 'bytes, not characters: the length is checked first',
      );
      expect(eachItemProblems(['a', 'b', 'a']).unlock, [
        null,
        null,
        EachItemProblem.twice,
      ]);
      expect(
        eachItemProblems(['edge', 'plant-1', 'hq.eu', 'A_9']),
        everyElement(isNull),
      );
    });

    test('the input is an input of the block, not read-only, without a '
        'constant in values', () {
      FlowDraft with_(String input, {Map<String, Object?>? values}) => read({
        ...fleetDef(),
        'nodes': {
          'j': {
            'type': 'block:job',
            'each': {
              'items': ['a'],
              'input': input,
            },
            'values': ?values,
          },
        },
        'edges': <Object?>[],
      });
      EachInputProblem? problem(FlowDraft d) =>
          eachInputProblemOf(d, d.blocks['j']!, eachOf(d.blocks['j'])!);
      expect(problem(with_('site')), isNull);
      expect(problem(with_('nope')), EachInputProblem.missing);
      expect(problem(with_('fixed')), EachInputProblem.readOnly);
      final both = with_('site', values: {'site': 'x'});
      expect(problem(both), EachInputProblem.inValues);
      expect(eachInputsOf(both, both.blocks['j']!), ['n']);
      expect(eachInputsOf(fleet, fleet.blocks['j']!), ['n', 'site']);
    });

    test('no each inside a copy, nor inside the block of a repeat', () {
      const leaf = <String, Object?>{
        'nodes': {
          'x': {'type': 'hub'},
        },
        'edges': <Object?>[],
      };
      final d = read({
        'id': 'f',
        'blocks': {
          'leaf': leaf,
          'outer': {
            'nodes': {
              'l': {'type': 'block:leaf'},
            },
            'edges': <Object?>[],
          },
          'rows': {
            'nodes': {
              'l2': {'type': 'block:free'},
            },
            'edges': <Object?>[],
          },
          'free': leaf,
          'alone': leaf,
        },
        'nodes': {
          'o': {
            'type': 'block:outer',
            'each': {
              'items': ['a'],
            },
          },
          'r': {'type': 'repeat', 'block': 'rows'},
          'z': {'type': 'block:alone'},
        },
      });
      expect(eachPlaceProblemOf(d, null), isNull, reason: "the flow's level");
      expect(eachPlaceProblemOf(d, 'outer'), EachPlaceProblem.nested);
      expect(eachPlaceProblemOf(d, 'leaf'), EachPlaceProblem.nested);
      expect(eachPlaceProblemOf(d, 'rows'), EachPlaceProblem.inRepeat);
      expect(eachPlaceProblemOf(d, 'free'), EachPlaceProblem.inRepeat);
      expect(eachPlaceProblemOf(d, 'alone'), isNull);
    });

    test("the engine's own words land on the item, the input or the list", () {
      FlowProblem said(String m) =>
          FlowProblem(kind: FlowProblemKind.broker, message: m, block: 'j');
      final r = eachRefusalsOf([
        said("nodes.j.each.items[1]: illegal character '/' in segment a/b"),
        said('nodes.j.each.input: job has no input nope'),
        said('nodes.j.each.items: 1001 items, at most 1000'),
        said(
          'nodes.j.each: an instance inside a copy takes no each ({item} '
          'would name two items)',
        ),
        said('nodes.jj.each.items[0]: longer than 128 bytes'),
        said('nodes.other.path: unknown'),
        const FlowProblem(kind: FlowProblemKind.unread),
      ], 'j');
      expect(r.items.unlock, {1: "illegal character '/' in segment a/b"});
      expect(r.input, 'job has no input nope');
      expect(r.whole.unlock, [
        '1001 items, at most 1000',
        '''an instance inside a copy takes no each ({item} would name two items)''',
      ]);
      expect(eachRefusalsOf(const [], 'j'), EachRefusals.none);

      final view = eachSectionOf(
        fleet,
        fleet.blocks['j']!,
        flow: fleet,
        inside: null,
        engineId: 'j',
        problems: [said('nodes.j.each.items[2]: no such site')].lock,
        customBlocks: true,
      )!;
      expect(view.on, isTrue);
      expect(view.items[2].refusal, 'no such site');
      expect(view.items[0].refusal, isNull);
      expect(view.input, 'site');
      expect(view.inputs.unlock, ['n', 'site']);
      expect(
        eachSectionOf(
          fleet,
          fleet.blocks['a']!,
          flow: fleet,
          inside: null,
          engineId: 'a',
          problems: const IListConst([]),
          customBlocks: true,
        ),
        isNull,
        reason: 'only an instance of a custom block takes each',
      );
    });
  });

  group('edits of the list', () {
    List<Object?> edges(FlowDraft d) => defJsonOf(d, 0)['edges']! as List;
    List<String> items(FlowDraft d) => eachOf(d.blocks['j'])!.items.unlock;

    test('an item moved: the copies are numbered again, each wire stays '
        'with its item', () {
      // hq.eu (copy 2, wired to c) to the front; edge (copy 0, wired to a)
      // is copy 1 now
      final d = eachEdited(fleet, 'j', const EachMoved(2, 0))!;
      expect(items(d), ['hq.eu', 'edge', 'plant-1']);
      expect(edges(d), [
        ['go.out', 'j.n'],
        ['j/1.result', 'a.in'],
        ['j/0.result', 'c.in'],
      ]);
      // and back
      final back = eachEdited(d, 'j', const EachMoved(0, 2))!;
      expect(items(back), items(fleet));
      expect(back.edges, fleet.edges);
      // a move past the end lands on the last place
      expect(
        items(eachEdited(fleet, 'j', const EachMoved(0, 9))!),
        ['plant-1', 'hq.eu', 'edge'],
      );
      expect(eachEdited(fleet, 'j', const EachMoved(1, 1)), isNull);
      expect(eachEdited(fleet, 'j', const EachMoved(7, 0)), isNull);
    });

    test('an item taken out: its wires go with it, the ones after it '
        'follow their items', () {
      final d = eachEdited(fleet, 'j', const EachRemoved(0))!;
      expect(items(d), ['plant-1', 'hq.eu']);
      expect(edges(d), [
        ['go.out', 'j.n'],
        ['j/1.result', 'c.in'],
      ]);
      expect(eachEdited(fleet, 'j', const EachRemoved(3)), isNull);
    });

    test('items added from several lines, or between commas and spaces', () {
      final d = eachEdited(
        fleet,
        'j',
        const EachAdded('  site-a\nsite-b,site-c ; d\r\n\n'),
      )!;
      expect(items(d).sublist(3), ['site-a', 'site-b', 'site-c', 'd']);
      expect(d.edges, fleet.edges, reason: 'the copies before keep numbers');
      expect(eachEdited(fleet, 'j', const EachAdded(' \n ')), isNull);
    });

    test('an item typed again is the same copy; the input picked', () {
      final d = eachEdited(fleet, 'j', const EachRetyped(1, 'plant-2'))!;
      expect(items(d), ['edge', 'plant-2', 'hq.eu']);
      expect(d.edges, fleet.edges);
      expect(eachEdited(fleet, 'j', const EachRetyped(1, 'plant-1')), isNull);
      final none = eachEdited(fleet, 'j', const EachInputPicked(null))!;
      expect(eachOf(none.blocks['j'])!.input, isNull);
      expect(
        (defJsonOf(none, 0)['nodes']! as Map)['j'],
        {
          'type': 'block:job',
          'each': {
            'items': ['edge', 'plant-1', 'hq.eu'],
          },
        },
        reason: 'no input: no key',
      );
      expect(eachEdited(fleet, 'j', const EachInputPicked('site')), isNull);
    });

    test("switched off: no each key, the wires are the instance's; "
        'switched on: the wires of its outputs read copy 0', () {
      final off = eachEdited(fleet, 'j', const EachSwitched(on: false))!;
      expect(off.blocks['j']!.cfg.containsKey('each'), isFalse);
      expect(edges(off), [
        ['go.out', 'j.n'],
        ['j.result', 'a.in'],
        ['j.result', 'c.in'],
      ]);
      expect(eachEdited(off, 'j', const EachSwitched(on: false)), isNull);
      final on = eachEdited(off, 'j', const EachSwitched(on: true))!;
      expect(eachOf(on.blocks['j']), const EachCfg());
      expect(edges(on), [
        ['go.out', 'j.n'],
        ['j/0.result', 'a.in'],
        ['j/0.result', 'c.in'],
      ]);
      expect(danglingWiresOf(on, 'j'), 2, reason: 'no item yet: no copy 0');
      final first = eachEdited(on, 'j', const EachAdded('edge'))!;
      expect(danglingWiresOf(first, 'j'), 0);
      expect(eachEdited(fleet, 'j', const EachSwitched(on: true)), isNull);
      expect(eachEdited(fleet, 'a', const EachSwitched(on: true)), isNull);
    });

    test('a wire that names a copy the list does not have is counted, '
        'and taken out when asked', () {
      final d = read(
        fleetDef(
          edges: const [
            ['j/0.result', 'a.in'],
            ['j/7.result', 'c.in'],
          ],
        ),
      );
      expect(danglingWiresOf(d, 'j'), 1);
      // it keeps its number while the list changes under it
      final moved = eachEdited(d, 'j', const EachMoved(0, 1))!;
      expect(edges(moved), [
        ['j/1.result', 'a.in'],
        ['j/7.result', 'c.in'],
      ]);
      final dropped = eachEdited(d, 'j', const EachWiresDropped())!;
      expect(edges(dropped), [
        ['j/0.result', 'a.in'],
      ]);
      expect(eachEdited(dropped, 'j', const EachWiresDropped()), isNull);
    });

    test('Back from inside the block drops the each input the block no '
        'longer has', () {
      final inner = insideDraftOf(fleet, 'job')!;
      final without = inner.copyWith(
        blocks: inner.blocks.add(
          blockInputsId,
          inner.blocks[blockInputsId]!.copyWith(
            cfg: inner.blocks[blockInputsId]!.cfg.add('inputs', ['n']),
          ),
        ),
        edges: inner.edges.removeWhere((e) => e.fromPort == 'site'),
      );
      final folded = foldInside(fleet, 'job', without);
      final each = eachOf(folded.blocks['j'])!;
      expect(each.input, isNull);
      expect(each.items.length, 3);
    });
  });

  group('the steps of the copies', () {
    test('one row for all the copies, each copy with its item', () {
      final steps = flowStepsOf(fleet).steps;
      final work = steps.single;
      expect((work.name, work.title, work.block), ('j/work', 'Install', 'j'));
      expect(work.repeated, isFalse);
      expect(work.each.unlock, ['j']);
      expect(
        [for (final c in work.copies) (c.row, c.step, c.label)],
        [
          (0, 'j/0/work', 'edge'),
          (1, 'j/1/work', 'plant-1'),
          (2, 'j/2/work', 'hq.eu'),
        ],
      );
    });

    test('an empty list makes no copy, so no step; without each the step '
        'is a plain one', () {
      expect(
        flowStepsOf(read(fleetDef(each: {'items': <String>[]}, edges: []))),
        FlowSteps.none,
      );
      final plain = flowStepsOf(read(fleetDef(each: null, edges: []))).steps;
      expect(plain.single.name, 'j/work');
      expect(plain.single.copies, isEmpty);
    });

    test('inside an instance of another block the names carry its path', () {
      final d = read({
        'id': 'f',
        'blocks': {
          'job': job,
          'site': {
            'nodes': {
              'j': {
                'type': 'block:job',
                'each': {
                  'items': ['a', 'b'],
                },
              },
            },
            'edges': <Object?>[],
          },
        },
        'nodes': {
          's1': {'type': 'block:site'},
        },
      });
      final work = flowStepsOf(d).steps.single;
      expect(work.name, 's1/j/work');
      expect(work.each.unlock, ['s1', 'j']);
      expect(work.copies.map((c) => c.step), ['s1/j/0/work', 's1/j/1/work']);
    });

    test('the run laid over them: k of n, a state per copy, the aggregate '
        "as the engine makes a repeat's", () {
      final t0 = DateTime.utc(2026, 12, 21, 10);
      final ts = t0.microsecondsSinceEpoch;
      // As the engine publishes the copies: plain steps, no `repeated`.
      final value = LiveValue(
        time: t0,
        value: plainValueOf({
          'pipeline': 'main',
          'run': 4,
          'state': 'running',
          'start': ts,
          'steps': {
            'j/0/work': {'state': 'done', 'start': ts, 'end': ts + 3000000},
            'j/1/work': {
              'state': 'running',
              'start': ts,
              'message': 'installing',
            },
          },
        }),
      );
      final run = flowRunOf(
        flowStepsOf(fleet).steps,
        value: value,
        freshness: Freshness.live,
        now: t0.add(const Duration(seconds: 5)),
      )!;
      final s = run.steps.single;
      expect(s.state, FlowStepState.running);
      expect(
        [for (final i in s.instances) (i.row, i.label, i.state)],
        [
          (0, 'edge', FlowStepState.done),
          (1, 'plant-1', FlowStepState.running),
          (2, 'hq.eu', FlowStepState.pending),
        ],
      );
      expect(s.instances[0].duration, const Duration(seconds: 3));
      expect(s.instances[1].duration, const Duration(seconds: 5));
      expect(s.instances[1].message, 'installing');

      expect(copiesStateOf(const []), FlowStepState.pending);
      expect(
        copiesStateOf(const [FlowStepState.done, FlowStepState.cancelled]),
        FlowStepState.done,
      );
      expect(
        copiesStateOf(const [FlowStepState.done, FlowStepState.pending]),
        FlowStepState.running,
        reason: 'some finished, not all: the engine says running',
      );
      expect(
        copiesStateOf(const [FlowStepState.done, FlowStepState.failed]),
        FlowStepState.failed,
      );
      expect(
        copiesStateOf(const [FlowStepState.failed, FlowStepState.running]),
        FlowStepState.running,
      );
    });
  });

  group('a wire of one copy across the boundary of a custom block', () {
    Object? blockOf(FlowDraft d, String name) =>
        (defJsonOf(d, 0)['blocks']! as Map<String, Object?>)[name];
    CustomBlockSpec named(String name, Subflow sub) => CustomBlockSpec(
      name: name,
      inputs: [for (final p in sub.inputs) 'i_${p.name}'],
      outputs: [for (final p in sub.outputs) 'o_${p.name}'],
    );

    test('Create custom block: a copy outside that feeds the selection '
        'keeps its number, and two copies are two inputs', () {
      final d = read(
        fleetDef(
          edges: [
            ['j/1.result', 'a.in'],
            ['j/2.result', 'c.in'],
          ],
        ),
      );
      final sub = extractSubflow(d, {'a', 'c'});
      expect(
        [for (final p in sub.inputs) (p.name, p.outside.single.wire)],
        [('a', 'j/1.result'), ('c', 'j/2.result')],
        reason: 'the dialog says which copy feeds each input',
      );
      final (next, id) = createCustomBlock(d, {'a', 'c'}, named('nb', sub))!;
      expect(id, 'nb1');
      expect(defJsonOf(next, 0)['edges'], [
        ['j/1.result', 'nb1.i_a'],
        ['j/2.result', 'nb1.i_c'],
      ], reason: 'never from the instance itself: the engine refuses it');
    });

    test('Create custom block: the selection feeds one copy outside; the '
        'wire still feeds that copy alone', () {
      final d = read(
        fleetDef(
          edges: [
            ['go.out', 'a.in'],
            ['a.out', 'j/1.n'],
          ],
        ),
      );
      final sub = extractSubflow(d, {'a'});
      final (next, _) = createCustomBlock(d, {'a'}, named('nb', sub))!;
      expect(defJsonOf(next, 0)['edges'], [
        ['go.out', 'nb1.i_a'],
        ['nb1.o_a', 'j/1.n'],
      ]);
    });

    test('Create custom block: the instance with the list goes inside; '
        'the new ports name its copies', () {
      final d = read(
        fleetDef(
          edges: [
            ['go.out', 'j/1.n'],
            ['j/0.result', 'a.in'],
            ['j/2.result', 'c.in'],
          ],
        ),
      );
      final sub = extractSubflow(d, {'j', 'a'});
      final (next, _) = createCustomBlock(d, {'j', 'a'}, named('nb', sub))!;
      expect(
        blockOf(next, 'nb'),
        containsPair('inputs', [
          {
            'name': 'i_n',
            'to': ['j/1.n'],
          },
        ]),
      );
      expect(
        blockOf(next, 'nb'),
        containsPair('outputs', [
          {'name': 'o_result', 'from': 'j/2.result'},
        ]),
      );
      expect(
        blockOf(next, 'nb'),
        containsPair('edges', [
          ['j/0.result', 'a.in'],
        ]),
      );
      expect(defJsonOf(next, 0)['edges'], [
        ['go.out', 'nb1.i_n'],
        ['nb1.o_result', 'c.in'],
      ]);
    });

    // A block whose inside holds the instance with the list.
    final outer = read({
      ...fleetDef(edges: const []),
      'blocks': {
        'job': job,
        'outer': {
          'nodes': {
            'j': {
              'type': 'block:job',
              'each': {
                'items': ['edge', 'plant-1', 'hq.eu'],
              },
            },
            'h': {'type': 'hub'},
          },
          'inputs': [
            {'name': 'x', 'to': 'h.in'},
            {
              'name': 'w',
              'to': ['j/2.n'],
            },
          ],
          'outputs': [
            {'name': 'y', 'from': 'j/1.result'},
            {'name': 'z', 'from': 'h.out'},
          ],
          'edges': <Object?>[],
        },
      },
    });
    Store<AppState> inside() => fakeStore(
      initial: AppState.initial().copyWith
          .flowEditor(
            flowId: 'fleet',
            route: 'fleet',
            draft: outer,
            deployed: outer,
          )
          .copyWith
          .site(name: 'p'),
    )..dispatchSync(EnterBlockAction('outer'));

    test("inside a block, a port's wire of one copy is a wire of the "
        'instance with its copy', () {
      final edges = inside().state.flowEditor.draft!.edges;
      expect(
        [
          for (final e in edges)
            if (e.from == 'j' || e.to == 'j')
              (e.from, e.fromCopy, e.to, e.toCopy),
        ],
        [
          (blockInputsId, null, 'j', 2),
          ('j', 1, blockOutputsId, null),
        ],
      );
    });

    test('inside a block, a wire drawn from an output of the instance to '
        'Outputs reads the copy shown; one from Inputs feeds every copy', () {
      final store = inside()
        ..dispatchSync(ShowCopyAction('j', 2))
        ..dispatchSync(ConnectPortsAction('j', 'result', blockOutputsId, 'z'))
        ..dispatchSync(ConnectPortsAction(blockInputsId, 'x', 'j', 'n'))
        ..dispatchSync(LeaveBlockAction());
      final block = blockOf(store.state.flowEditor.draft!, 'outer');
      expect(
        block,
        containsPair('outputs', [
          {'name': 'y', 'from': 'j/1.result'},
          {'name': 'z', 'from': 'j/2.result'},
        ]),
        reason: 'never from the instance itself: the engine refuses it',
      );
      expect(
        block,
        containsPair('inputs', [
          {
            'name': 'x',
            'to': ['h.in', 'j.n'],
          },
          {'name': 'w', 'to': <Object?>[]},
        ]),
      );
    });
  });

  group('the editor', () {
    LiveValue v(Object? x) => LiveValue(
      time: DateTime.utc(2026, 12, 21),
      value: plainValueOf(x),
    );
    AppState opened() => AppState.initial().copyWith
        .flowEditor(
          flowId: 'fleet',
          route: 'fleet',
          draft: fleet,
          deployed: fleet,
        )
        .copyWith
        .site(name: 'p');
    FlowView view(Store<AppState> store) =>
        flowViewOf(store.state, Waiting(store.isWaiting), 'fleet');

    test('the block says its copies and shows one; the picker shows '
        "another, whose outputs' values and wires it shows then", () {
      final store = fakeStore(initial: opened())
        ..dispatchSync(
          SetFlowPortsAction({
            'out:j/0/call.out': v('ok-edge'),
            'out:j/2/call.out': v('ok-hq'),
          }),
        );
      var j = view(store).blocks.firstWhere((b) => b.id == 'j');
      expect(
        (j.copies!.count, j.copies!.shown, j.copies!.item),
        (3, 0, 'edge'),
      );
      expect(j.rows.firstWhere((r) => r.name == 'result').value, 'ok-edge');
      var wires = view(store).wires;
      expect(
        [for (final w in wires) (w.from, w.fromCopy, w.to, w.aside)],
        [
          ('go', null, 'j', false),
          ('j', 0, 'a', false),
          ('j', 2, 'c', true),
        ],
      );

      store.dispatchSync(ShowCopyAction('j', 2));
      j = view(store).blocks.firstWhere((b) => b.id == 'j');
      expect((j.copies!.shown, j.copies!.item), (2, 'hq.eu'));
      expect(j.rows.firstWhere((r) => r.name == 'result').value, 'ok-hq');
      wires = view(store).wires;
      expect([for (final w in wires) w.aside], [false, true, false]);

      // a wire drawn from an output reads the copy shown
      store.dispatchSync(ConnectPortsAction('j', 'result', 'a', 'in'));
      expect(
        defJsonOf(store.state.flowEditor.draft!, 0)['edges'],
        [
          ['go.out', 'j.n'],
          ['j/2.result', 'c.in'],
          ['j/2.result', 'a.in'],
        ],
        reason: 'never from the instance itself: the engine refuses it',
      );

      final before = store.state;
      store
        ..dispatchSync(ShowCopyAction('j', 2))
        ..dispatchSync(ShowCopyAction('j', 3))
        ..dispatchSync(ShowCopyAction('a', 0));
      expect(identical(store.state, before), isTrue);
    });

    group('the wires of several copies into one input', () {
      const wires = [
        ['go.out', 'j.n'],
        ['j/0.result', 'a.in'],
        ['j/1.result', 'a.in'],
        ['j/2.result', 'a.in'],
      ];
      final fanned = read(fleetDef(edges: wires));
      late Store<AppState> store;
      setUp(
        () => store = fakeStore(
          initial: opened().copyWith.flowEditor(draft: fanned),
        ),
      );
      List<Object?> edges() =>
          defJsonOf(store.state.flowEditor.draft!, 0)['edges']! as List;
      List<List<String>> without(int i) => [...wires]..removeAt(i);

      test('Unbind takes the wire of the copy shown, one step of the '
          'history', () {
        store
          ..dispatchSync(ShowCopyAction('j', 1))
          ..dispatchSync(UnbindFieldAction('a', const FieldId.input('in')));
        expect(edges(), without(2));
        store.dispatchSync(UndoFlowAction());
        expect(edges(), wires);
      });

      FlowEdge copy(int n) => FlowEdge(
        from: 'j',
        fromPort: 'result',
        fromCopy: n,
        to: 'a',
        toPort: 'in',
      );

      test('the wire picked goes, the others stay; a wire no longer there '
          'changes nothing', () {
        store.dispatchSync(
          UnbindFieldAction('a', const FieldId.input('in'), wire: copy(2)),
        );
        expect(edges(), without(3));
        final before = store.state;
        store.dispatchSync(DisconnectEdgeAction('a', 'in', wire: copy(2)));
        expect(identical(store.state, before), isTrue);
      });

      test('the wire picked moves with its copy, the others stay', () {
        store.dispatchSync(RebindFieldAction(copy(1), PortEnd('c', 'in')));
        expect(edges(), [
          ...without(2),
          ['j/1.result', 'c.in'],
        ]);
        store.dispatchSync(UndoFlowAction());
        expect(edges(), wires);
      });

      test('the last value is kept only when the last wire goes', () {
        FlowBlock a() => store.state.flowEditor.draft!.blocks['a']!;
        void take(int n) => store.dispatchSync(
          DisconnectEdgeAction(
            'a',
            'in',
            wire: copy(n),
            param: 'k',
            keep: JsonValue.of(n),
          ),
        );
        take(0);
        take(1);
        expect(a().cfg.containsKey('k'), isFalse, reason: 'fed still');
        take(2);
        expect(a().cfg['k'], 2);
      });

      test('one wire is the one its input shows; the others are drawn as '
          'wires under it', () {
        List<(int?, bool, bool)> shown() => [
          for (final w in view(store).wires)
            if (w.to == 'a') (w.fromCopy, w.aside, w.under),
        ];
        expect(shown(), [
          (0, false, false),
          (1, true, true),
          (2, true, true),
        ]);
        store.dispatchSync(ShowCopyAction('j', 2));
        expect(shown(), [
          (0, true, true),
          (1, true, true),
          (2, false, false),
        ]);
      });

      test('copied together, the instance and what it feeds keep every '
          'wire; the instance removed takes them all', () {
        store.dispatchSync(PasteBlocksAction.duplicate(fanned, {'j', 'a'}));
        final pasted = [
          for (final e in store.state.flowEditor.draft!.edges)
            if (e.to != 'a' && e.from != 'go') e,
        ];
        expect([for (final e in pasted) e.fromCopy], [0, 1, 2]);
        expect({for (final e in pasted) e.target}, hasLength(1));
        store
          ..dispatchSync(UndoFlowAction())
          ..dispatchSync(RemoveBlocksAction({'j'}));
        expect(edges(), isEmpty);
      });

      test('an item taken out takes the wire of its copy alone', () {
        store.dispatchSync(EditEachAction('j', const EachRemoved(1)));
        expect(edges(), [
          ['go.out', 'j.n'],
          ['j/0.result', 'a.in'],
          ['j/1.result', 'a.in'],
        ]);
      });

      test('a wire into one copy stays its own on another input, and '
          'replaces only what fed that copy there', () {
        final into = read(
          fleetDef(
            edges: const [
              ['go.out', 'j/1.n'],
              ['a.out', 'j/1.site'],
              ['c.out', 'j/2.site'],
            ],
          ),
        );
        store = fakeStore(initial: opened().copyWith.flowEditor(draft: into))
          ..dispatchSync(
            RebindFieldAction(into.edges.first, PortEnd('j', 'site')),
          );
        expect(edges(), [
          ['c.out', 'j/2.site'],
          ['go.out', 'j/1.site'],
        ]);
      });

      test('switched off, an input keeps one wire of the instance', () {
        final off = eachEdited(fanned, 'j', const EachSwitched(on: false))!;
        expect(defJsonOf(off, 0)['edges'], [
          ['go.out', 'j.n'],
          ['j.result', 'a.in'],
        ]);
      });
    });

    test('an edit of the list is one step of the history, its wires in '
        'it; typing one item is one step', () {
      final store = fakeStore(initial: opened())
        ..dispatchSync(EditEachAction('j', const EachRemoved(0)));
      expect(store.state.flowEditor.draft!.edges.length, 2);
      expect(store.state.flowEditor.dirty, isTrue);
      store.dispatchSync(UndoFlowAction());
      expect(store.state.flowEditor.draft, fleet);

      store
        ..dispatchSync(EditEachAction('j', const EachRetyped(1, 'p')))
        ..dispatchSync(EditEachAction('j', const EachRetyped(1, 'pl')))
        ..dispatchSync(EditEachAction('j', const EachRetyped(1, 'pla')));
      expect(
        eachOf(store.state.flowEditor.draft!.blocks['j'])!.items[1],
        'pla',
      );
      store.dispatchSync(UndoFlowAction());
      expect(store.state.flowEditor.draft, fleet);

      final before = store.state;
      store.dispatchSync(EditEachAction('j', const EachMoved(0, 0)));
      expect(identical(store.state, before), isTrue);
    });

    test('the inspector of an instance has the Each section; a wire of a '
        'copy not there is flagged', () {
      final store = fakeStore(
        initial: opened().copyWith.flowEditor(selectedBlock: 'j'),
      );
      final each = view(store).inspector!.each!;
      expect(each.on, isTrue);
      expect(
        [for (final i in each.items) i.item],
        ['edge', 'plant-1', 'hq.eu'],
      );
      expect(each.dangling, 0);
      store
        ..dispatchSync(EditEachAction('j', const EachRetyped(2, 'hq/eu')))
        ..dispatchSync(EditEachAction('j', const EachAdded('edge')));
      final next = view(store).inspector!.each!;
      expect(
        [for (final i in next.items) i.problem],
        [null, null, EachItemProblem.illegal, EachItemProblem.twice],
      );
    });

    test('Open inside opens the copy shown: its nodes, the row bar, the '
        'picker; a copy of a step opens from the pipeline', () {
      final store = fakeStore(initial: opened())
        ..dispatchSync(ShowCopyAction('j', 1))
        ..dispatchSync(OpenInstanceAction('j'));
      var frames = store.state.flowEditor.frames;
      expect((frames.single.instance, frames.single.row), ('j', 1));
      expect(engineIdOf(frames, 'call'), 'j/1/call');
      expect(watchNodesOf(frames).unlock, ['j/1', 'j']);
      expect(
        rowBarViewOf(store.state),
        const RowBarView(
          repeat: 'j',
          block: 'job',
          row: 1,
          count: 3,
          copy: true,
          label: 'plant-1',
          state: RowRunState.waiting,
        ),
      );
      store.dispatchSync(SetFlowPortsAction({'out:j/1/call.out': v(1)}));
      expect(rowBarViewOf(store.state)!.state, RowRunState.running);

      store.dispatchSync(ShowRepeatRowAction(2));
      expect(rowBarViewOf(store.state)!.label, 'hq.eu');
      expect(rowBarViewOf(store.state)!.hasNext, isFalse);

      store.dispatchSync(LeaveBlockAction());
      expect(store.state.flowEditor.frames, isEmpty);

      // from the pipeline: the pill opens in place, a copy opens the block
      store.dispatchSync(PickStepAction('j/work'));
      expect(store.state.flowEditor.pipelineRow, 'j/work');
      store.dispatchSync(OpenRepeatRowAction.ofStep('j/work', 2));
      frames = store.state.flowEditor.frames;
      expect((frames.single.instance, frames.single.row), ('j', 2));
      expect(store.state.flowEditor.pipelineRow, isNull);

      final before = store.state;
      store.dispatchSync(OpenRepeatRowAction.ofStep('j/work', 3));
      expect(identical(store.state, before), isTrue, reason: 'no copy 3');
    });
  });
}
