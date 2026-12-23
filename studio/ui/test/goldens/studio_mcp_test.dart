import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/alerts/toast_stack.dart';
import 'package:ui/system/studio_mcp_dialog.dart';
import 'package:ui/theme/common.dart';

import '../frames/harness.dart';

/// *Studio for Claude* (ADR 0079) in both themes: off with no client, two
/// clients and their calls, the token of a new one; and the notice of a
/// setting a client changed. At 1440 × 1000 and 2×.
void main() {
  if (!Platform.isMacOS) {
    test('goldens', () {}, skip: 'goldens are compared on macOS');
    return;
  }

  setUpAll(() => S.load(const Locale('en')));

  final now = DateTime(2026, 12, 23, 14, 25);
  StudioMcpVm vm({
    bool on = true,
    bool moved = false,
    List<McpClientVm> clients = const [],
  }) => StudioMcpVm(
    address: 'http://127.0.0.1:${moved ? 52814 : 8481}/mcp',
    port: 8481,
    now: now,
    most: 8,
    on: on,
    moved: moved,
    clients: clients,
  );
  final two = [
    McpClientVm(
      id: 'a',
      name: 'Claude Code',
      lastUsed: now.subtract(const Duration(minutes: 5)),
      maySee: true,
      calls: [
        McpCallVm(
          tool: 'studio_settings_set',
          at: now.subtract(const Duration(minutes: 5)),
          answer: .answered,
        ),
        McpCallVm(
          tool: 'studio_project_read',
          project: 'boilers',
          at: now.subtract(const Duration(minutes: 6)),
          answer: .answered,
        ),
        McpCallVm(
          tool: 'studio_open',
          project: 'boilers',
          at: now.subtract(const Duration(minutes: 9)),
          answer: .busy,
        ),
      ],
    ),
    const McpClientVm(id: 'b', name: 'Claude Desktop'),
  ];

  Future<void> shoot(
    WidgetTester tester,
    String name,
    Widget child, {
    required bool dark,
    Future<void> Function()? then,
  }) async {
    tester.view.physicalSize = const Size(2880, 2000);
    tester.view.devicePixelRatio = 2;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      frame(
        Center(child: child),
        theme: (dark ? darkTheme() : lightTheme()).copyWith(
          platform: TargetPlatform.macOS,
        ),
      ),
    );
    await tester.pump();
    await then?.call();
    await tester.pump(const Duration(milliseconds: 400));
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('$name${dark ? '' : '_light'}.png'),
    );
    await tester.pumpWidget(const SizedBox());
  }

  StudioMcpDialog dialog(StudioMcpVm vm) => StudioMcpDialog(
    vm: vm,
    onOn: (_) {},
    onAdd: (_) async => 'b3l0SndR0kXq7mZ2v9TfJ4cH1sYp6wQaEoUi8LgNzKk',
    onRemove: (_) {},
    onToggleSees: (_) {},
    onCopy: (_) {},
  );

  for (final dark in [true, false]) {
    final theme = dark ? 'dark' : 'light';
    testWidgets(
      'off, no client ($theme)',
      (t) => shoot(t, 'studio_mcp_off', dialog(vm(on: false)), dark: dark),
    );

    testWidgets(
      'two clients and the calls of one ($theme)',
      (t) => shoot(
        t,
        'studio_mcp_clients',
        dialog(vm(clients: two)),
        dark: dark,
        then: () => t.tap(find.text('Last calls · 3')),
      ),
    );

    testWidgets(
      'the token of a new client, on another port ($theme)',
      (t) => shoot(
        t,
        'studio_mcp_token',
        dialog(vm(moved: true, clients: [two.last])),
        dark: dark,
        then: () async {
          await t.enterText(
            find.byKey(const ValueKey('mcp-client-name')),
            'Claude Desktop',
          );
          await t.pump();
          await t.tap(find.text('Add client'));
          await t.pump();
        },
      ),
    );

    testWidgets(
      'a client changed a setting ($theme)',
      (t) => shoot(
        t,
        'studio_mcp_toast',
        SizedBox(
          width: ToastStack.width,
          child: ToastStack(
            toasts: [
              ToastVm.settingChanged(1, client: 'Claude Code', setting: .theme),
            ],
            onDismiss: (_) {},
            onUndo: (_) {},
          ),
        ),
        dark: dark,
      ),
    );
  }
}
