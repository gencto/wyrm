import 'package:equatable/equatable.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/block_def.dart';
import 'package:models/block_type.dart';
import 'package:models/flow_block.dart';
import 'package:models/flow_draft.dart';
import 'package:models/flow_step.dart';
import 'package:models/port_end.dart';
import 'package:models/repeat_row.dart';

import 'flow_each.dart';
import 'mappers/block_cfg.dart';

/// The pipeline a step reports into when its block names none.
const mainPipeline = 'main';

/// How deep custom blocks nest (spec 06: depth ≤ 4).
const _maxDepth = 4;

/// The progress steps of a flow definition (ADR 0076 §3, §4), found as the
/// engine names them, and the blocks that report into them.
final class FlowSteps extends Equatable {
  const FlowSteps({required this.steps, required this.reports});

  static const none = FlowSteps(
    steps: IListConst([]),
    reports: IMapConst({}),
  );

  /// Every step, by pipeline, column, then lane.
  final IList<FlowStep> steps;

  /// The full name of the step each reporter reports into, by its engine
  /// node id (`step_report`, an action block's `step`, and a `step`
  /// block itself): what colours a block on the canvas.
  final IMap<String, String> reports;

  @override
  List<Object?> get props => [steps, reports];
}

/// The steps of [flow] (ADR 0076): its `step` blocks, also inside the
/// custom blocks it uses (`<instance>/<id>`, spec 06 0.2.24 inlining) and
/// inside the block a `repeat` runs once per row (one step `<repeat>/<id>`
/// for all its instances, spec 06 0.2.43) and inside an instance made once
/// per item (`each`, spec 06 0.2.47: one step `<instance>/<id>` for all its
/// copies, each copy's own step `<instance>/<n>/<id>` kept beside it; a
/// list without items makes no copy, so no step), with what reports into
/// them
/// (`step_report`, the `step` field of `invoke`/`set`, a custom block's
/// input whose `to` is `<inner>.step`).
///
/// Where each is drawn (ADR 0076 §4): steps with one `stage` name share a
/// column; a step without one stands in the column of its depth, the
/// longest path to it from the flow's sources (the `run` block among them
/// in the usual wiring), a reporter counting as a wire into its step and a
/// loop (through `delay`) cut where it closes. Columns go by the least
/// depth of their steps; at one depth a named stage comes first. The
/// steps of a column are its lanes, by depth, then by where their block
/// stands on the canvas (top first), then by name. Each pipeline has its
/// own columns.
FlowSteps flowStepsOf(FlowDraft flow) {
  final g = _Graph(flow.defs)
    ..expand(flow, prefix: '', top: null, depth: 0, path: const []);
  if (g.found.isEmpty) {
    return FlowSteps.none;
  }
  final byName = {for (final s in g.found) s.name: s};
  final reports = <String, String>{
    for (final s in g.found) s.node: s.name,
  };
  for (final r in g.reporters) {
    final name = _resolve(r.prefix, r.ref, byName);
    if (name != null) {
      reports[r.node] = name;
      // a reference is a wire from the reporter into its step
      g.wire(r.node, byName[name]!.node);
    }
  }
  final depth = g.depths();
  final y = {for (final b in flow.blocks.values) b.id: b.y};
  final steps = <FlowStep>[];
  final pipelines = {for (final s in g.found) s.pipeline}.toList()
    ..sort(
      (a, b) =>
          a == mainPipeline ? -1 : (b == mainPipeline ? 1 : a.compareTo(b)),
    );
  for (final p in pipelines) {
    final mine = [
      for (final s in g.found)
        if (s.pipeline == p) s,
    ];
    int d(_Found s) => depth[s.node] ?? 0;
    // A named stage is one column at the least depth of its steps; a step
    // without one has the column of its own depth.
    final named = <String, int>{};
    for (final s in mine) {
      if (s.stage case final n?) {
        named[n] = named.containsKey(n) ? _min(named[n]!, d(s)) : d(s);
      }
    }
    final columns = <_Column>{
      for (final MapEntry(:key, :value) in named.entries) _Column(value, key),
      for (final s in mine)
        if (s.stage == null) _Column(d(s), null),
    }.toList()..sort();
    int column(_Found s) => columns.indexOf(
      _Column(
        s.stage == null ? d(s) : named[s.stage]!,
        s.stage,
      ),
    );
    final lanes = <int, List<_Found>>{};
    for (final s in mine) {
      (lanes[column(s)] ??= []).add(s);
    }
    for (final MapEntry(key: c, value: col)
        in lanes.entries.toList()..sort((a, b) => a.key - b.key)) {
      col.sort((a, b) {
        final byDepth = d(a) - d(b);
        if (byDepth != 0) {
          return byDepth;
        }
        final byY = (y[a.top] ?? 0).compareTo(y[b.top] ?? 0);
        return byY != 0 ? byY : a.name.compareTo(b.name);
      });
      for (final (lane, s) in col.indexed) {
        steps.add(
          FlowStep(
            name: s.name,
            title: s.title,
            block: s.top,
            pipeline: p,
            stage: s.stage,
            total: s.total,
            column: c,
            lane: lane,
            repeated: s.repeat != null && s.each == null,
            repeat: s.each == null
                ? s.repeat ?? const IListConst([])
                : const IListConst([]),
            copies: s.each?.rowsOf(s.name) ?? const IListConst([]),
            each: s.each?.path ?? const IListConst([]),
          ),
        );
      }
    }
  }
  return FlowSteps(steps: steps.lock, reports: reports.lock);
}

