import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';

import '../indicators/app_icon.dart';
import '../indicators/device_os.dart';
import '../models/tone.dart';
import 'error_dialog.dart';
import 'error_hint_words.dart';

// The words of an error (docs/design/specs/errors.md §1, §3, §7): one
// failure as typed values ([ErrorSaid]) and everything said of it — its
// title, its line, its dialog, its toast, its Problems card, the text of
// *Copy details* — in the language on screen when it is drawn.

/// What kind of failure it is: the kind picks the tone, the "what you can
/// do" lines and the main button.
enum ErrorKindTag {
  rights,
  reach,
  input,
  busy,
  gone,
  broker,
  studio;

  /// The tone of a kind (errors.md §1).
  Tone get tone => switch (this) {
    rights || reach => Tone.warn,
    input => Tone.ember,
    busy || gone => Tone.neutral,
    broker || studio => Tone.bad,
  };

  /// The chip of a failure that has no status: its kind, in a word.
  String get chip => switch (this) {
    rights => S.current.errKindRights,
    reach => S.current.errKindReach,
    input => S.current.errKindInput,
    busy => S.current.errKindBusy,
    gone => S.current.errKindGone,
    broker => S.current.errKindBroker,
    studio => S.current.errKindStudio,
  };
}

/// What the failed call does, for the title's words.
enum ErrorVerb {
  deploy,
  install,
  write,
  read,
  list,
  remove,
  save,
  start,
  stop,
  open,
  logIn,
  run,
}

/// The call an error is about: a call of the broker by its wire name
/// ([ErrorCallWire]: *key › call*), or a step of Studio's own
/// ([ErrorCallDeedVm]: said in Studio's words, never as a call), and what
/// it does.
sealed class ErrorCallVm extends Equatable {
  /// A call by its wire [name] (data).
  const factory ErrorCallVm(String name, {ErrorVerb verb}) = ErrorCallWire;

  /// A step of Studio's own.
  const factory ErrorCallVm.deed(ErrorDeed deed, {ErrorVerb verb}) =
      ErrorCallDeedVm;

  const ErrorCallVm._(this.verb);

  final ErrorVerb verb;

  /// The wire name *key › call* writes; null for a deed.
  String? get wire => switch (this) {
    ErrorCallWire(:final name) => name,
    ErrorCallDeedVm() => null,
  };

  /// How a title says it: a call by its name, a deed in its words.
  String get said => switch (this) {
    ErrorCallWire(:final name) => name,
    ErrorCallDeedVm(:final deed) => deed.label,
  };
}

final class ErrorCallWire extends ErrorCallVm {
  const ErrorCallWire(this.name, {ErrorVerb verb = ErrorVerb.run})
    : super._(verb);

  final String name;

  @override
  List<Object?> get props => [name, verb];
}

final class ErrorCallDeedVm extends ErrorCallVm {
  const ErrorCallDeedVm(this.deed, {ErrorVerb verb = ErrorVerb.run})
    : super._(verb);

  final ErrorDeed deed;

  @override
  List<Object?> get props => [deed, verb];
}

/// A step Studio takes itself, as an error's title says it.
enum ErrorDeed {
  logIn,
  readMe,
  readDevices,
  signOut,
  enableDevice,
  probeRange,
  registerViewer,
  changeViewer,
  openInBrowser,
  importPage;

  String get label => switch (this) {
    logIn => S.current.errDeedLogIn,
    readMe => S.current.errDeedReadMe,
    readDevices => S.current.errDeedReadDevices,
    signOut => S.current.errDeedSignOut,
    enableDevice => S.current.errDeedEnableDevice,
    probeRange => S.current.errDeedProbeRange,
    registerViewer => S.current.errDeedRegisterViewer,
    changeViewer => S.current.errDeedChangeViewer,
    openInBrowser => S.current.errDeedOpenInBrowser,
    importPage => S.current.errDeedImportPage,
  };
}

/// What the call was about: a thing Studio names itself, a name that came
/// as data, or nothing known.
sealed class ErrorThingVm extends Equatable {
  const ErrorThingVm();

  /// A name as it came: of a node, a flow, a package, a site.
  const factory ErrorThingVm.named(String name) = ErrorThingNamed;

