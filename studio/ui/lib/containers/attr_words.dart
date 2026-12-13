import 'package:localization/localization.dart';

// The words of identity attributes (ADR 0061) as Access › Sign-in and the
// tests show them: one `ui` enum per set, each with its label.

/// What a mapped value becomes.
enum AttrKind {
  text,
  list,
  flag,
  number,
  image;

  String get label => switch (this) {
    text => S.current.attrTypeText,
    list => S.current.attrTypeList,
    flag => S.current.attrTypeFlag,
    number => S.current.attrTypeNumber,
    image => S.current.attrTypeImage,
  };
}

/// A change of a value read; [none] keeps it as it is.
enum AttrChange {
  none,
  rdn;

  String get label => switch (this) {
    none => S.current.attrTransformNone,
    rdn => S.current.attrTransformRdn,
  };
}

/// Where an OIDC method reads its mapped claims.
enum AttrFrom {
  idToken,
  userInfo;

  String get label => switch (this) {
    idToken => S.current.attrSourceIdToken,
    userInfo => S.current.attrSourceUserInfo,
  };
}

/// A provider whose usual rows Studio suggests.
enum AttrSuggestion {
  entra,
  google,
  keycloak,
  okta,
  activeDirectory,
  openLdap;

  String get label => switch (this) {
    entra => S.current.attrPresetEntra,
    google => S.current.attrPresetGoogle,
    keycloak => S.current.attrPresetKeycloak,
    okta => S.current.attrPresetOkta,
    activeDirectory => S.current.attrPresetAd,
    openLdap => S.current.attrPresetOpenLdap,
  };
}

/// Why a mapped row gave no value.
enum AttrTrouble {
  missing,
  binary,
  tooLong,
  wrongType,
  controlChars,
  overBudget,
  notJson,
  subMismatch,
  hostNotListed,
  notImage,
  tooLarge,
  unreachable;

  String get label => switch (this) {
    missing => S.current.attrProblemMissing,
    binary => S.current.attrProblemBinary,
    tooLong => S.current.attrProblemTooLong,
    wrongType => S.current.attrProblemWrongType,
    controlChars => S.current.attrProblemControlChars,
    overBudget => S.current.attrProblemOverBudget,
    notJson => S.current.attrProblemNotJson,
    subMismatch => S.current.attrProblemSubMismatch,
    hostNotListed => S.current.attrProblemHostNotListed,
    notImage => S.current.attrProblemNotImage,
    tooLarge => S.current.attrProblemTooLarge,
    unreachable => S.current.attrProblemUnreachable,
  };
}
