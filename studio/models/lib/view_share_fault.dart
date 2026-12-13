/// Why Studio does not share its published views though *Share views* is
/// on (ADR 0057).
enum ViewShareFault {
  /// Another program listens on the port.
  portBusy,

  /// This build of Studio has no viewer packed.
  noViewer,

  /// The server did not start for another reason.
  failed,
}