  /// One of Studio's own nouns; [name] is the device's id for a device.
  const factory ErrorThingVm.own(ErrorNoun noun, [String name]) = ErrorThingOwn;

  /// Nothing is known of it: `this`.
  const factory ErrorThingVm.unnamed() = ErrorThingUnnamed;

  String get text;
}

final class ErrorThingNamed extends ErrorThingVm {
  const ErrorThingNamed(this.name);

  final String name;

  @override
  String get text => name;

  @override
  List<Object?> get props => [name];
}

/// The things an error can be about that Studio names itself.
enum ErrorNoun { assistant, profile, device, biometrics }

final class ErrorThingOwn extends ErrorThingVm {
  const ErrorThingOwn(this.noun, [this.name = '']);

  final ErrorNoun noun;
  final String name;

  @override
  String get text => switch (noun) {
    ErrorNoun.assistant => S.current.errThingAssistant,
    ErrorNoun.profile => S.current.errThingProfile,
    ErrorNoun.device => S.current.errThingDevice(name),
    ErrorNoun.biometrics => S.current.unlockNameBiometric,
  };

  @override
  List<Object?> get props => [noun, name];
}

final class ErrorThingUnnamed extends ErrorThingVm {
  const ErrorThingUnnamed();

  @override
  String get text => S.current.errThingThis;

  @override
  List<Object?> get props => const [];
}

/// A fault of Studio itself: what was thrown and where.
final class ErrorReportVm extends Equatable {
  const ErrorReportVm({
    required this.type,
    required this.line,
    this.where = '',
    this.screen,
    this.stack = '',
    this.uncaught = false,
  });

  final String type;
  final String line;
  final String where;
  final String? screen;
  final String stack;

  /// It came from outside any action: a fault in the background, or a
  /// panel ([screen]) that could not be drawn.
  final bool uncaught;

  @override
  List<Object?> get props => [type, line, where, screen, stack, uncaught];
}

/// Studio's version and the system it runs on: `1.0 (macOS 15.1)`.
final class StudioAbout extends Equatable {
  const StudioAbout({required this.version, required this.os, this.osVersion});

  final String version;
  final DeviceOs os;

  /// `15.1`; null when the system gives none.
  final String? osVersion;

  String get text => S.current.studioAbout(
    version,
    osVersion == null ? os.system : '${os.system} $osVersion',
  );

  @override
  List<Object?> get props => [version, os, osVersion];
}

/// Who is logged in where, and which Studio this is: for Details and
/// *Copy details*.
final class ErrorContext extends Equatable {
  const ErrorContext({this.user, this.role, this.gateway, this.about});

  final String? user;
  final String? role;

  /// The gateway's URL, without `user:password@`.
  final String? gateway;
  final StudioAbout? about;

  @override
  List<Object?> get props => [user, role, gateway, about];
}

/// What the main button of an error dialog does (decided in `business`).
enum ErrorButton { ok, retry, form, refresh, log }

/// Which title a failure has (decided in `business`); the words are here.
enum ErrorTitleTag {
  foreign,
  startFault,
  stream,
  readFailed,
  history,
  deviceOff,
  uncaughtBackground,
  uncaughtPanel,
  studioStep,
  plain,
  studioCould,
  notConnected,
  reachThing,
  reachWho,
  reachNoSite,
  rights,
  inputValue,
  input,
  busy,
  unsupported,
  gone,
  broker,
}

/// Who is said to have spoken (decided in `business`).
enum ErrorVoiceTag { studio, noAnswer, broker }

/// What the words of a failure are (decided in `business`): the broker's,
/// another package's detail, Studio's hint, the sentence of a fault; with
/// none, a site that did not answer, a status alone, or nothing.
enum ErrorSayingTag {
  broker,
  foreign,
  hint,
  fault,
  silentReach,
  silentStatus,
  nothing,
}

/// One line under *What you can do* (decided in `business`).
enum ErrorAdviceTag {
  rights,
  rightsRole,
  reachLogin,
  reach,
  inputField,
  input,
  busyAuto,
  busy,
  unsupported,
  gone,
  brokerSaid,
  brokerLog,
  studio,
  report,
}

/// The second button of an error dialog (decided in `business`).
enum ErrorSecondaryTag { none, seeAccess, close }

