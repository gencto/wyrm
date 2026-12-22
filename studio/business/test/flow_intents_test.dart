// One action per intent of the flow editor (studio-rules §9): what the
// page asks for is one dispatch, and the action carries out its steps.

import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/flow_editor/actions/bind_field_action.dart';
import 'package:business/redux/flow_editor/actions/cancel_scope_prompt_action.dart';
import 'package:business/redux/flow_editor/actions/close_flow_editor_action.dart';
import 'package:business/redux/flow_editor/actions/connect_ports_action.dart';
import 'package:business/redux/flow_editor/actions/drop_point_on_input_action.dart';
import 'package:business/redux/flow_editor/actions/edit_scope_action.dart';
import 'package:business/redux/flow_editor/actions/flow_edit_action.dart';
import 'package:business/redux/flow_editor/actions/follow_flow_editor_action.dart';
import 'package:business/redux/flow_editor/actions/open_flow_editor_action.dart';
import 'package:business/redux/flow_editor/actions/paste_blocks_at_action.dart';
import 'package:business/redux/flow_editor/actions/pick_palette_entry_action.dart';
import 'package:business/redux/flow_editor/actions/preview_flow_action.dart';
import 'package:business/redux/flow_editor/actions/rebind_field_action.dart';
import 'package:business/redux/flow_editor/actions/resize_block_action.dart';
import 'package:business/redux/flow_editor/actions/save_scope_prompt_action.dart';
import 'package:business/redux/flow_editor/actions/select_blocks_action.dart';
import 'package:business/redux/flow_editor/actions/set_flow_ports_action.dart';
import 'package:business/redux/flow_editor/actions/set_viewed_field_action.dart';
import 'package:business/redux/flow_editor/actions/show_palette_tab_action.dart';
import 'package:business/redux/flow_editor/actions/type_field_action.dart';
import 'package:business/redux/flow_editor/actions/unbind_field_action.dart';
import 'package:business/redux/login/actions/log_in_action.dart';
import 'package:business/redux/login/actions/set_gateway_action.dart';
import 'package:business/redux/login/actions/set_password_action.dart';
import 'package:business/redux/login/actions/set_user_action.dart';
import 'package:business/wyrm/decode/plain_value.dart';
import 'package:business/wyrm/flow_view/flow_view.dart';
import 'package:business/wyrm/mappers/block_cfg.dart';
import 'package:business/wyrm/mappers/flow_fields.dart';
import 'package:fake_async/fake_async.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/block_type.dart';
import 'package:models/field_id.dart';
import 'package:models/flow_draft.dart';
import 'package:models/flow_edge.dart';
import 'package:models/flow_edit.dart';
import 'package:models/live_value.dart';
import 'package:models/palette_entry.dart';
import 'package:models/palette_tab.dart';
import 'package:models/port_end.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'support/catalog_0229.dart';
import 'support/fake_wyrm.dart';

const _root = 'wy/central';

/// `level → count`: a point read, and a counter whose `step` has a port.
final Map<String, Object> _tank = {
  'id': 'tank',
  'version': 3,
  'nodes': {
    'level': {'type': 'subscribe', 'key': 'downstream/plc/level'},
    'count': {'type': 'counter'},
  },
  'edges': [
    ['level.out', 'count.in'],
  ],
};

