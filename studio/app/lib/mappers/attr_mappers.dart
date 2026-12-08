import 'package:business/redux/selectors.dart';
import 'package:business/wyrm/attr_presets.dart';
import 'package:ui/containers/attr_words.dart';
import 'package:ui/containers/identity_attrs.dart';
import 'package:ui/containers/sign_in_admin.dart';
import 'package:ui/containers/sign_in_test_card.dart';
import 'package:wyrm_client/wyrm_client.dart';

// Identity attributes (ADR 0061) as `ui` draws them: one exhaustive switch
// per enum (studio-rules §3); times leave here as `DateTime`s.

DateTime _at(int seconds) =>
    DateTime.fromMillisecondsSinceEpoch(seconds * 1000, isUtc: true).toLocal();

extension AttrTypeUi on AttrType {
  AttrKind get ui => switch (this) {
    AttrType.text => .text,
    AttrType.list => .list,
    AttrType.flag => .flag,
    AttrType.number => .number,
    AttrType.image => .image,
  };
}

extension AttrKindWire on AttrKind {
  AttrType get wire => switch (this) {
    AttrKind.text => .text,
    AttrKind.list => .list,
    AttrKind.flag => .flag,
    AttrKind.number => .number,
    AttrKind.image => .image,
  };
}

extension AttrSourceUi on AttrSource {
  AttrFrom get ui => switch (this) {
    AttrSource.idToken => .idToken,
    AttrSource.userInfo => .userInfo,
  };
}

extension AttrFromWire on AttrFrom {
  AttrSource get wire => switch (this) {
    AttrFrom.idToken => .idToken,
    AttrFrom.userInfo => .userInfo,
  };
}

extension AttrChangeWire on AttrChange {
  AttrTransform? get wire => switch (this) {
    AttrChange.none => null,
    AttrChange.rdn => .rdn,
  };
}

extension AttrPresetUi on AttrPreset {
  AttrSuggestion get ui => switch (this) {
    AttrPreset.entra => .entra,
    AttrPreset.google => .google,
    AttrPreset.keycloak => .keycloak,
    AttrPreset.okta => .okta,
    AttrPreset.activeDirectory => .activeDirectory,
    AttrPreset.openLdap => .openLdap,
  };
}

extension AttrProblemUi on AttrProblem {
  AttrTrouble get ui => switch (this) {
    AttrProblem.missing => .missing,
    AttrProblem.binary => .binary,
    AttrProblem.tooLong => .tooLong,
    AttrProblem.wrongType => .wrongType,
    AttrProblem.controlChars => .controlChars,
    AttrProblem.overBudget => .overBudget,
    AttrProblem.notJson => .notJson,
    AttrProblem.subMismatch => .subMismatch,
    AttrProblem.hostNotListed => .hostNotListed,
    AttrProblem.notImage => .notImage,
    AttrProblem.tooLarge => .tooLarge,
    AttrProblem.unreachable => .unreachable,
  };
}

extension IdentityAttrUi on IdentityAttr {
  AttrShownVm get ui => switch (this) {
    IdentityText(:final text) => AttrTextVm(text),
    IdentityList(:final items) => AttrListVm(items),
    IdentityFlag(:final flag) => AttrFlagVm(on: flag),
    IdentityNumber(:final number) => AttrNumberVm(number),
    IdentityImage(:final bytes) => AttrImageVm(bytes),
  };
}

extension AttrRowUi on AttrRow {
  AttrRowVm get ui => AttrRowVm(
    name: name,
    from: from,
    kind: type.ui,
    field: field,
    change: switch (transform) {
      AttrTransform.rdn => .rdn,
      null => .none,
    },
  );
}

extension AttrReadUi on AttrRead {
  AttrReadVm get ui => AttrReadVm(
    name: name,
    from: from,
    value: value?.ui,
    trouble: problem?.ui,
    troubleName: problemName,
    cut: cut,
  );
}

/// The standing of `/api/me`'s values; null for none (nothing to show).
AttrStanding? _standing(AttrState s) => switch (s) {
  AttrState.none => null,
  AttrState.fresh => .fresh,
  AttrState.stale => .stale,
  AttrState.loading => .loading,
  AttrState.unavailable => .unavailable,
};

/// What [IdentityAttrs] draws of [attrs]; null when the method maps
/// nothing (or the account is local).
IdentityAttrsVm? identityAttrsVmOf(
  Map<String, IdentityAttr> attrs,
  AttrState state,
  int? at, {
  String from = '',
}) => switch (_standing(state)) {
  final standing? => IdentityAttrsVm(
    attrs: [
      for (final e in attrs.entries)
        IdentityAttrVm(name: e.key, value: e.value.ui),
    ],
    standing: standing,
    from: from,
    readAt: switch (at) {
      final t? => _at(t),
      null => null,
    },
  ),
  null => null,
};

/// The person's own attributes (`/api/me`) as Account › Security shows
/// them; null for a local account or a method that maps none.
IdentityAttrsVm? ownAttrsVmOf(SelectSite site) => identityAttrsVmOf(
  site.attrs.unlock,
  site.attrsState,
  site.attrsAt,
  from: site.source ?? '',
);
