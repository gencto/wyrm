/// What is wrong with this Studio's record at the gateway (ADR 0078).
enum ViewerRecordProblem {
  /// The gateway has the record no more, or another admin disabled it.
  refused,

  /// The gateway no longer vouches for one of its names, so it renews no
  /// certificate.
  nameRefused,

  /// The certificate came to its end and was not renewed.
  expired,

  /// This computer has none of the record's addresses any more.
  address,

  /// The views are served on another port than the record names.
  port,
}