/// What the chip of a failure shows (decided in `business`).
enum ErrorChipTag { status, kind, studio }

/// The words of a failure another package raised in its own words: shown
/// as they came.
final class ErrorForeignVm extends Equatable {
  const ErrorForeignVm(this.title, [this.detail = '']);

  final String title;
  final String detail;

  @override
  List<Object?> get props => [title, detail];
}

/// One failure, as typed values: what is known of it, none of it worded.
/// The getters word it in the language on screen.
final class ErrorSaid extends Equatable {
  const ErrorSaid({
    required this.id,
    required this.kind,
    required this.icon,
    required this.thing,
    required this.titleKind,
    required this.saying,
    required this.chipKind,
    this.voice = ErrorVoiceTag.broker,
    this.foreign,
    this.message = '',
    this.hint,
    this.status,
    this.statusLine,
    this.key,
    this.call,
    this.site,
    this.unreached,
    this.at,
    this.quiet = false,
    this.write = false,
    this.writeNote = false,
    this.offersRetry = false,
    this.detailsOpen = false,
    this.field,
    this.report,
    this.shown = false,
    this.stream,
  });

  final int id;
  final ErrorKindTag kind;
  final AppIcon icon;
  final ErrorThingVm thing;

  /// Which title it has.
  final ErrorTitleTag titleKind;

  /// What its words are.
  final ErrorSayingTag saying;

  /// What its chip shows.
  final ErrorChipTag chipKind;

  /// Who is said to have spoken.
  final ErrorVoiceTag voice;

  /// Another package's own words; null for a failure Studio words.
  final ErrorForeignVm? foreign;

  /// The broker's words, as they came; empty when it sent none.
  final String message;

  /// What Studio says where there are no words of the broker's.
  final ErrorHintVm? hint;

  /// The status of the refusal by name (`timeout`); null for Studio's own
  /// faults and an answer that says no.
  final String? status;

  /// The status with its code: `permission_denied (0x21)`.
  final String? statusLine;

  /// The full key the call was made on.
  final String? key;
  final ErrorCallVm? call;
  final String? site;

  /// Who did not answer: the site, or the link below it.
  final String? unreached;

  /// When it failed, local time.
  final DateTime? at;
  final bool quiet;

  /// The call changes something.
  final bool write;

  /// Its dialog says that the write may have been applied.
  final bool writeNote;

  /// Its toast and its Problems card offer *Try again*.
  final bool offersRetry;

  /// Its dialog opens with Details shown.
  final bool detailsOpen;

  /// The parameter an `invalid_parameter` names.
  final String? field;
  final ErrorReportVm? report;

  /// Opened as a dialog (the drawer says so).
  final bool shown;

  /// A live stream of this site went down.
  final String? stream;

  /// `wy/plant/dataflows/pump-control › deploy`, or the part there is.
  String get where => [
    if (key case final k? when k.isNotEmpty) k,
    if (call?.wire case final c? when c.isNotEmpty) c,
  ].join(' › ');

  ErrorVerb get _verb => call?.verb ?? ErrorVerb.run;

  /// `deploy pump-control`: after `You can’t` and `Studio could not`.
  String get _toDo {
    final s = S.current;
    final t = thing.text;
    return switch (_verb) {
      ErrorVerb.deploy => s.errDoDeploy(t),
      ErrorVerb.install => s.errDoInstall(t),
      ErrorVerb.write => s.errDoWrite(t),
      ErrorVerb.read => s.errDoRead(t),
      ErrorVerb.list => s.errDoList(t),
      ErrorVerb.remove => s.errDoRemove(t),
      ErrorVerb.save => s.errDoSave(t),
      ErrorVerb.start => s.errDoStart(t),
      ErrorVerb.stop => s.errDoStop(t),
      ErrorVerb.open => s.errDoOpen(t),
      ErrorVerb.logIn => s.errDoLogIn(t),
      ErrorVerb.run => switch (call) {
        final ErrorCallWire c => s.errDoRun(c.name, t),
        final ErrorCallDeedVm d => d.deed.label,
        null => s.errDoStep(t),
      },
    };
  }

