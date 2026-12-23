import 'call_verb.dart';

/// A step Studio takes itself, with no call of the broker by a wire name
/// behind it: a log-in and the read of the account over the gateway, the
/// device keys, a probe of an address range (#142). An error about one
/// says it in Studio's words, never as *key › call*.
enum StudioDeed {
  logIn(CallVerb.logIn),
  readMe(CallVerb.read),
  readDevices(CallVerb.run),
  signOut(CallVerb.run),
  enableDevice(CallVerb.run),
  probeRange(CallVerb.run),

  /// Registers this Studio as a viewer server of the gateway (ADR 0078),
  /// or changes that record.
  registerViewer(CallVerb.run),
  changeViewer(CallVerb.run),

  /// *Open in browser* on a published view (ADR 0057).
  openInBrowser(CallVerb.run),

  /// *+ HTML file…* of the views builder (ADR 0058).
  importPage(CallVerb.run);

  const StudioDeed(this.verb);

  /// What it does, for the title's words.
  final CallVerb verb;
}