int _min(int a, int b) => a < b ? a : b;

/// The step a reference [ref] from a node under [prefix] names: the
/// nearest one from the node's own level outwards (spec 06: `a1/b2/x`,
/// `a1/x`, `x`); null when none is.
String? _resolve(String prefix, String ref, Map<String, _Found> steps) {
  var at = prefix;
  while (true) {
    if (steps.containsKey('$at$ref')) {
      return '$at$ref';
    }
    if (at.isEmpty) {
      return null;
    }
    final cut = at.lastIndexOf('/', at.length - 2);
    at = cut < 0 ? '' : at.substring(0, cut + 1);
  }
}

/// A column of a pipeline: the depth it stands at and its stage name.
final class _Column extends Equatable implements Comparable<_Column> {
  const _Column(this.depth, this.stage);

  final int depth;
  final String? stage;

  @override
  int compareTo(_Column o) {
    if (depth != o.depth) {
      return depth - o.depth;
    }
    if ((stage == null) != (o.stage == null)) {
      return stage == null ? 1 : -1;
    }
    return (stage ?? '').compareTo(o.stage ?? '');
  }

  @override
  List<Object?> get props => [depth, stage];
}

/// A step block found while inlining.
final class _Found {
  _Found({
    required this.node,
    required this.name,
    required this.title,
    required this.top,
    required this.pipeline,
    required this.stage,
    required this.total,
    required this.repeat,
    required this.each,
  });

  final String node;
  final String name;
  final String title;
  final String top;
  final String pipeline;
  final String? stage;
  final int? total;

  /// The `repeat` it is inside of, node by node ([FlowStep.repeat]); null
  /// when it is inside none.
  final IList<String>? repeat;

  /// The instance with `each` it is inside of; null when it is inside
  /// none. Its copies are one row of the pipeline, as a repeat's rows
  /// are, so it wins over [repeat] (a repeat inside a copy).
  final _Each? each;
}

/// An instance made once per item, while its block is inlined: where it
/// is, and its list.
final class _Each {
  const _Each(this.path, this.node, this.items);

  /// Node by node from the flow's own level ([FlowStep.each]).
  final IList<String> path;

  /// Its engine id (`m`, `a/m`): copy `n` is `<node>/<n>`.
  final String node;
  final IList<String> items;

  /// The step [name] (found in the one inlined copy, `<node>/<rest>`) in
  /// each copy: `<node>/<n>/<rest>`, with the copy's item as its label.
  IList<RepeatRow> rowsOf(String name) {
    final rest = name.substring(node.length);
    return [
      for (final (n, item) in items.indexed)
        RepeatRow(row: n, step: '$node/$n$rest', label: item),
    ].lock;
  }
}

/// A block that reports into a step it names.
final class _Reporter {
  const _Reporter(this.node, this.prefix, this.ref);

  final String node;
  final String prefix;
  final String ref;
}

/// The flow inlined as the engine compiles it (`<instance>/<inner>`), as
/// far as the steps need: its nodes, its wires and its step blocks.
final class _Graph {
  _Graph(this.defs);

  final IMap<String, BlockDef> defs;
  final found = <_Found>[];
  final reporters = <_Reporter>[];
  final _into = <String, Set<String>>{};

  /// The custom block of each inlined instance, by its engine id.
  final _instances = <String, BlockDef>{};

  /// The step a reporter is given by the instance it is inside of (a
  /// custom block's input whose `to` is `<inner>.step`), resolved there.
  final _given = <String, _Reporter>{};

  /// The wires of each level by its prefix, before the instances' ports
  /// are resolved.
  final _levels = <String, FlowDraft>{};

  void wire(String from, String to) {
    (_into[to] ??= {}).add(from);
    _into.putIfAbsent(from, () => {});
  }

