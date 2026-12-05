import 'package:genui/genui.dart';
import 'package:json_schema_builder/json_schema_builder.dart';
import 'package:material_ui/material_ui.dart';

import '../../buttons/button.dart';
import '../view_slider.dart';
import '../view_style.dart';
import '../view_switch.dart';
import 'bind.dart';
import 'schemas.dart';

/// `Switch`: a bool point and the action that writes the other value
/// (`{"path": "$value"}` in its context).
final Schema switchSchema = part(
  {
    'label': S.string(),
    'value': boundBool,
    'action': actionSchema,
    'confirm': S.string(),
    'enabledWhen': enabledWhenSchema,
  },
  ['value'],
);

final switchItem = CatalogItem(
  name: 'Switch',
  dataSchema: switchSchema,
  widgetBuilder: (item) {
    final data = PartData.of(item);
    final action = data.actionAt('action');
    final enabledWhen = data.enabledAt('enabledWhen');
    return ViewBind(
      dataContext: item.dataContext,
      props: [data.propAt('value'), ...enabledProps(enabledWhen)],
      builder: (context, v) => ViewSwitch(
        label: data.textAt('label') ?? '',
        value: boolOf(v[0]),
        onChanged: action != null && isEnabled(enabledWhen, v[1], v[2])
            ? (on) => fireAction(
                item,
                action,
                value: on,
                confirm: data.textAt('confirm'),
              )
            : null,
      ),
    );
  },
);

/// `Slider`: a number point in a range and the action that writes the
/// value the user lets go of.
final Schema sliderSchema = part(
  {
    'label': S.string(),
    'value': boundNumber,
    'min': S.number(),
    'max': S.number(),
    'step': S.number(),
    'unit': S.string(),
    'action': actionSchema,
    'confirm': S.string(),
    'enabledWhen': enabledWhenSchema,
  },
  ['value', 'min', 'max'],
);

final sliderItem = CatalogItem(
  name: 'Slider',
  dataSchema: sliderSchema,
  widgetBuilder: (item) {
    final data = PartData.of(item);
    final action = data.actionAt('action');
    final enabledWhen = data.enabledAt('enabledWhen');
    final value = data.propAt('value');
    final step = numberOf(data.datumAt('step'));
    return ViewBind(
      dataContext: item.dataContext,
      props: [
        value,
        ...metaOf(item.dataContext, value).take(2),
        ...enabledProps(enabledWhen),
      ],
      builder: (context, v) => ViewSlider(
        vm: ViewSliderVm(
          label: data.textAt('label') ?? '',
          value: numberOf(v[0]),
          min: numberOf(data.datumAt('min')) ?? 0,
          max: numberOf(data.datumAt('max')) ?? 100,
          step: step,
          unit: data.textAt('unit') ?? v[1].shown ?? '',
          decimals:
              integerOf(v[2]) ??
              (step != null && step == step.roundToDouble() ? 0 : 1),
          enabled: action != null && isEnabled(enabledWhen, v[3], v[4]),
        ),
        onCommit: (value) => fireAction(
          item,
          action,
          value: value,
          confirm: data.textAt('confirm'),
        ),
      ),
    );
  },
);

/// `Button`: a labelled action. `variant` is its role (primary, neutral,
/// danger), never a colour.
final Schema buttonSchema = part(
  {
    'label': S.string(),
    'variant': S.string(enumValues: ['primary', 'neutral', 'danger']),
    'confirm': S.string(),
    'enabledWhen': enabledWhenSchema,
    'action': actionSchema,
  },
  ['label', 'action'],
);

final buttonItem = CatalogItem(
  name: 'Button',
  dataSchema: buttonSchema,
  widgetBuilder: (item) {
    final data = PartData.of(item);
    final variant = ButtonVariant.fromWire(data.textAt('variant'));
    final enabledWhen = data.enabledAt('enabledWhen');
    return ViewBind(
      dataContext: item.dataContext,
      props: enabledProps(enabledWhen),
      builder: (context, v) {
        final d = ViewScope.densityOf(context);
        final label = data.textAt('label') ?? '';
        final onPressed = isEnabled(enabledWhen, v[0], v[1])
            ? () => fireAction(
                item,
                data.actionAt('action'),
                confirm: data.textAt('confirm'),
                danger: variant == .danger,
              )
            : null;
        return SizedBox(
          height: d.button,
          child: switch (variant) {
            .primary => Button.primary(
              label: label,
              onPressed: onPressed,
              expand: true,
              fontSize: d.type.body,
            ),
            .danger => Button.danger(
              label: label,
              onPressed: onPressed,
              expand: true,
              fontSize: d.type.body,
            ),
            .neutral => Button.secondary(
              label: label,
              onPressed: onPressed,
              expand: true,
              fontSize: d.type.body,
            ),
          },
        );
      },
    );
  },
);

/// A button's `variant`: its role, never a colour.
enum ButtonVariant {
  primary('primary'),
  neutral('neutral'),
  danger('danger');

  const ButtonVariant(this.wire);

  /// The name in a document.
  final String wire;

  /// The variant [name] names; [neutral] for anything else.
  static ButtonVariant fromWire(String? name) =>
      values.where((v) => v.wire == name).firstOrNull ?? neutral;
}
