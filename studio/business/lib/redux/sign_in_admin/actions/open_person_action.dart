import 'package:models/access_tab.dart';

import '../../access/actions/open_access_tab_action.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'check_person_action.dart';

/// *Roles by hand* of a company account in Access › Users: Access ›
/// Sign-in opens with *Check a person* on [name], where its roles from
/// groups and its roles by hand are shown apart (ADR 0060 §3.3).
class OpenPersonAction extends Action {
  OpenPersonAction(this.name);

  final String name;

  @override
  Future<AppState?> reduce() async {
    await dispatchAndWait(OpenAccessTabAction(AccessTab.signIn));
    await dispatchAndWait(CheckPersonAction(name));
    return null;
  }
}
