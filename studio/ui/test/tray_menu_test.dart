// The menu of Studio's icon in the system tray (docs/studio.md §7.9).
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/shell/studio_frame.dart';
import 'package:ui/shell/tray_menu.dart';

List<String> _labels(List<TrayLine> lines) => [
  for (final l in lines)
    switch (l) {
      TrayItem(:final label) => label,
      TraySeparator() => '—',
    },
];

void main() {
  const projects = [
    TrayProjectVm(id: 'plant', title: 'Plant · demo'),
    TrayProjectVm(id: 'boiler', title: 'Boiler room'),
  ];

  group('en', () {
    setUpAll(() => S.load(const Locale('en')));

    test('Open, the workspaces, the projects, Quit, in this order', () {
      final lines = trayMenu(signedIn: true, projects: projects);

      expect(_labels(lines), [
        'Open WYRM Studio',
        '—',
        for (final t in WorkspaceTab.values) t.label,
        '—',
        'Projects',
        'Plant · demo',
        'Boiler room',
        '—',
        'Quit WYRM Studio',
      ]);
      expect(
        lines.first,
        const TrayItem(
          label: 'Open WYRM Studio',
          pick: TrayOpenStudio(),
        ),
      );
      expect(
        lines
            .whereType<TrayItem>()
            .map((i) => i.pick)
            .whereType<TrayOpenWorkspace>()
            .map((p) => p.tab),
        WorkspaceTab.values,
      );
      expect(
        lines
            .whereType<TrayItem>()
            .map((i) => i.pick)
            .whereType<TrayOpenProject>()
            .map((p) => p.id),
        ['plant', 'boiler'],
      );
      expect(
        lines.last,
        const TrayItem(label: 'Quit WYRM Studio', pick: TrayQuit()),
      );
    });

    test('the Projects heading cannot be picked', () {
      final heading = trayMenu(
        signedIn: true,
        projects: projects,
      ).whereType<TrayItem>().firstWhere((i) => i.label == 'Projects');

      expect(heading.enabled, isFalse);
      expect(heading.pick, isNull);
    });

    test('no project kept: one line that says so', () {
      final lines = trayMenu(signedIn: true, projects: const []);
      final at = _labels(lines).indexOf('Projects');

      expect(
        lines[at + 1],
        const TrayItem(label: 'No projects yet', enabled: false),
      );
      expect(lines[at + 2], const TraySeparator());
    });

    test('shared views: the first line and the tooltip say so, each project '
        'served is marked', () {
      final lines = trayMenu(
        signedIn: true,
        sharing: TraySharing.network,
        projects: const [
          TrayProjectVm(id: 'plant', title: 'Plant · demo', shared: true),
          TrayProjectVm(id: 'boiler', title: 'Boiler room'),
        ],
      );
      expect(
        lines.first,
        const TrayItem(
          label: 'Views are shared on the network',
          enabled: false,
        ),
      );
      expect(
        _labels(lines),
        containsAllInOrder(['Plant · demo (shared)', 'Boiler room']),
      );
      expect(
        trayTooltip(TraySharing.here),
        'WYRM Studio\nViews are shared on this computer',
      );
      expect(trayTooltip(), 'WYRM Studio');
    });

    test('without a session only Open and Quit can be picked', () {
      final picked = [
        for (final i in trayMenu(
          signedIn: false,
          projects: projects,
        ).whereType<TrayItem>())
          if (i.enabled) i.pick,
      ];

      expect(picked, const [TrayOpenStudio(), TrayQuit()]);
    });
  });

  group('uk', () {
    setUpAll(() => S.load(const Locale('uk')));

    test('the menu speaks Ukrainian', () {
      final labels = _labels(trayMenu(signedIn: true, projects: const []));

      expect(labels.first, 'Відкрити WYRM Studio');
      expect(labels, containsAllInOrder(['Проєкти', 'Проєктів ще немає']));
      expect(labels.last, 'Вийти з WYRM Studio');
    });
  });
}