  /// `Installing modbus 0.4.2`: before `failed on plant`.
  String get _doing {
    final s = S.current;
    final t = thing.text;
    return switch (_verb) {
      ErrorVerb.deploy => s.errDoingDeploy(t),
      ErrorVerb.install => s.errDoingInstall(t),
      ErrorVerb.write => s.errDoingWrite(t),
      ErrorVerb.read => s.errDoingRead(t),
      ErrorVerb.list => s.errDoingList(t),
      ErrorVerb.remove => s.errDoingRemove(t),
      ErrorVerb.save => s.errDoingSave(t),
      ErrorVerb.start => s.errDoingStart(t),
      ErrorVerb.stop => s.errDoingStop(t),
      ErrorVerb.open => s.errDoingOpen(t),
      ErrorVerb.logIn => s.errDoingLogIn(t),
      ErrorVerb.run => switch (call) {
        final ErrorCallDeedVm d => d.deed.label,
        _ => s.errDoingRun(call?.said ?? '', t),
      },
    };
  }

  /// `the install`: before `did not start`.
  String get _noun {
    final s = S.current;
    return switch (_verb) {
      ErrorVerb.deploy => s.errNounDeploy,
      ErrorVerb.install => s.errNounInstall,
      ErrorVerb.write => s.errNounWrite,
      ErrorVerb.read => s.errNounRead,
      ErrorVerb.list => s.errNounList,
      ErrorVerb.remove => s.errNounRemove,
      ErrorVerb.save => s.errNounSave,
      ErrorVerb.start => s.errNounStart,
      ErrorVerb.stop => s.errNounStop,
      ErrorVerb.open => s.errNounOpen,
      ErrorVerb.logIn => s.errNounLogIn,
      ErrorVerb.run => s.errNounRun(call?.said ?? ''),
    };
  }

  /// The title: what did not happen, with its object (errors.md §7).
  /// Never `Error` or `Something went wrong`.
  String get title {
    final s = S.current;
    final t = thing.text;
    return switch (titleKind) {
      ErrorTitleTag.foreign => foreign?.title ?? s.errTitlePlain,
      ErrorTitleTag.startFault => s.fatalTitle,
      ErrorTitleTag.stream => s.errTitleStream(stream ?? t),
      ErrorTitleTag.readFailed => s.errTitleRead(t),
      ErrorTitleTag.history => s.errTitleHistory(t),
      ErrorTitleTag.deviceOff => s.unlockOffToast(t),
      ErrorTitleTag.uncaughtBackground => s.faultUncaught,
      ErrorTitleTag.uncaughtPanel => s.faultProblem(report?.screen ?? t),
      ErrorTitleTag.studioStep => s.errTitleStudio(
        s.errDoStep(call?.said ?? s.errThingThis),
      ),
      ErrorTitleTag.plain => s.errTitlePlain,
      ErrorTitleTag.studioCould => s.errTitleStudio(_toDo),
      ErrorTitleTag.notConnected => s.errTitleNotConnected,
      ErrorTitleTag.reachThing => s.errTitleReach(t),
      ErrorTitleTag.reachWho => s.errTitleReach(unreached ?? t),
      ErrorTitleTag.reachNoSite => s.errTitleReachNoSite,
      ErrorTitleTag.rights => s.errTitleRights(_toDo),
      ErrorTitleTag.inputValue => s.errTitleInputValue,
      ErrorTitleTag.input => s.errTitleInput,
      ErrorTitleTag.busy => s.errTitleBusy(site ?? s.errThingBroker, _noun),
      ErrorTitleTag.unsupported => s.errTitleUnsupported(t, call?.said ?? ''),
      ErrorTitleTag.gone => s.errTitleGone(t),
      ErrorTitleTag.broker => switch (site) {
        final site? => s.errTitleBroker(_doing, site),
        null => s.errTitleBrokerNoSite(_doing),
      },
    };
  }

  /// What was said of it ([saying]): the broker's words as they came,
  /// another package's detail, Studio's sentence for the case, the
  /// sentence of a fault in Studio; empty when nothing was said.
  String get said => switch (saying) {
    ErrorSayingTag.broker => message,
    ErrorSayingTag.foreign => foreign?.detail ?? '',
    ErrorSayingTag.hint => hint?.text ?? '',
    ErrorSayingTag.fault => S.current.errFaultMessage,
    ErrorSayingTag.silentReach ||
    ErrorSayingTag.silentStatus ||
    ErrorSayingTag.nothing => '',
  };

