import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../buttons/log_in_button.dart';
import '../buttons/sso_button.dart';
import '../inputs/boxed_form_field.dart';
import '../models/value_changed.dart';
import '../theme/extensions/colors.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// What the viewer's log-in shows.
final class ViewerLogInVm {
  const ViewerLogInVm({
    required this.onLogIn,
    this.busy = false,
    this.error,
    this.methods = const [],
    this.onMethod,
  });

  /// A log-in is in flight.
  final bool busy;

  /// Why the last log-in did not go through, as text; null: nothing to say.
  final String? error;

  /// Log in as the user with the password.
  final LogInAsked onLogIn;

  /// The company sign-ins that can come back to this page (ADR 0078);
  /// none: a password only.
  final List<SsoButtonVm> methods;

  /// Sign in with the method of this id.
  final ValueChanged<String>? onMethod;
}

/// The log-in of the viewer of published views (ADR 0057): a user and a
/// password of the gateway, nothing of Studio. The address is the page's
/// own, so the form asks for none.
class ViewerLogInPage extends StatefulWidget {
  const ViewerLogInPage({required this.vm, super.key});

  final ViewerLogInVm vm;

  @override
  State<ViewerLogInPage> createState() => _ViewerLogInPageState();
}

class _ViewerLogInPageState extends State<ViewerLogInPage> {
  var _user = '';
  var _password = '';

  void _logIn() {
    if (_user.isNotEmpty && _password.isNotEmpty && !widget.vm.busy) {
      widget.vm.onLogIn(_user, _password);
    }
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final vm = widget.vm;
    return Scaffold(
      backgroundColor: c.ground0,
      body: Center(
        child: SingleChildScrollView(
          padding: Insets.lg,
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: AppSizes.viewerLogIn),
            child: AutofillGroup(
              child: Column(
                mainAxisSize: .min,
                crossAxisAlignment: .stretch,
                spacing: 16,
                children: [
                  if (vm.methods.isNotEmpty) ...[
                    for (final m in vm.methods)
                      SsoButton(
                        key: ValueKey('viewer-method-${m.id}'),
                        vm: m,
                        onPressed: switch (vm.onMethod) {
                          final go? when !vm.busy => () => go(m.id),
                          _ => null,
                        },
                      ),
                    Text(
                      S.current.signInOrPassword,
                      textAlign: .center,
                      style: boardText(size: FontSizes.sm, color: c.text3),
                    ),
                  ],
                  // The same boxed fields as Studio's own log-in: one
                  // height for both.
                  BoxedFormField(
                    key: const ValueKey('viewer-user'),
                    vm: FieldVm(
                      value: _user,
                      enabled: !vm.busy,
                      onChanged: (v) => setState(() => _user = v ?? ''),
                    ),
                    label: S.current.user,
                    autofillHints: const [AutofillHints.username],
                    textInputAction: .next,
                  ),
                  BoxedFormField(
                    key: const ValueKey('viewer-password'),
                    vm: FieldVm(
                      value: _password,
                      enabled: !vm.busy,
                      onChanged: (v) => setState(() => _password = v ?? ''),
                    ),
                    label: S.current.password,
                    obscure: true,
                    alert: vm.error != null,
                    keyboardType: .visiblePassword,
                    autofillHints: const [AutofillHints.password],
                    textInputAction: .done,
                    onSubmitted: (_) => _logIn(),
                  ),
                  if (vm.error case final text?)
                    Text(
                      text,
                      key: const ValueKey('viewer-error'),
                      style: boardText(size: FontSizes.sm, color: c.bad),
                    ),
                  LogInButton(
                    busy: vm.busy,
                    onPressed: _user.isEmpty || _password.isEmpty
                        ? null
                        : _logIn,
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// What the viewer shows when Studio does not serve the project to this
/// session: one text for every reason.
class ViewerNotAvailable extends StatelessWidget {
  const ViewerNotAvailable({super.key});

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Scaffold(
      backgroundColor: c.ground0,
      body: Center(
        child: Padding(
          padding: Insets.lg,
          child: Text(
            S.current.viewerNotAvailable,
            textAlign: .center,
            style: boardText(size: FontSizes.md, color: c.text2),
          ),
        ),
      ),
    );
  }
}

/// What the viewer shows when the session Studio opened the page with has
/// ended (ADR 0078): Studio opens it again, or the person logs in here.
class ViewerSessionEnded extends StatelessWidget {
  const ViewerSessionEnded({required this.onLogIn, super.key});

  final VoidCallback onLogIn;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Scaffold(
      backgroundColor: c.ground0,
      body: Center(
        child: SingleChildScrollView(
          padding: Insets.lg,
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: AppSizes.viewerLogIn),
            child: Column(
              mainAxisSize: .min,
              crossAxisAlignment: .stretch,
              spacing: AppSpacing.lg,
              children: [
                Text(
                  S.current.viewerSessionEnded,
                  textAlign: .center,
                  style: boardText(color: c.text1),
                ),
                Text(
                  S.current.viewerSessionEndedNote,
                  textAlign: .center,
                  style: boardText(color: c.text2),
                ),
                LogInButton(onPressed: onLogIn),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
