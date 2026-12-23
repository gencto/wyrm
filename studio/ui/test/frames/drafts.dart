import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/charts/trend_format.dart';
import 'package:ui/drafts/draft_change_view.dart';
import 'package:ui/drafts/draft_effects.dart';
import 'package:ui/drafts/draft_head.dart';
import 'package:ui/drafts/draft_list.dart';
import 'package:ui/models/tone.dart';
import 'package:ui/pages/drafts_page.dart';
import 'package:ui/views/view_checks.dart';
import 'package:ui/views/view_stage.dart';

final _now = DateTime.utc(2026, 12, 23, 14);

const _plc = 'wy/plant/downstream/s7/plc1';

final _page = DraftRowVm(
  id: 'd-3',
  title: 'Tank levels at a glance',
  when: _now.subtract(const Duration(minutes: 4)),
  state: .waiting,
  client: 'Claude Desktop',
);

final _flow = DraftRowVm(
  id: 'd-2',
  title: 'Fill the tank at night',
  when: _now.subtract(const Duration(hours: 2)),
  state: .waiting,
);

final List<DraftRowVm> _rows = [
  _page,
  _flow,
  DraftRowVm(
    id: 'd-1',
    title: 'Colours of the pump page',
    when: _now.subtract(const Duration(days: 1)),
    state: .accepted,
    client: 'Claude Desktop',
  ),
];

const _surface =
    '{"version":"v0.9","createSurface":'
    '{"surfaceId":"s","catalogId":"wyrm:views/0.1"}}';

const _components =
    '{"version":"v0.9","updateComponents":'
    '{"surfaceId":"s","components":[$_parts]}}';

const _parts =
    '{"id":"root","component":"Column",'
    '"children":["title","level","temp","cam"]},'
    '{"id":"title","component":"Text","text":"Tanks","variant":"h2"},'
    '{"id":"level","component":"Value","label":"Level",'
    '"value":{"path":"/$_plc/tank/level"},"unit":"%"},'
    '{"id":"temp","component":"Value","label":"Temperature",'
    '"value":{"path":"/$_plc/tank/temp"},"unit":"°C"},'
    '{"id":"cam","component":"Image","src":"http://cam.plant/tank.jpg"}';

const List<String> _doc = [
  _surface,
  _components,
];

DraftsPage _frame(DraftOpenVm? open) => DraftsPage(
  vm: DraftsVm(rows: _rows, now: _now, waiting: 2, open: open),
  onBack: () {},
  onRow: (_) {},
  onChange: (_) {},
  onSide: (_) {},
  onAccept: (_) {},
  onReplace: (_) {},
  onDecline: (_) {},
  onUndo: (_) {},
);

/// A page and an HTML page for a project: the picture and all the access.
Widget draftOfPage() => _frame(
  DraftOpenVm(
    head: DraftHeadVm(
      row: _page,
      project: 'Pump station',
      why:
          'You asked for both tanks on one screen. The plan is an HTML page '
          'because the catalog has no floor plan.',
      acceptable: true,
    ),
    changes: const [
      DraftChangeVm(kind: .page, name: 'overview', isNew: false),
      DraftChangeVm(kind: .artifact, name: 'plan.html', isNew: true),
      DraftChangeVm(kind: .project, name: '', isNew: false),
    ],
    picked: 0,
    side: .proposed,
    picture: DraftPictureVm(
      page: ViewStageVm(
        surfaceId: 's',
        messages: _doc.lock,
        data: const <String, Object>{
          '/$_plc/tank/level': 62.5,
          '/$_plc/tank/temp': 21.4,
        }.lock,
        format: trendFormat(),
      ),
      holdsHtml: true,
    ),
    effects: const DraftEffectsVm(
      partly: true,
      added: ['level', 'temp'],
      removed: ['old_level'],
      changed: ['title'],
      uses: [
        DraftUseVm(kind: .read, key: '$_plc/tank/level', page: 'overview'),
        DraftUseVm(kind: .read, key: '$_plc/tank/temp', page: 'overview'),
        DraftUseVm(
          kind: .query,
          key: 'dql:late_batches',
          page: 'overview',
          file: 'plan.html',
        ),
        DraftUseVm(
          kind: .load,
          key: 'http://cam.plant/tank.jpg',
          page: 'overview',
        ),
        DraftUseVm(
          kind: .act,
          key: '$_plc/pump/~act/start',
          page: 'overview',
          file: 'plan.html',
          off: true,
        ),
        DraftUseVm(
          kind: .command,
          key: '$_plc/tank/sp',
          page: 'overview',
          file: 'plan.html',
          off: true,
        ),
      ],
      checks: [
        ViewCheckVm(
          tone: Tone.warn,
          text:
              'You may not read `dql:late_batches`: the page shows nothing '
              'for it.',
        ),
      ],
    ),
  ),
);

