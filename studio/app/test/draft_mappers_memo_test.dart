// What the Draft screen shows of a draft is computed once, not on every
// change of the store while the screen is open: the difference of a page is
// two parses of up to 256 KiB.
import 'dart:ui' show Locale;

import 'package:app/common/trend.dart';
import 'package:app/mappers/draft_mappers.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/drafts/actions/select_draft_action.dart';
import 'package:business/redux/drafts/actions/show_draft_change_action.dart';
import 'package:business/redux/views/actions/create_view_project_action.dart';
import 'package:business/wyrm/decode/draft.dart' show documentHash;
import 'package:business/wyrm/drafts/draft_answer.dart';
import 'package:business/wyrm/drafts/draft_shown.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:models/view_project_meta.dart';
import 'package:storage/storage.dart';
import 'package:ui/drafts/draft_change_view.dart';
import 'package:ui/drafts/draft_effects.dart';
import 'package:ui/pages/drafts_page.dart';

import '../../business/test/support/drafts.dart';
import '../../business/test/support/fake_wyrm.dart';

final class _Read with Selectors, NothingInFlight {
  _Read(this.state);

  @override
  final AppState state;
}

void main() {
  setUpAll(() => S.load(const Locale('en')));

  test('the effects and the fields of a draft are kept while what they are '
      'made of stays; another change or site makes them again', () async {
    final settings = InMemoryKeyValueStorage();
    final store = fakeStore(settings: settings, viewCatalog: smallCatalog);
    await store.dispatchAndWait(
      CreateViewProjectAction(const ViewProjectMeta(title: 'Pump station')),
    );
    final kept = (await ViewProjects(settings).read('pump-station'))!;
    final answer = await take(
      store,
      draftJson([
        pageChange(
          'PROPOSED',
          base: documentHash(kept.docs['overview.a2ui.jsonl']!),
        ),
        {
          'kind': 'project',
          'base': documentHash(kept.docs[kept.manifest]!),
          'title': 'Pumps',
        },
      ]),
    );
    await store.dispatchAndWait(SelectDraftAction((answer as DraftTaken).id));
    DraftOpenVm open(AppState s) =>
        draftsVmOf(_Read(s), format: trendFormat()).open!;
    DraftEffectsVm effects(AppState s) => open(s).effects;
    List<DraftFieldVm> fields(AppState s) => open(s).picture.fields;

    final first = store.state;
    // what the screen does not hang on: the session, the clock
    final other = first.copyWith(
      site: first.site.copyWith(connected: !first.site.connected),
      clock: first.clock.copyWith(now: DateTime.utc(2030)),
    );
    expect(identical(draftShownOf(first), draftShownOf(other)), isTrue);
    expect(identical(effects(first), effects(other)), isTrue);
    expect(effects(first).changed, isNotEmpty);

    store.dispatchSync(ShowDraftChangeAction(change: 1));
    final second = store.state;
    expect(fields(second), isNotEmpty);
    expect(identical(effects(second), effects(first)), isFalse);
    final again = second.copyWith(
      site: second.site.copyWith(connected: !second.site.connected),
    );
    expect(identical(fields(second), fields(again)), isTrue);

    // another site is another answer
    final moved = first.copyWith(site: first.site.copyWith(current: 'other'));
    expect(identical(draftShownOf(first), draftShownOf(moved)), isFalse);
  });
}
