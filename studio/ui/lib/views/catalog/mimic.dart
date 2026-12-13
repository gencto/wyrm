import 'package:genui/genui.dart';
import 'package:json_schema_builder/json_schema_builder.dart' as jsb;

import '../view_pipe.dart';
import '../view_shape.dart';
import 'bind.dart';
import 'schemas.dart';

/// `Shape`: an outline that fills its box, coloured by a rule
/// (docs/design/specs/genui-views.md §3.7).
final jsb.Schema shapeSchema = part({
  'kind': jsb.S.string(
    enumValues: [for (final k in ShapeKind.values) k.wire],
  ),
  'rules': rulesSchema,
});

final shapeItem = CatalogItem(
  name: 'Shape',
  dataSchema: shapeSchema,
  widgetBuilder: (item) {
    final data = PartData.of(item);
    final rules = data.rulesAt('rules');
    return ViewBind(
      dataContext: item.dataContext,
      props: ruleProps(rules),
      builder: (context, v) => ViewShape(
        vm: ViewShapeVm(
          kind: .fromWire(data.textAt('kind')),
          state: ruleState(rules, v),
        ),
      ),
    );
  },
);

/// `Pipe`: a line through its box; `flow` says whether it flows
/// (docs/design/specs/genui-views.md §3.7).
final jsb.Schema pipeSchema = part({
  'route': jsb.S.string(
    enumValues: [for (final r in PipeRoute.values) r.wire],
  ),
  'flow': boundBool,
  'rules': rulesSchema,
});

final pipeItem = CatalogItem(
  name: 'Pipe',
  dataSchema: pipeSchema,
  widgetBuilder: (item) {
    final data = PartData.of(item);
    final rules = data.rulesAt('rules');
    return ViewBind(
      dataContext: item.dataContext,
      props: [data.propAt('flow'), ...ruleProps(rules)],
      builder: (context, v) => ViewPipe(
        vm: ViewPipeVm(
          route: .fromWire(data.textAt('route')),
          state:
              ruleState(rules, v.sublist(1)) ??
              switch (boolOf(v[0])) {
                true => .on,
                false => .off,
                null => null,
              },
        ),
      ),
    );
  },
);
