import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/assistant/plan_card.dart';
import 'package:ui/indicators/app_icon.dart';
import 'package:ui/indicators/app_icon_view.dart';
import 'package:ui/indicators/level_badge.dart';
import 'package:ui/theme/common.dart';

Widget _card(
  List<PlanStepVm> steps, {
  ValueChanged<int>? onOpenFlow,
}) => MaterialApp(
  theme: darkTheme(),
  home: Scaffold(
    body: SingleChildScrollView(
      child: PlanCard(
        vm: PlanCardVm(
          line: const PlanChecked(now: 1, atRun: 1),
          badge: .awaitingApproval,
          steps: steps,
        ),
        onOpenFlow: onOpenFlow,
      ),
    ),
  ),
);

/// Board *Assistant*: a step of a plan as the person reads it.
void main() {
  setUpAll(() => S.load(const Locale('en')));

  testWidgets('the check line has an icon of the set, not a glyph', (
    tester,
  ) async {
    await tester.pumpWidget(
      _card(const [
        PlanStepVm(
          n: 1,
          verb: .invoke,
          node: 'wy/plant/downstream/modbus/tcp',
          level: AccessLevel.config,
          check: .now,
        ),
        PlanStepVm(
          n: 2,
          verb: .set,
          node: 'wy/plant/downstream/modbus/tcp/a',
          level: AccessLevel.write,
          check: .atRun,
        ),
      ]),
    );

    expect(
      [
        for (final i in tester.widgetList<AppIconView>(
          find.byType(AppIconView),
        ))
          i.icon,
      ],
      [AppIcon.uiCheck, AppIcon.actionHist],
    );
    // the words alone, no mark typed into the text
    expect(find.text('checked against the live tree'), findsOneWidget);
    expect(
      find.text('checked when it runs: an earlier step makes this node'),
      findsOneWidget,
    );
    expect(find.textContaining('◷'), findsNothing);
    expect(find.textContaining('✓'), findsNothing);
  });

  testWidgets('the line about secret arguments is under the arguments', (
    tester,
  ) async {
    await tester.pumpWidget(
      _card(const [
        PlanStepVm(
          n: 1,
          verb: .invoke,
          node: 'wy/plant/downstream/http',
          level: AccessLevel.config,
          args: [StepArgVm.shown('name', 'erp'), StepArgVm.masked('password')],
          argsNote: .secret,
        ),
      ]),
    );

    expect(find.text('••••••'), findsOneWidget);
    expect(
      find.textContaining('A secret argument is not shown.'),
      findsOneWidget,
    );
  });

  testWidgets('a deploy step shows every command and every key it reads', (
    tester,
  ) async {
    final opened = <int>[];
    PlanStepVm step({bool opens = true}) => PlanStepVm(
      n: 2,
      verb: .deploy,
      node: 'wy/plant/dataflows',
      level: AccessLevel.config,
      flow: FlowProposalVm(
        id: 'co2',
        base: 3,
        restores: 1,
        blocks: 40,
        commands: [
          for (var i = 0; i < 12; i++)
            FlowCommandVm('downstream/ahu/p$i/~set', AccessLevel.write),
        ],
        sources: [for (var i = 0; i < 12; i++) 'downstream/plc/s$i'],
        opens: opens,
      ),
    );
    await tester.pumpWidget(_card([step()], onOpenFlow: opened.add));

    expect(
      find.textContaining('changes version 3: brings back version 1'),
      findsOneWidget,
    );
    // none is folded away: the person signs for each
    for (var i = 0; i < 12; i++) {
      expect(find.textContaining('p$i/~set'), findsOneWidget);
      expect(find.textContaining('plc/s$i'), findsWidgets);
    }
    final open = find.text('Open in the flow editor');
    await tester.ensureVisible(open);
    await tester.tap(open);
    expect(opened, [2]);

    // a plan that no longer waits offers nothing
    await tester.pumpWidget(
      _card([step(opens: false)], onOpenFlow: opened.add),
    );
    expect(find.text('Open in the flow editor'), findsNothing);
  });
}
