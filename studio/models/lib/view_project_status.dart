enum ViewProjectStatus {
  neverPublished,
  published,
  draftChanged,

  /// Published once, then taken back: no viewer opens it.
  withdrawn,
}