  void expand(
    FlowDraft body, {
    required String prefix,
    required String? top,
    required int depth,
    required List<String> path,
    IList<String>? repeat,
    _Each? each,
  }) {
    _levels[prefix] = body;
    for (final b in body.blocks.values) {
      final node = '$prefix${b.id}';
      final at = top ?? b.id;
      _into.putIfAbsent(node, () => {});
      switch (b.type) {
        case CustomType(:final name):
          final def = defs[name];
          if (def == null || depth >= _maxDepth) {
            continue;
          }
          // Made once per item: its block is inlined once here (the
          // copies are alike), and each step found inside stands for all
          // of them. An empty list makes no copy. A list inside a copy is
          // refused by the engine: read as a plain instance.
          final items = each == null ? eachOf(b)?.items : null;
          if (items != null && items.isEmpty) {
            continue;
          }
          _instances[node] = def;
          _give(b, def, node, prefix);
          expand(
            def.body,
            prefix: '$node/',
            top: at,
            depth: depth + 1,
            path: [...path, b.id],
            repeat: repeat,
            each: items == null
                ? each
                : _Each([...path, b.id].lock, node, items),
          );
        case BoundaryType():
          continue;
        case EngineType(known: KnownBlock.repeat):
          final def = switch (b.cfgText(BlockCfgKey.block)) {
            final n? => defs[n],
            null => null,
          };
          if (def == null || depth >= _maxDepth) {
            continue;
          }
          // `values` as an instance's: a step id given to the model
          _give(b, def, node, prefix);
          expand(
            def.body,
            prefix: '$node/',
            top: at,
            depth: depth + 1,
            path: [...path, b.id],
            repeat: [...path, b.id].lock,
            each: each,
          );
          // The rows reach every node of the model through the repeat.
          for (final n in _into.keys.toList()) {
            if (n.startsWith('$node/')) {
              wire(node, n);
            }
          }
        case EngineType(known: KnownBlock.step):
          final id = b.cfgText(BlockCfgKey.stepId) ?? '';
          if (id.isEmpty) {
            continue;
          }
          found.add(
            _Found(
              node: node,
              name: '$prefix$id',
              title: switch (b.cfgText(BlockCfgKey.title)) {
                final t? when t.isNotEmpty => t,
                _ => id,
              },
              top: at,
              pipeline: switch (b.cfgText(BlockCfgKey.pipeline)) {
                final p? when p.isNotEmpty => p,
                _ => mainPipeline,
              },
              stage: switch (b.cfgText(BlockCfgKey.stage)) {
                final s? when s.isNotEmpty => s,
                _ => null,
              },
              total: switch (b.param(BlockCfgKey.total.wire)) {
                JsonNumber(:final value) when value > 0 => value.toInt(),
                _ => null,
              },
              repeat: repeat,
              each: each,
            ),
          );
        case EngineType(
          known: KnownBlock.stepReport || KnownBlock.invoke || KnownBlock.set,
        ):
          final own = b.cfgText(BlockCfgKey.step);
          if (_given[node] case final g?) {
            reporters.add(g);
          } else if (own != null && own.isNotEmpty) {
            reporters.add(_Reporter(node, prefix, own));
          }
        case EngineType():
          continue;
      }
    }
  }

  /// The inner reporters instance [b] of [def] gives a step: each input
  /// whose `to` is `<inner>.step`, with the instance's value for it (or
  /// the input's default), named from the instance's own level.
  void _give(FlowBlock b, BlockDef def, String node, String prefix) {
    final values = b.cfgValues;
    for (final p in def.inputs) {
      final ref = switch (values[p.name] ?? p.defaultValue) {
        JsonText(:final text) when text.isNotEmpty => text,
        _ => null,
      };
      if (ref == null) {
        continue;
      }
      for (final e in p.ends) {
        if (e.port == BlockCfgKey.step.wire) {
          final inner = '$node/${e.block}';
          _given[inner] = _Reporter(inner, prefix, ref);
        }
      }
    }
  }

  /// The wires of every level, the instances' ports resolved to the inner
  /// nodes they lead to and from.
  void _resolveWires() {
    for (final MapEntry(key: prefix, value: body) in _levels.entries) {
      for (final e in body.edges) {
        for (final from in _sources('$prefix${e.from}', e.fromPort, 0)) {
          for (final to in _targets('$prefix${e.to}', e.toPort, 0)) {
            if (_into.containsKey(from) && _into.containsKey(to)) {
              wire(from, to);
            }
          }
        }
      }
    }
  }

  Iterable<String> _targets(String node, String port, int depth) sync* {
    final def = _instances[node];
    if (def == null || depth > _maxDepth) {
      yield node;
      return;
    }
    for (final p in def.inputs) {
      if (p.name == port) {
        for (final PortEnd(:block, port: inner) in p.ends) {
          yield* _targets('$node/$block', inner, depth + 1);
        }
      }
    }
  }

  Iterable<String> _sources(String node, String port, int depth) sync* {
    final def = _instances[node];
    if (def == null || depth > _maxDepth) {
      yield node;
      return;
    }
    for (final p in def.outputs) {
      if (p.name == port) {
        for (final PortEnd(:block, port: inner) in p.ends.take(1)) {
          yield* _sources('$node/$block', inner, depth + 1);
        }
      }
    }
  }

  /// The depth of every node: the longest path to it from a node nothing
  /// feeds; a wire that closes a loop is cut.
  Map<String, int> depths() {
    _resolveWires();
    final depth = <String, int>{};
    final open = <String>{};
    int of(String n) {
      if (depth[n] case final d?) {
        return d;
      }
      open.add(n);
      var d = 0;
      for (final p in _into[n] ?? const <String>{}) {
        if (!open.contains(p)) {
          final above = of(p) + 1;
          if (above > d) {
            d = above;
          }
        }
      }
      open.remove(n);
      return depth[n] = d;
    }

    for (final n in _into.keys) {
      of(n);
    }
    return depth;
  }
}
