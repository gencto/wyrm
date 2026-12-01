import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/install_field.dart';
import 'package:models/install_source.dart';

import '../../app_state.dart';
import '../../common/action.dart';

/// The package brought to Add a link. What the broker said of the URL or
/// the ref it refused is said no longer once the source changes, and the
/// rights accepted for the package before are accepted no longer: consent
/// is given to one package, not to whatever comes next. What the check
/// found (`checks`, its manifest and rights) was of the
/// package before: it goes too, so that *Continue* never reads it as the
/// check of this one (#140).
class SetSourceAction extends Action {
  SetSourceAction(this.source);

  final InstallSource? source;

  @override
  AppState reduce() {
    final keepRefusal = switch (linkInstall.refusedField) {
      null || InstallField.name => true,
      InstallField.url || InstallField.git || InstallField.ref => false,
    };
    return state.copyWith.linkInstall(
      source: source,
      acceptRights: false,
      checks: const IListConst([]),
      manifest: null,
      rights: null,
      refusedField: keepRefusal ? linkInstall.refusedField : null,
      refusedSaid: keepRefusal ? linkInstall.refusedSaid : null,
    );
  }
}