  /// `timeout: the device did not answer.`: the status and what was said
  /// on one line (a toast, a Problems card).
  String get line {
    final s = S.current;
    final message = switch (saying) {
      ErrorSayingTag.silentReach => s.errSilentReach(site ?? ''),
      _ => said,
    };
    return switch (status) {
      final st? when message.isEmpty => st,
      final st? => s.errStatusLine(st, message),
      null => message,
    };
  }

  String _as(String user, String? role) =>
      role == null || role.isEmpty ? user : S.current.errUserRole(user, role);

  /// It as the dialog draws it, for who is logged in where ([ctx]), with
  /// what its main button does ([button]), its second one ([secondary]),
  /// the lines under *What you can do* ([advice]) and the seconds it
  /// counts down before it tries again by itself ([countdown]; null when
  /// it does not).
  ErrorDialogVm dialog(
    ErrorContext ctx, {
    required ErrorButton button,
    required ErrorSecondaryTag secondary,
    required List<ErrorAdviceTag> advice,
    int? countdown,
  }) {
    final s = S.current;
    final r = report;
    return ErrorDialogVm(
      tone: kind.tone,
      icon: icon,
      title: title,
      where: where,
      saidLabel: switch (voice) {
        ErrorVoiceTag.studio => s.errSaidStudio,
        ErrorVoiceTag.noAnswer => s.errSaidNoAnswer,
        ErrorVoiceTag.broker => s.errSaidBroker,
      },
      said: switch (saying) {
        ErrorSayingTag.silentReach => s.errSilentReach(site ?? ''),
        ErrorSayingTag.silentStatus => s.errSilentStatus(status ?? ''),
        ErrorSayingTag.nothing => s.errFaultMessage,
        ErrorSayingTag.broker ||
        ErrorSayingTag.foreign ||
        ErrorSayingTag.hint ||
        ErrorSayingTag.fault => said,
      },
      adviceLabel: s.errWhatYouCanDo,
      advice: [for (final a in advice) _advice(a, ctx)],
      note: writeNote ? s.errWriteNote : null,
      detailsLabel: s.errDetails,
      chip: switch (chipKind) {
        ErrorChipTag.status => status ?? '',
        ErrorChipTag.kind => kind.chip,
        ErrorChipTag.studio => s.errChipStudio(r?.type ?? ''),
      },
      details: [
        if (statusLine case final st?) ErrorRowVm(s.errRowStatus, st),
        if (r != null) ...[
          ErrorRowVm(s.errRowError, r.line),
          if (r.where.isNotEmpty) ErrorRowVm(s.errRowIn, r.where),
          if (r.screen case final sc?) ErrorRowVm(s.errRowScreen, sc),
        ] else ...[
          if (call?.wire case final c? when c.isNotEmpty)
            ErrorRowVm(s.errRowCall, key == null ? c : s.errCallOn(c, key!)),
          if (site case final site?) ErrorRowVm(s.errRowSite, site),
          if (ctx.user case final user? when user.isNotEmpty)
            ErrorRowVm(s.errRowAs, _as(user, ctx.role)),
          if (ctx.gateway case final g? when g.isNotEmpty)
            ErrorRowVm(s.errRowGateway, g),
        ],
        if (ctx.about case final about? when r != null)
          ErrorRowVm(s.errRowStudio, about.text),
        if (at case final t?)
          ErrorRowVm(
            s.errRowTime,
            s.errTimeLocal(Formats.dateTimeSeconds(t)),
          ),
        if (r != null) ErrorRowVm(s.errRowReport, s.errReportNote),
      ],
      detailsOpen: detailsOpen,
      copy: r != null ? s.errCopyReport : s.errCopyDetails,
      secondary: switch (secondary) {
        ErrorSecondaryTag.seeAccess => s.errSeeAccess,
        ErrorSecondaryTag.close => s.closeLabel,
        ErrorSecondaryTag.none => null,
      },
      primary: switch (button) {
        ErrorButton.ok => s.ok,
        ErrorButton.retry => s.errTryAgain,
        ErrorButton.form => s.errBackToForm,
        ErrorButton.refresh => s.errRefresh,
        ErrorButton.log => s.errOpenLog,
      },
      countdown: countdown,
      close: s.closeLabel,
    );
  }