void main() {
  late FakeWyrmApi api;
  late FakeClipboard clipboard;
  late Store<AppState> s;

  FlowDraft now() => s.state.flowEditor.draft!;

  /// The id of the field of [block] its input [port] feeds.
  FieldId rowOf(String block, String port) =>
      SelectFlowEditor(s.state).base.fields[block]!
          .firstWhere((f) => f.inPort == port)
          .id;

  setUp(() async {
    final login = FakeLogin();
    api = login.session.api;
    clipboard = FakeClipboard();
    s = fakeStore(login: login, clipboard: clipboard);
    await s.dispatchAndWait(SetGatewayAction('http://g'));
    await s.dispatchAndWait(SetUserAction('admin'));
    await s.dispatchAndWait(SetPasswordAction('pw'));
    await s.dispatchAndWait(LogInAction());
    api
      ..invokes['$_root/dataflows ▸ node_types'] = [Value.from(catalog0229())]
      ..invokes['$_root/dataflows/tank ▸ history'] = [
        Value.from([_tank]),
      ]
      ..invokes['$_root/dataflows ▸ validate'] = [
        Value.from({'ok': true}),
      ]
      ..invokes['$_root/dataflows ▸ list_blocks'] = [
        Value.from(<Object?>[]),
      ];
    await s.dispatchAndWait(OpenFlowEditorAction('tank'));
  });

  group('open, follow and close', () {
    test('open reads the flow, follows its keys and validates', () {
      final ed = s.state.flowEditor;
      expect(ed.route, 'tank');
      expect(ed.flowId, 'tank');
      expect(now().blocks.keys, containsAll(['level', 'count']));
      // What the first view shows (the flow's own `~val`); what the read
      // brought follows when the page reconciles its view.
      expect(s.state.live.watched['$_root/dataflows/tank'], 1);
      expect(api.calls.where((c) => c.action == 'validate'), isNotEmpty);
    });

    test('close lets go of what open and follow watched', () async {
      final view = flowViewOf(s.state, Waiting(s.isWaiting), 'tank').follow;
      await s.dispatchAndWait(
        FollowFlowEditorAction(
          FlowFollow(
            watch: {'$_root/dataflows/tank'}.lock,
            details: const ISetConst({}),
            run: view.run,
          ),
          view,
        ),
      );
      expect(s.state.live.watched['$_root/downstream/plc/level'], 1);
      s.dispatchSync(CloseFlowEditorAction('tank'));
      final watched = s.state.live.watched;
      expect(watched.containsKey('$_root/dataflows/tank'), isFalse);
      expect(watched.containsKey('$_root/downstream/plc/level'), isFalse);
    });

    test('follow watches what came and lets go of what went', () async {
      const a = FlowFollow(
        watch: ISetConst({'$_root/storage/a'}),
        details: ISetConst({}),
        run: null,
      );
      const b = FlowFollow(
        watch: ISetConst({'$_root/storage/b'}),
        details: ISetConst({}),
        run: null,
      );
      await s.dispatchAndWait(FollowFlowEditorAction(FlowFollow.none, a));
      await s.dispatchAndWait(FollowFlowEditorAction(a, b));
      expect(s.state.live.watched.containsKey('$_root/storage/a'), isFalse);
      expect(s.state.live.watched['$_root/storage/b'], 1);
    });
  });

  group('the palette', () {
    test('a tapped engine type goes a step below; a point is read or '
        'written', () {
      final n = now().blocks.length;
      s.dispatchSync(PickPaletteEntryAction(EnginePick(bt('counter'))));
      final added = now().blocks.values.last;
      expect(added.type, bt('counter'));
      expect((added.x, added.y), (60 + 30.0 * n, 60 + 30.0 * n));

      s.dispatchSync(
        PickPaletteEntryAction(
          const PointPick('$_root/downstream/plc/valve'),
          x: 400,
          y: 200,
          write: true,
        ),
      );
      final set = now().blocks.values.last;
      expect(set.type.known, KnownBlock.set);
      expect(set.cfg['path'], 'downstream/plc/valve');
      expect((set.x, set.y), (400.0, 200.0));

      s.dispatchSync(
        PickPaletteEntryAction(const PointPick('$_root/storage/sp')),
      );
      expect(now().blocks.values.last.cfg['key'], 'storage/sp');
    });

    test('My blocks is off without custom blocks; the tree is a tab', () async {
      await s.dispatchAndWait(ShowPaletteTabAction(PaletteTab.tree));
      expect(s.state.flowEditor.palette, PaletteTab.tree);
      if (!SelectFlowEditor(s.state).caps.blocks) {
        await s.dispatchAndWait(ShowPaletteTabAction(PaletteTab.my));
        expect(s.state.flowEditor.palette, PaletteTab.tree);
      }
    });

    test('a point dropped on an input reads it into that input', () {
      s.dispatchSync(
        DropPointOnInputAction(
          '$_root/storage/step',
          PortEnd('count', 'in.step'),
        ),
      );
      final sub = now().blocks.values.last;
      expect(sub.type.known, KnownBlock.subscribe);
      expect(sub.cfg['key'], 'storage/step');
      expect(
        now().edges.where((e) => e.to == 'count' && e.toPort == 'in.step'),
        hasLength(1),
      );
    });
  });

  group('fields', () {
    test('a typed operand nested to the bound saves; one deeper stays a '
        'text, and the inspector builds either way (audit 4 of #135, 1)', () {
      s.dispatchSync(PickPaletteEntryAction(EnginePick(bt('add'))));
      final add = now().blocks.values.last.id;
      String nested(int depth) => '${'[' * depth}1${']' * depth}';
      int depthOf(JsonValue v) =>
          v is JsonList ? 1 + depthOf(v.items.first) : 0;

      // the value sits one level inside `values`: 63 levels fit the bound
      s.dispatchSync(TypeFieldAction(add, rowOf(add, 'in.1'), nested(63)));
      expect(depthOf(now().blocks[add]!.cfgValues['in.1']!), 63);
      s.dispatchSync(SelectBlocksAction([add]));
      expect(
        flowViewOf(s.state, Waiting(s.isWaiting), 'tank').inspector,
        isNotNull,
      );

      // one level more is no JSON for the field: it is kept as the text
      s.dispatchSync(TypeFieldAction(add, rowOf(add, 'in.1'), nested(64)));
      expect(now().blocks[add]!.cfgValues['in.1'], JsonValue.of(nested(64)));
      expect(
        flowViewOf(s.state, Waiting(s.isWaiting), 'tank').inspector,
        isNotNull,
      );
    });

    test('a live value past the bound is not kept on unbind; the '
        'inspector builds (audit 4 of #135, 1)', () {
      final step = rowOf('count', 'in.step');
      Object? deep = 1;
      for (var i = 0; i < 65; i++) {
        deep = [deep];
      }
      s
        ..dispatchSync(BindFieldAction('count', step, PortEnd('level', 'out')))
        ..dispatchSync(
          SetFlowPortsAction({
            portKey(PortSide.input, 'count', 'in.step'): LiveValue(
              time: DateTime.utc(2026),
              value: plainValueOf(deep),
            ),
          }),
        )
        ..dispatchSync(UnbindFieldAction('count', step))
        ..dispatchSync(SelectBlocksAction(const ['count']));
      expect(now().edges.where((e) => e.toPort == 'in.step'), isEmpty);
      expect(now().blocks['count']!.cfg.containsKey('step'), isFalse);
      expect(
        flowViewOf(s.state, Waiting(s.isWaiting), 'tank').inspector,
        isNotNull,
      );
    });

    test('the preview waits 300 ms after a typed number or text, 100 ms '
        'after a choice and after a text saved whole', () {
      api.streamed.add('$_root/dataflows ▸ preview');
      s.dispatchSync(PickPaletteEntryAction(EnginePick(bt('expression'))));
      final expr = now().blocks.values.last.id;
      FieldId named(String name) => SelectFlowEditor(
        s.state,
      ).base.fields[expr]!.firstWhere((f) => f.name == name).id;
      fakeAsync((time) {
        int asked() => api.calls.where((c) => c.action == 'preview').length;
        void wait(int ms) => time.elapse(Duration(milliseconds: ms));
        void preview() => s.dispatchSync(PreviewFlowAction());

        // The new block itself: one step.
        preview();
        wait(100);
        expect(asked(), 1);

        // A number typed.
        s.dispatchSync(
          TypeFieldAction('count', rowOf('count', 'in.step'), '5'),
        );
        preview();
        wait(299);
        expect(asked(), 1);
        wait(1);
        expect(asked(), 2);
        wait(300);

        // A text typed.
        s.dispatchSync(TypeFieldAction(expr, named('expr'), 'a + 1'));
        preview();
        wait(299);
        expect(asked(), 2);
        wait(1);
        expect(asked(), 3);
        wait(300);

        // A choice picked.
        s.dispatchSync(TypeFieldAction(expr, named('trigger'), 'all'));
        preview();
        wait(99);
        expect(asked(), 3);
        wait(1);
        expect(asked(), 4);

        // The viewer's Save: the text is whole.
        s.dispatchSync(
          TypeFieldAction(expr, named('expr'), 'a + 2', whole: true),
        );
        preview();
        wait(100);
        expect(asked(), 5);

        s.dispatchSync(PreviewFlowAction(stop: true));
        time.flushMicrotasks();
      });
    });

    test('a typed number goes into the parameter', () {
      s.dispatchSync(TypeFieldAction('count', rowOf('count', 'in.step'), '5'));
      expect(now().blocks['count']!.cfg['step'], 5);
    });

    test('bind, then unbind keeps the last value shown; rebind moves the '
        'wire', () {
      final step = rowOf('count', 'in.step');
      s.dispatchSync(
        BindFieldAction('count', step, PortEnd('level', 'out')),
      );
      expect(
        now().edges.where((e) => e.to == 'count' && e.toPort == 'in.step'),
        hasLength(1),
      );
      s
        ..dispatchSync(
          SetFlowPortsAction(
            {
              portKey(PortSide.input, 'count', 'in.step'): LiveValue(
                time: DateTime.utc(2026),
                value: plainValueOf(7),
              ),
            },
          ),
        )
        ..dispatchSync(UnbindFieldAction('count', step));
      expect(
        now().edges.where((e) => e.toPort == 'in.step'),
        isEmpty,
      );
      expect(now().blocks['count']!.cfg['step'], 7);

      s
        ..dispatchSync(ConnectPortsAction('level', 'out', 'count', 'in.step'))
        ..dispatchSync(
          RebindFieldAction(
            const FlowEdge(
              from: 'level',
              fromPort: 'out',
              to: 'count',
              toPort: 'in.step',
            ),
            PortEnd('count', 'in.initial'),
          ),
        );
      expect(
        now().edges.where((e) => e.to == 'count').map((e) => e.toPort),
        containsAll(['in', 'in.initial']),
      );
      expect(now().edges.where((e) => e.toPort == 'in.step'), isEmpty);
    });

    test('the scope prompt: cancel drops the wire into the key, save '
        'writes the scope', () {
      s
        ..dispatchSync(
          PickPaletteEntryAction(EnginePick(bt('subscribe')), x: 0, y: 0),
        )
        ..dispatchSync(
          ConnectPortsAction('count', 'out', 'subscribe1', 'in.key'),
        );
      expect(s.state.flowEditor.scopePrompt, 'subscribe1');
      s.dispatchSync(CancelScopePromptAction());
      expect(s.state.flowEditor.scopePrompt, isNull);
      expect(now().edges.where((e) => e.to == 'subscribe1'), isEmpty);

      s.dispatchSync(
        EditScopeAction('subscribe1', const FieldId.param('key_scope')),
      );
      expect(s.state.flowEditor.scopePrompt, 'subscribe1');
      s.dispatchSync(SaveScopePromptAction('downstream/**'));
      expect(s.state.flowEditor.scopePrompt, isNull);
      expect(now().blocks['subscribe1']!.textOf('key_scope'), 'downstream/**');
    });
  });

  group('the canvas', () {
    test('copy writes both clipboards; a text that is not blocks pastes '
        'nothing; without a system clipboard the own one pastes', () async {
      s
        ..dispatchSync(SelectBlocksAction(const ['count']))
        ..dispatchSync(FlowEditAction(FlowEdit.copy));
      await pumpEventQueue();
      final own = s.state.flowEditor.clipboard;
      expect(own, contains('"count"'));
      expect(clipboard.text, own);

      clipboard.text = 'hello';
      final before = now().blocks.length;
      await s.dispatchAndWait(PasteBlocksAtAction(x: 10, y: 10));
      expect(now().blocks.length, before);

      clipboard.text = null;
      await s.dispatchAndWait(PasteBlocksAtAction(x: 10, y: 10));
      expect(now().blocks.length, before + 1);
    });

    test('two copies, the first written slower: the second stays on the '
        'system clipboard and a paste after them reads it', () async {
      clipboard.writeDelays.addAll(const [
        Duration(milliseconds: 60),
        Duration(milliseconds: 5),
      ]);
      final before = now().blocks.length;
      s
        ..dispatchSync(SelectBlocksAction(const ['count']))
        ..dispatchSync(FlowEditAction(FlowEdit.copy))
        ..dispatchSync(SelectBlocksAction(const ['level']))
        ..dispatchSync(FlowEditAction(FlowEdit.copy))
        ..dispatchSync(FlowEditAction(FlowEdit.paste, x: 10, y: 10));
      await Future<void>.delayed(const Duration(milliseconds: 150));
      expect(clipboard.text, s.state.flowEditor.clipboard);
      expect(clipboard.text, contains('"level"'));
      expect(clipboard.text, isNot(contains('"count"')));
      expect(now().blocks.length, before + 1);
      final pasted = now().blocks.keys.toSet().difference({'level', 'count'});
      expect(now().blocks[pasted.single]!.type, now().blocks['level']!.type);
    });

    test('a paste pressed in one flow never lands in another', () async {
      api.invokes['$_root/dataflows/pump ▸ history'] = [
        Value.from([
          {..._tank, 'id': 'pump'},
        ]),
      ];
      s
        ..dispatchSync(SelectBlocksAction(const ['count']))
        ..dispatchSync(FlowEditAction(FlowEdit.copy));
      await pumpEventQueue();
      // the system clipboard answers the paste slowly
      clipboard.readDelays.add(const Duration(milliseconds: 60));
      s.dispatchSync(FlowEditAction(FlowEdit.paste, x: 10, y: 10));
      await s.dispatchAndWait(OpenFlowEditorAction('pump'));
      await Future<void>.delayed(const Duration(milliseconds: 150));
      expect(s.state.flowEditor.flowId, 'pump');
      expect(now().blocks.keys, unorderedEquals(['level', 'count']));
    });

    test('cut removes what it copied', () {
      s
        ..dispatchSync(SelectBlocksAction(const ['count']))
        ..dispatchSync(FlowEditAction(FlowEdit.cut));
      expect(now().blocks.containsKey('count'), isFalse);
      expect(s.state.flowEditor.clipboard, contains('"count"'));
    });

    test('Esc closes the viewer first, then the selection', () {
      s
        ..dispatchSync(SelectBlocksAction(const ['count']))
        ..dispatchSync(
          SetViewedFieldAction(
            FieldAt('count', rowOf('count', 'in.step')),
          ),
        )
        ..dispatchSync(FlowEditAction(FlowEdit.escape));
      expect(s.state.flowEditor.viewedField, isNull);
      expect(s.state.flowEditor.selection, isNotEmpty);
      s.dispatchSync(FlowEditAction(FlowEdit.escape));
      expect(s.state.flowEditor.selection, isEmpty);
    });

    test('+ and − of a variadic block', () {
      s.dispatchSync(
        PickPaletteEntryAction(EnginePick(bt('make_array')), x: 0, y: 0),
      );
      final id = now().blocks.values.last.id;
      List<Object?> inputs() =>
          (now().blocks[id]!.cfg['inputs'] as List<Object?>?) ??
          const ['0', '1'];
      final n = inputs().length;
      s.dispatchSync(ResizeBlockAction(id, add: true));
      expect(inputs().length, n + 1);
    });
  });
}

BlockType bt(String wire) => BlockType.fromWire(wire);
