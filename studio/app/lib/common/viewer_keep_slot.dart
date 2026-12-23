/// What the viewer's tab keeps over a reload or a redirect, each under its
/// own [key] of the tab's storage.
enum ViewerKeepSlot {
  /// The session.
  session('wyrm.viewer.session'),

  /// A company sign-in that left the page.
  signIn('wyrm.viewer.sign-in');

  const ViewerKeepSlot(this.key);

  final String key;
}