  /// One line under *What you can do*, in words.
  String _advice(ErrorAdviceTag a, ErrorContext ctx) {
    final s = S.current;
    return switch (a) {
      ErrorAdviceTag.rights => s.errAdviceRights,
      ErrorAdviceTag.rightsRole => s.errAdviceRightsRole(
        ctx.role ?? '',
        site ?? '',
      ),
      ErrorAdviceTag.reachLogin => s.errAdviceReachLogin,
      ErrorAdviceTag.reach => s.errAdviceReach,
      ErrorAdviceTag.inputField => s.errAdviceInputField(field ?? ''),
      ErrorAdviceTag.input => s.errAdviceInput,
      ErrorAdviceTag.busyAuto => s.errAdviceBusyAuto,
      ErrorAdviceTag.busy => s.errAdviceBusy,
      ErrorAdviceTag.unsupported => s.errAdviceUnsupported,
      ErrorAdviceTag.gone => s.errAdviceGone,
      ErrorAdviceTag.brokerSaid => s.errAdviceBrokerSaid,
      ErrorAdviceTag.brokerLog => s.errAdviceBroker(switch (at) {
        final t? => Formats.clock(t),
        null => '',
      }),
      ErrorAdviceTag.studio => s.errAdviceStudio,
      ErrorAdviceTag.report => s.errAdviceReport,
    };
  }

  /// The line of its toast: [line]; for a stream that is down what was
  /// said and that Studio reopens it.
  String get toastLine {
    if (stream == null) {
      return line;
    }
    final words = said;
    return [if (words.isNotEmpty) words, S.current.toastStream].join(' ');
  }

  /// `11:52:06`: when it failed; empty when that is not known.
  String get time => switch (at) {
    final t? => Formats.clockSeconds(t),
    null => '',
  };

  /// The plain text of *Copy details* (errors.md §3): title, key › call,
  /// status (code), what was said, site, user (role), gateway URL, time,
  /// Studio's version and system, each under the label its Details row
  /// has. An error holds no value and no argument, so none can be copied;
  /// what was said goes through [redact] (the caller's: what looks like a
  /// secret is masked). With [report], the stack trace is added (*Copy
  /// report*).
  String details(
    ErrorContext ctx, {
    required String Function(String text) redact,
    bool report = false,
  }) {
    final s = S.current;
    final r = this.report;
    final words = said;
    final lines = <String>[
      title,
      if (where.isNotEmpty) where,
      if (statusLine case final st?) s.errCopyLine(s.errRowStatus, st),
      if (words.isNotEmpty) s.errCopyLine(s.errRowMessage, redact(words)),
      if (site case final site?) s.errCopyLine(s.errRowSite, site),
      if (ctx.user case final u? when u.isNotEmpty)
        s.errCopyLine(s.errRowAs, _as(u, ctx.role)),
      if (ctx.gateway case final g? when g.isNotEmpty)
        s.errCopyLine(s.errRowGateway, g),
      if (at case final t?)
        s.errCopyLine(
          s.errRowTime,
          s.errTimeLocal(Formats.dateTimeSeconds(t)),
        ),
      if (ctx.about case final about?)
        s.errCopyLine(s.errRowStudio, about.text),
      if (r != null) ...[
        s.errCopyLine(s.errRowError, r.line),
        if (r.where.isNotEmpty) s.errCopyLine(s.errRowIn, r.where),
        if (r.screen case final sc?) s.errCopyLine(s.errRowScreen, sc),
      ],
      if (report && r != null && r.stack.isNotEmpty) ...[
        '',
        r.stack.trimRight(),
      ],
    ];
    return lines.join('\n');
  }

  @override
  List<Object?> get props => [
    id,
    kind,
    icon,
    thing,
    titleKind,
    saying,
    chipKind,
    voice,
    foreign,
    message,
    hint,
    status,
    statusLine,
    key,
    call,
    site,
    unreached,
    at,
    quiet,
    write,
    writeNote,
    offersRetry,
    detailsOpen,
    field,
    report,
    shown,
    stream,
  ];
}
