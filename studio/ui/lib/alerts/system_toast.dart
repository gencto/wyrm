import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';

/// What System says in a toast, worded in the language on screen.
enum SysToast {
  profilePut,
  profileRemoved,
  commandCopied,
  guideCopied,
  logCopied,
  logSaved,
  logNotSaved,
  caSaved,
  caNotSaved,
  cleared,
  clearedNone,
}

/// Why a file was not written on this computer, in the language on
/// screen.
enum SysWriteFault {
  noRoom,
  noAccess,
  failed;

  String get text => switch (this) {
    noRoom => S.current.sysWriteNoRoom,
    noAccess => S.current.sysWriteNoAccess,
    failed => S.current.sysWriteFailed,
  };
}

/// A toast of System: what it says, about what (a profile, an address, a
/// path), the ids cleared and how many (log lines), and why a file was not
/// written.
final class SysToastVm extends Equatable {
  const SysToastVm(
    this.kind, {
    this.subject = '',
    this.items = const [],
    this.count = 0,
    this.fault,
  });

  final SysToast kind;
  final String subject;
  final List<String> items;
  final int count;
  final SysWriteFault? fault;

  String get title => switch (kind) {
    SysToast.profilePut => S.current.sysProfilePut(subject),
    SysToast.profileRemoved => S.current.sysProfileRemoved(subject),
    SysToast.commandCopied => S.current.sysCommandCopied,
    SysToast.guideCopied => S.current.sysGuideCopied(subject),
    SysToast.logCopied => S.current.sysLogCopied(count),
    SysToast.logSaved => S.current.sysLogSaved(subject),
    SysToast.logNotSaved => S.current.sysLogNotSaved,
    SysToast.caSaved => S.current.sysCaSaved(subject),
    SysToast.caNotSaved => S.current.sysCaNotSaved,
    SysToast.cleared => S.current.sysCleared(items.join(', ')),
    SysToast.clearedNone => S.current.sysClearedNone,
  };

  /// The line under the title: why a file was not saved.
  String get line => switch (kind) {
    SysToast.logNotSaved || SysToast.caNotSaved => fault?.text ?? '',
    SysToast.profilePut ||
    SysToast.profileRemoved ||
    SysToast.commandCopied ||
    SysToast.guideCopied ||
    SysToast.logCopied ||
    SysToast.logSaved ||
    SysToast.caSaved ||
    SysToast.cleared ||
    SysToast.clearedNone => '',
  };

  @override
  List<Object?> get props => [kind, subject, items, count, fault];
}
