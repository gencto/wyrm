/// A notice whose words `ui` says (studio-rules §5): what was copied, what
/// was saved.
enum NoticeKind {
  keyCopied,
  keysCopied,
  valueCopied,

  /// *Copy details* of an error.
  detailsCopied,

  /// *Copy report* of a fault in Studio.
  reportCopied,

  /// The assistant's draft (the drawer's second tile while a plan waits).
  draftCopied,

  /// A task's plan was saved as a file (`StudioNotice.path`), without the
  /// arguments in `StudioNotice.leftOut`.
  planSaved,

  /// A flow the assistant proposed was not opened: the flow changed since
  /// (`StudioNotice.path`: its id), and the editor shows the deployed one.
  proposalOutdated,

  /// The answer of a node's action was saved as a file
  /// (`StudioNotice.path`).
  answerSaved,

  /// It could not be written (`StudioNotice.fault` says why).
  answerNotSaved,

  /// The gateway says the session's rights changed (ADR 0062): the rail
  /// and the screens follow them.
  rightsChanged,
}