/// A flow made from an older version: it waits.
Widget draftOfFlowStale() => _frame(
  DraftOpenVm(
    head: DraftHeadVm(
      row: _flow,
      flow: 'tank_fill',
      site: 'plant',
      why: 'Fills between 22:00 and 06:00, when the power is cheaper.',
      hold: .stale,
      replaceable: true,
    ),
    changes: const [
      DraftChangeVm(kind: .flow, name: 'tank_fill', isNew: false),
    ],
    picked: 0,
    side: .proposed,
    picture: const DraftPictureVm(hasPicture: false),
    effects: const DraftEffectsVm(
      partly: true,
      added: ['night', 'valve'],
      changed: ['scale'],
      wires: true,
      blocks: DraftNamesVm(changed: ['night_window']),
      fields: ['policy'],
      maxperm: 'config',
      maxpermWas: 'write',
      uses: [
        DraftUseVm(kind: .read, key: '$_plc/tank/level', block: 'level'),
        DraftUseVm(kind: .set, key: '$_plc/valve', block: 'valve'),
      ],
    ),
  ),
);

/// A flow that places a flow on a site below: what that one does there.
Widget draftOfFlowPlaced() => _frame(
  DraftOpenVm(
    head: DraftHeadVm(
      row: _flow,
      flow: 'night_fill',
      site: 'plant',
      why: 'Puts the night filling on the pump station itself.',
      acceptable: true,
    ),
    changes: const [
      DraftChangeVm(kind: .flow, name: 'night_fill', isNew: true),
    ],
    picked: 0,
    side: .proposed,
    picture: const DraftPictureVm(hasPicture: false),
    effects: const DraftEffectsVm(
      partly: true,
      added: ['place'],
      maxperm: 'config',
      uses: [
        DraftUseVm(
          kind: .read,
          key: 'wy/pumps/downstream/plc/tank/level',
          block: 'place/level',
          placed: 'wy/pumps/dataflows/tank_fill',
        ),
        DraftUseVm(
          kind: .set,
          key: 'wy/pumps/downstream/plc/valve',
          block: 'place/valve',
          placed: 'wy/pumps/dataflows/tank_fill',
        ),
        DraftUseVm(
          kind: .act,
          key: 'wy/pumps/dataflows/~act/deploy',
          block: 'place',
        ),
        DraftUseVm(
          kind: .act,
          key: 'wy/pumps/storage/~act/clear',
          block: 'place/reset',
          placed: 'wy/pumps/dataflows/tank_fill',
        ),
      ],
    ),
  ),
);

/// The project's own fields, and an HTML page as text.
Widget draftOfFields() => _frame(
  DraftOpenVm(
    head: DraftHeadVm(row: _page, project: 'Pump station', acceptable: true),
    changes: const [DraftChangeVm(kind: .project, name: '', isNew: false)],
    picked: 0,
    side: .proposed,
    picture: const DraftPictureVm(
      fields: [
        DraftFieldVm(field: .title, was: 'Pump station', now: 'Pumps north'),
        DraftFieldVm(field: .description, was: '', now: 'Both tanks'),
        DraftFieldVm(field: .menu, was: 'Overview', now: 'Overview, Plan'),
      ],
    ),
    effects: const DraftEffectsVm(),
  ),
);

/// The HTML page of a draft: its text, never a frame.
Widget draftOfHtml() => _frame(
  DraftOpenVm(
    head: DraftHeadVm(row: _page, project: 'Pump station', acceptable: true),
    changes: const [
      DraftChangeVm(kind: .artifact, name: 'plan.html', isNew: true),
    ],
    picked: 0,
    side: .proposed,
    picture: const DraftPictureVm(
      html: DraftHtmlVm(
        bytes: 48128,
        text:
            '<!doctype html>\n<title>Plan</title>\n<style>\n'
            '  body { margin: 0; }\n</style>\n<svg id="plan"></svg>',
      ),
    ),
    effects: const DraftEffectsVm(),
  ),
);

/// An inbox with nothing in it.
Widget draftsEmpty() => DraftsPage(
  vm: DraftsVm(rows: const [], now: _now),
  onBack: () {},
  onRow: (_) {},
  onChange: (_) {},
  onSide: (_) {},
  onAccept: (_) {},
  onReplace: (_) {},
  onDecline: (_) {},
  onUndo: (_) {},
);
