// GENERATED CODE - DO NOT MODIFY BY HAND
import 'package:flutter/material.dart';
import 'package:intl/intl.dart';

import 'intl/messages_all.dart';

// **************************************************************************
// Generator: Flutter Intl IDE plugin
// Made by Localizely
// **************************************************************************

// ignore_for_file: non_constant_identifier_names, lines_longer_than_80_chars
// ignore_for_file: join_return_with_assignment, prefer_final_in_for_each
// ignore_for_file: avoid_redundant_argument_values, avoid_escaping_inner_quotes

class S {
  S();

  static S? _current;

  static S get current {
    assert(
      _current != null,
      'No instance of S was loaded. Try to initialize the S delegate before accessing S.current.',
    );
    return _current!;
  }

  static const AppLocalizationDelegate delegate = AppLocalizationDelegate();

  static Future<S> load(Locale locale) {
    final name = (locale.countryCode?.isEmpty ?? false)
        ? locale.languageCode
        : locale.toString();
    final localeName = Intl.canonicalizedLocale(name);
    return initializeMessages(localeName).then((_) {
      Intl.defaultLocale = localeName;
      final instance = S();
      S._current = instance;

      return instance;
    });
  }

  static S of(BuildContext context) {
    final instance = S.maybeOf(context);
    assert(
      instance != null,
      'No instance of S present in the widget tree. Did you add S.delegate in localizationsDelegates?',
    );
    return instance!;
  }

  static S? maybeOf(BuildContext context) {
    return Localizations.of<S>(context, S);
  }

  /// `en`
  String get _locale {
    return Intl.message('en', name: '_locale', desc: '', args: []);
  }

  /// `WYRM Studio`
  String get appTitle {
    return Intl.message('WYRM Studio', name: 'appTitle', desc: '', args: []);
  }

  /// `OK`
  String get ok {
    return Intl.message('OK', name: 'ok', desc: '', args: []);
  }

  /// `Cancel`
  String get cancel {
    return Intl.message('Cancel', name: 'cancel', desc: '', args: []);
  }

  /// `Log in`
  String get logIn {
    return Intl.message('Log in', name: 'logIn', desc: '', args: []);
  }

  /// `Sign in to a WYRM gateway.`
  String get logInSubtitle {
    return Intl.message(
      'Sign in to a WYRM gateway.',
      name: 'logInSubtitle',
      desc: '',
      args: [],
    );
  }

  /// `Password`
  String get password {
    return Intl.message('Password', name: 'password', desc: '', args: []);
  }

  /// `Dark theme`
  String get darkTheme {
    return Intl.message('Dark theme', name: 'darkTheme', desc: '', args: []);
  }

  /// `Light theme`
  String get lightTheme {
    return Intl.message('Light theme', name: 'lightTheme', desc: '', args: []);
  }

  /// `Couldn't connect to internet.`
  String get couldNotConnectToInternet {
    return Intl.message(
      'Couldn\'t connect to internet.',
      name: 'couldNotConnectToInternet',
      desc: '',
      args: [],
    );
  }

  /// `Please check your network settings.`
  String get pleaseCheckYourNetworkSettings {
    return Intl.message(
      'Please check your network settings.',
      name: 'pleaseCheckYourNetworkSettings',
      desc: '',
      args: [],
    );
  }

  /// `Required field`
  String get requiredField {
    return Intl.message(
      'Required field',
      name: 'requiredField',
      desc: '',
      args: [],
    );
  }

  /// `Log out`
  String get logOut {
    return Intl.message('Log out', name: 'logOut', desc: '', args: []);
  }

  /// `Session expired`
  String get sessionExpired {
    return Intl.message(
      'Session expired',
      name: 'sessionExpired',
      desc: '',
      args: [],
    );
  }

  /// `Please log in again.`
  String get pleaseLogInAgain {
    return Intl.message(
      'Please log in again.',
      name: 'pleaseLogInAgain',
      desc: '',
      args: [],
    );
  }

  /// `Connection problem`
  String get networkError {
    return Intl.message(
      'Connection problem',
      name: 'networkError',
      desc: '',
      args: [],
    );
  }

  /// `Check your connection and try again.`
  String get checkYourConnection {
    return Intl.message(
      'Check your connection and try again.',
      name: 'checkYourConnection',
      desc: '',
      args: [],
    );
  }

  /// `Gateway URL`
  String get gatewayUrl {
    return Intl.message('Gateway URL', name: 'gatewayUrl', desc: '', args: []);
  }

  /// `http://host:8445, or several separated by commas`
  String get gatewayUrlHint {
    return Intl.message(
      'http://host:8445, or several separated by commas',
      name: 'gatewayUrlHint',
      desc: '',
      args: [],
    );
  }

  /// `User`
  String get user {
    return Intl.message('User', name: 'user', desc: '', args: []);
  }

  /// `Enter the user and the password in their own fields, not in the address.`
  String get gatewayHasCredentials {
    return Intl.message(
      'Enter the user and the password in their own fields, not in the address.',
      name: 'gatewayHasCredentials',
      desc: '',
      args: [],
    );
  }

  /// `Not a gateway URL (http:// or https:// and a host)`
  String get invalidGatewayUrl {
    return Intl.message(
      'Not a gateway URL (http:// or https:// and a host)',
      name: 'invalidGatewayUrl',
      desc: '',
      args: [],
    );
  }

  /// `Cannot reach the gateway`
  String get cannotReachGateway {
    return Intl.message(
      'Cannot reach the gateway',
      name: 'cannotReachGateway',
      desc: '',
      args: [],
    );
  }

  /// `Explorer`
  String get wsExplorer {
    return Intl.message('Explorer', name: 'wsExplorer', desc: '', args: []);
  }

  /// `Links`
  String get wsLinks {
    return Intl.message('Links', name: 'wsLinks', desc: '', args: []);
  }

  /// `Flows`
  String get wsFlows {
    return Intl.message('Flows', name: 'wsFlows', desc: '', args: []);
  }

  /// `Views`
  String get wsViews {
    return Intl.message('Views', name: 'wsViews', desc: '', args: []);
  }

  /// `History`
  String get wsHistory {
    return Intl.message('History', name: 'wsHistory', desc: '', args: []);
  }

  /// `Access`
  String get wsAccess {
    return Intl.message('Access', name: 'wsAccess', desc: '', args: []);
  }

  /// `Sites`
  String get wsSites {
    return Intl.message('Sites', name: 'wsSites', desc: '', args: []);
  }

  /// `Assistant`
  String get wsAssistant {
    return Intl.message('Assistant', name: 'wsAssistant', desc: '', args: []);
  }

  /// `System`
  String get wsSystem {
    return Intl.message('System', name: 'wsSystem', desc: '', args: []);
  }

  /// `More`
  String get more {
    return Intl.message('More', name: 'more', desc: '', args: []);
  }

  /// `Go to a node, action or link`
  String get searchHint {
    return Intl.message(
      'Go to a node, action or link',
      name: 'searchHint',
      desc: '',
      args: [],
    );
  }

  /// `Review and apply`
  String get reviewAndApply {
    return Intl.message(
      'Review and apply',
      name: 'reviewAndApply',
      desc: '',
      args: [],
    );
  }

  /// `Review`
  String get review {
    return Intl.message('Review', name: 'review', desc: '', args: []);
  }

  /// `The gateway connection is lost. Reconnecting; values on screen are the last ones received.`
  String get offline {
    return Intl.message(
      'The gateway connection is lost. Reconnecting; values on screen are the last ones received.',
      name: 'offline',
      desc: '',
      args: [],
    );
  }

  /// `this broker`
  String get thisBroker {
    return Intl.message('this broker', name: 'thisBroker', desc: '', args: []);
  }

  /// `via {site}`
  String viaSite(Object site) {
    return Intl.message('via $site', name: 'viaSite', desc: '', args: [site]);
  }

  /// `upstream`
  String get upstream {
    return Intl.message('upstream', name: 'upstream', desc: '', args: []);
  }

  /// `Go to {key}`
  String goTo(Object key) {
    return Intl.message('Go to $key', name: 'goTo', desc: '', args: [key]);
  }

  /// `{count, plural, =0{No staged changes} =1{1 staged change} other{{count} staged changes}}`
  String stagedChanges(num count) {
    return Intl.plural(
      count,
      zero: 'No staged changes',
      one: '1 staged change',
      other: '$count staged changes',
      name: 'stagedChanges',
      desc: '',
      args: [count],
    );
  }

  /// `Nothing is written until you apply. Each change runs with your own rights.`
  String get stagedNote {
    return Intl.message(
      'Nothing is written until you apply. Each change runs with your own rights.',
      name: 'stagedNote',
      desc: '',
      args: [],
    );
  }

  /// `Apply`
  String get apply {
    return Intl.message('Apply', name: 'apply', desc: '', args: []);
  }

  /// `Discard`
  String get discard {
    return Intl.message('Discard', name: 'discard', desc: '', args: []);
  }

  /// `Nothing staged. Edit a value or a parameter to stage it.`
  String get nothingStaged {
    return Intl.message(
      'Nothing staged. Edit a value or a parameter to stage it.',
      name: 'nothingStaged',
      desc: '',
      args: [],
    );
  }

  /// `The broker refused a change; the ones after it were not applied.`
  String get brokerRefused {
    return Intl.message(
      'The broker refused a change; the ones after it were not applied.',
      name: 'brokerRefused',
      desc: '',
      args: [],
    );
  }

  /// `{action} did not succeed; the changes after it were not applied.`
  String actionDeclined(String action) {
    return Intl.message(
      '$action did not succeed; the changes after it were not applied.',
      name: 'actionDeclined',
      desc: '',
      args: [action],
    );
  }

  /// `{action} answered`
  String actionAnswered(String action) {
    return Intl.message(
      '$action answered',
      name: 'actionAnswered',
      desc: '',
      args: [action],
    );
  }

  /// `Show`
  String get showAnswer {
    return Intl.message('Show', name: 'showAnswer', desc: '', args: []);
  }

  /// `Needs {level} · you have it`
  String needsLevelYouHaveIt(Object level) {
    return Intl.message(
      'Needs $level · you have it',
      name: 'needsLevelYouHaveIt',
      desc: '',
      args: [level],
    );
  }

  /// `Needs {level} · you have {have}`
  String needsLevelYouHave(Object level, Object have) {
    return Intl.message(
      'Needs $level · you have $have',
      name: 'needsLevelYouHave',
      desc: '',
      args: [level, have],
    );
  }

  /// `Design gallery`
  String get designGallery {
    return Intl.message(
      'Design gallery',
      name: 'designGallery',
      desc: '',
      args: [],
    );
  }

  /// `Comes with wyrmd`
  String get actComesWithWyrmd {
    return Intl.message(
      'Comes with wyrmd',
      name: 'actComesWithWyrmd',
      desc: '',
      args: [],
    );
  }

  /// `A built-in driver updates with the broker.`
  String get actComesWithWyrmdNote {
    return Intl.message(
      'A built-in driver updates with the broker.',
      name: 'actComesWithWyrmdNote',
      desc: '',
      args: [],
    );
  }

  /// `Deauthorize`
  String get actDeauthorize {
    return Intl.message(
      'Deauthorize',
      name: 'actDeauthorize',
      desc: '',
      args: [],
    );
  }

  /// `Block it now: its rights are cut and its next connection waits in quarantine. Its tree stays.`
  String get actDeauthorizeNote {
    return Intl.message(
      'Block it now: its rights are cut and its next connection waits in quarantine. Its tree stays.',
      name: 'actDeauthorizeNote',
      desc: '',
      args: [],
    );
  }

  /// `Edit params`
  String get actEditParams {
    return Intl.message(
      'Edit params',
      name: 'actEditParams',
      desc: '',
      args: [],
    );
  }

  /// `Link-wide parameters. Saved as a new revision.`
  String get actEditParamsNote {
    return Intl.message(
      'Link-wide parameters. Saved as a new revision.',
      name: 'actEditParamsNote',
      desc: '',
      args: [],
    );
  }

  /// `Grant access`
  String get actGrant {
    return Intl.message('Grant access', name: 'actGrant', desc: '', args: []);
  }

  /// `Read or write outside its own branch.`
  String get actGrantNote {
    return Intl.message(
      'Read or write outside its own branch.',
      name: 'actGrantNote',
      desc: '',
      args: [],
    );
  }

  /// `Grants`
  String get actGrants {
    return Intl.message('Grants', name: 'actGrants', desc: '', args: []);
  }

  /// `Only its own branch. Add read or write elsewhere.`
  String get actGrantsNote {
    return Intl.message(
      'Only its own branch. Add read or write elsewhere.',
      name: 'actGrantsNote',
      desc: '',
      args: [],
    );
  }

  /// `Params history`
  String get actParamsHistory {
    return Intl.message(
      'Params history',
      name: 'actParamsHistory',
      desc: '',
      args: [],
    );
  }

  /// `The revisions of its parameters; roll back to any.`
  String get actParamsHistoryNote {
    return Intl.message(
      'The revisions of its parameters; roll back to any.',
      name: 'actParamsHistoryNote',
      desc: '',
      args: [],
    );
  }

  /// `Remove for good`
  String get actRemoveForGood {
    return Intl.message(
      'Remove for good',
      name: 'actRemoveForGood',
      desc: '',
      args: [],
    );
  }

  /// `Retire the id: this certificate never gets rights again. A new device needs a new certificate.`
  String get actRemoveForGoodNote {
    return Intl.message(
      'Retire the id: this certificate never gets rights again. A new device needs a new certificate.',
      name: 'actRemoveForGoodNote',
      desc: '',
      args: [],
    );
  }

  /// `Remove link`
  String get actRemoveLink {
    return Intl.message(
      'Remove link',
      name: 'actRemoveLink',
      desc: '',
      args: [],
    );
  }

  /// `Stops it and deletes its tree.`
  String get actRemoveLinkNote {
    return Intl.message(
      'Stops it and deletes its tree.',
      name: 'actRemoveLinkNote',
      desc: '',
      args: [],
    );
  }

  /// `Secrets`
  String get actSecrets {
    return Intl.message('Secrets', name: 'actSecrets', desc: '', args: []);
  }

  /// `Passwords and keys, sealed; never shown again.`
  String get actSecretsNote {
    return Intl.message(
      'Passwords and keys, sealed; never shown again.',
      name: 'actSecretsNote',
      desc: '',
      args: [],
    );
  }

  /// `Start`
  String get actStart {
    return Intl.message('Start', name: 'actStart', desc: '', args: []);
  }

  /// `Run it again with its last parameters.`
  String get actStartNote {
    return Intl.message(
      'Run it again with its last parameters.',
      name: 'actStartNote',
      desc: '',
      args: [],
    );
  }

  /// `Start, stop, restart`
  String get actStartStopRestart {
    return Intl.message(
      'Start, stop, restart',
      name: 'actStartStopRestart',
      desc: '',
      args: [],
    );
  }

  /// `Stop`
  String get actStop {
    return Intl.message('Stop', name: 'actStop', desc: '', args: []);
  }

  /// `Stays installed; its points go bad until you start it.`
  String get actStopNote {
    return Intl.message(
      'Stays installed; its points go bad until you start it.',
      name: 'actStopNote',
      desc: '',
      args: [],
    );
  }

  /// `Upgrade`
  String get actUpgrade {
    return Intl.message('Upgrade', name: 'actUpgrade', desc: '', args: []);
  }

  /// `Install a newer version of its package.`
  String get actUpgradeNote {
    return Intl.message(
      'Install a newer version of its package.',
      name: 'actUpgradeNote',
      desc: '',
      args: [],
    );
  }

  /// `Upgrade, params, log`
  String get actUpgradeParamsLog {
    return Intl.message(
      'Upgrade, params, log',
      name: 'actUpgradeParamsLog',
      desc: '',
      args: [],
    );
  }

  /// `View log`
  String get actViewLog {
    return Intl.message('View log', name: 'actViewLog', desc: '', args: []);
  }

  /// `Its last lines and its own log level.`
  String get actViewLogNote {
    return Intl.message(
      'Its last lines and its own log level.',
      name: 'actViewLogNote',
      desc: '',
      args: [],
    );
  }

  /// `Add a link`
  String get addALink {
    return Intl.message('Add a link', name: 'addALink', desc: '', args: []);
  }

  /// `{n} d ago`
  String agoDays(Object n) {
    return Intl.message('$n d ago', name: 'agoDays', desc: '', args: [n]);
  }

  /// `{n} h ago`
  String agoHours(Object n) {
    return Intl.message('$n h ago', name: 'agoHours', desc: '', args: [n]);
  }

  /// `{n} min ago`
  String agoMinutes(Object n) {
    return Intl.message('$n min ago', name: 'agoMinutes', desc: '', args: [n]);
  }

  /// `just now`
  String get agoNow {
    return Intl.message('just now', name: 'agoNow', desc: '', args: []);
  }

  /// `Allow all links`
  String get allowAllLinks {
    return Intl.message(
      'Allow all links',
      name: 'allowAllLinks',
      desc: '',
      args: [],
    );
  }

  /// `Every new CN from this CA becomes a link at once, no approval. A leaked certificate gets in.`
  String get allowAllLinksNote {
    return Intl.message(
      'Every new CN from this CA becomes a link at once, no approval. A leaked certificate gets in.',
      name: 'allowAllLinksNote',
      desc: '',
      args: [],
    );
  }

  /// `Approve`
  String get approve {
    return Intl.message('Approve', name: 'approve', desc: '', args: []);
  }

  /// `Approve admits it as a downstream broker with the relays above. Compare the key with its sys/upstream/<this site>/key first.`
  String get approveBrokerNote {
    return Intl.message(
      'Approve admits it as a downstream broker with the relays above. Compare the key with its sys/upstream/<this site>/key first.',
      name: 'approveBrokerNote',
      desc: '',
      args: [],
    );
  }

  /// `Approve makes it an external link with its own branch and a link token; copy the token to the device. The router reloads for about a second. Reject refuses this CN from now on.`
  String get approveLinkNote {
    return Intl.message(
      'Approve makes it an external link with its own branch and a link token; copy the token to the device. The router reloads for about a second. Reject refuses this CN from now on.',
      name: 'approveLinkNote',
      desc: '',
      args: [],
    );
  }

  /// `asks to relay: {sites}`
  String asksToRelay(Object sites) {
    return Intl.message(
      'asks to relay: $sites',
      name: 'asksToRelay',
      desc: '',
      args: [sites],
    );
  }

  /// `built-in driver {driver}`
  String builtInDriver(Object driver) {
    return Intl.message(
      'built-in driver $driver',
      name: 'builtInDriver',
      desc: '',
      args: [driver],
    );
  }

  /// `CA-signed · {site} CA`
  String caSigned(Object site) {
    return Intl.message(
      'CA-signed · $site CA',
      name: 'caSigned',
      desc: '',
      args: [site],
    );
  }

  /// `nothing: no read, no write`
  String get canDoNothing {
    return Intl.message(
      'nothing: no read, no write',
      name: 'canDoNothing',
      desc: '',
      args: [],
    );
  }

  /// `Certificate`
  String get colCertificate {
    return Intl.message(
      'Certificate',
      name: 'colCertificate',
      desc: '',
      args: [],
    );
  }

  /// `Link`
  String get colLink {
    return Intl.message('Link', name: 'colLink', desc: '', args: []);
  }

  /// `Link · device`
  String get colLinkDevice {
    return Intl.message(
      'Link · device',
      name: 'colLinkDevice',
      desc: '',
      args: [],
    );
  }

  /// `Mode`
  String get colMode {
    return Intl.message('Mode', name: 'colMode', desc: '', args: []);
  }

  /// `Runs as`
  String get colRunsAs {
    return Intl.message('Runs as', name: 'colRunsAs', desc: '', args: []);
  }

  /// `State`
  String get colState {
    return Intl.message('State', name: 'colState', desc: '', args: []);
  }

  /// `Version · source`
  String get colVersionSource {
    return Intl.message(
      'Version · source',
      name: 'colVersionSource',
      desc: '',
      args: [],
    );
  }

  /// `Who`
  String get colWho {
    return Intl.message('Who', name: 'colWho', desc: '', args: []);
  }

  /// `Why here`
  String get colWhyHere {
    return Intl.message('Why here', name: 'colWhyHere', desc: '', args: []);
  }

  /// `Deauthorize {id}?`
  String deauthorizeTitle(Object id) {
    return Intl.message(
      'Deauthorize $id?',
      name: 'deauthorizeTitle',
      desc: '',
      args: [id],
    );
  }

  /// `decide in Sites`
  String get decideInSites {
    return Intl.message(
      'decide in Sites',
      name: 'decideInSites',
      desc: '',
      args: [],
    );
  }

  /// `It runs on {device}; the broker cannot start or stop it.`
  String doneOnTheDevice(Object device) {
    return Intl.message(
      'It runs on $device; the broker cannot start or stop it.',
      name: 'doneOnTheDevice',
      desc: '',
      args: [device],
    );
  }

  /// `Whoever runs the device updates it there; it reconnects with the same certificate.`
  String get doneOnTheDeviceUpgrade {
    return Intl.message(
      'Whoever runs the device updates it there; it reconnects with the same certificate.',
      name: 'doneOnTheDeviceUpgrade',
      desc: '',
      args: [],
    );
  }

  /// `downstream broker · over quic`
  String get downstreamBrokerQuic {
    return Intl.message(
      'downstream broker · over quic',
      name: 'downstreamBrokerQuic',
      desc: '',
      args: [],
    );
  }

  /// `Stage applies with the other changes; the link restarts with the new revision.`
  String get editParamsNote {
    return Intl.message(
      'Stage applies with the other changes; the link restarts with the new revision.',
      name: 'editParamsNote',
      desc: '',
      args: [],
    );
  }

  /// `Edit params of {id}`
  String editParamsOf(Object id) {
    return Intl.message(
      'Edit params of $id',
      name: 'editParamsOf',
      desc: '',
      args: [id],
    );
  }

  /// `Branch`
  String get factBranch {
    return Intl.message('Branch', name: 'factBranch', desc: '', args: []);
  }

  /// `Can do`
  String get factCanDo {
    return Intl.message('Can do', name: 'factCanDo', desc: '', args: []);
  }

  /// `Certificate`
  String get factCertificate {
    return Intl.message(
      'Certificate',
      name: 'factCertificate',
      desc: '',
      args: [],
    );
  }

  /// `Device`
  String get factDevice {
    return Intl.message('Device', name: 'factDevice', desc: '', args: []);
  }

  /// `From`
  String get factFrom {
    return Intl.message('From', name: 'factFrom', desc: '', args: []);
  }

  /// `Key`
  String get factKey {
    return Intl.message('Key', name: 'factKey', desc: '', args: []);
  }

  /// `Kind`
  String get factKind {
    return Intl.message('Kind', name: 'factKind', desc: '', args: []);
  }

  /// `Relays`
  String get factRelays {
    return Intl.message('Relays', name: 'factRelays', desc: '', args: []);
  }

  /// `Runs as`
  String get factRunsAs {
    return Intl.message('Runs as', name: 'factRunsAs', desc: '', args: []);
  }

  /// `Seen`
  String get factSeen {
    return Intl.message('Seen', name: 'factSeen', desc: '', args: []);
  }

  /// `Version`
  String get factVersion {
    return Intl.message('Version', name: 'factVersion', desc: '', args: []);
  }

  /// `first seen {when}`
  String firstSeen(Object when) {
    return Intl.message(
      'first seen $when',
      name: 'firstSeen',
      desc: '',
      args: [when],
    );
  }

  /// `Grant access to {id}`
  String grantFor(Object id) {
    return Intl.message(
      'Grant access to $id',
      name: 'grantFor',
      desc: '',
      args: [id],
    );
  }

  /// `Level`
  String get grantLevel {
    return Intl.message('Level', name: 'grantLevel', desc: '', args: []);
  }

  /// `Key or pattern`
  String get grantPath {
    return Intl.message(
      'Key or pattern',
      name: 'grantPath',
      desc: '',
      args: [],
    );
  }

  /// `Change`
  String get groupChange {
    return Intl.message('Change', name: 'groupChange', desc: '', args: []);
  }

  /// `Done on the device, not here`
  String get groupOnTheDevice {
    return Intl.message(
      'Done on the device, not here',
      name: 'groupOnTheDevice',
      desc: '',
      args: [],
    );
  }

  /// `Remove`
  String get groupRemove {
    return Intl.message('Remove', name: 'groupRemove', desc: '', args: []);
  }

  /// `Run`
  String get groupRun {
    return Intl.message('Run', name: 'groupRun', desc: '', args: []);
  }

  /// `Version`
  String get groupVersion {
    return Intl.message('Version', name: 'groupVersion', desc: '', args: []);
  }

  /// `What you control here`
  String get groupYouControl {
    return Intl.message(
      'What you control here',
      name: 'groupYouControl',
      desc: '',
      args: [],
    );
  }

  /// `Params history of {id}`
  String historyOf(Object id) {
    return Intl.message(
      'Params history of $id',
      name: 'historyOf',
      desc: '',
      args: [id],
    );
  }

  /// `Hold unknown connections here`
  String get holdUnknown {
    return Intl.message(
      'Hold unknown connections here',
      name: 'holdUnknown',
      desc: '',
      args: [],
    );
  }

  /// `Off (with Allow all links off too): unknown certificates are ignored.`
  String get holdUnknownNote {
    return Intl.message(
      'Off (with Allow all links off too): unknown certificates are ignored.',
      name: 'holdUnknownNote',
      desc: '',
      args: [],
    );
  }

  /// `Let it in`
  String get letItIn {
    return Intl.message('Let it in', name: 'letItIn', desc: '', args: []);
  }

  /// `Let the broker in`
  String get letTheBrokerIn {
    return Intl.message(
      'Let the broker in',
      name: 'letTheBrokerIn',
      desc: '',
      args: [],
    );
  }

  /// `link · over tls`
  String get linkOverTls {
    return Intl.message(
      'link · over tls',
      name: 'linkOverTls',
      desc: '',
      args: [],
    );
  }

  /// `Started and watched by {site}: built-in drivers and installed packages. You can stop, change, upgrade and remove them.`
  String linksLocalNote(Object site) {
    return Intl.message(
      'Started and watched by $site: built-in drivers and installed packages. You can stop, change, upgrade and remove them.',
      name: 'linksLocalNote',
      desc: '',
      args: [site],
    );
  }

  /// `Links on {site}`
  String linksOn(Object site) {
    return Intl.message(
      'Links on $site',
      name: 'linksOn',
      desc: '',
      args: [site],
    );
  }

  /// `Connections with a certificate from this site that no link is set up for. They can read and write nothing until you approve them.`
  String get linksQuarantineNote {
    return Intl.message(
      'Connections with a certificate from this site that no link is set up for. They can read and write nothing until you approve them.',
      name: 'linksQuarantineNote',
      desc: '',
      args: [],
    );
  }

  /// `They run on their own machines and connect with a certificate from this site. You decide what they may reach and whether they may stay; the device itself is updated where it runs.`
  String get linksRemoteNote {
    return Intl.message(
      'They run on their own machines and connect with a certificate from this site. You decide what they may reach and whether they may stay; the device itself is updated where it runs.',
      name: 'linksRemoteNote',
      desc: '',
      args: [],
    );
  }

  /// `Links that run on this broker you manage fully. Links on other devices you only let in, limit or cut off.`
  String get linksSubtitle {
    return Intl.message(
      'Links that run on this broker you manage fully. Links on other devices you only let in, limit or cut off.',
      name: 'linksSubtitle',
      desc: '',
      args: [],
    );
  }

  /// `Loading…`
  String get loading {
    return Intl.message('Loading…', name: 'loading', desc: '', args: []);
  }

  /// `No lines.`
  String get logEmpty {
    return Intl.message('No lines.', name: 'logEmpty', desc: '', args: []);
  }

  /// `Log of {id}`
  String logOf(Object id) {
    return Intl.message('Log of $id', name: 'logOf', desc: '', args: [id]);
  }

  /// `Embedded`
  String get modeEmbedded {
    return Intl.message('Embedded', name: 'modeEmbedded', desc: '', args: []);
  }

  /// `External`
  String get modeExternal {
    return Intl.message('External', name: 'modeExternal', desc: '', args: []);
  }

  /// `Process`
  String get modeProcess {
    return Intl.message('Process', name: 'modeProcess', desc: '', args: []);
  }

  /// `No links run on this broker yet. Add a link to connect a device.`
  String get noLocalLinks {
    return Intl.message(
      'No links run on this broker yet. Add a link to connect a device.',
      name: 'noLocalLinks',
      desc: '',
      args: [],
    );
  }

  /// `No device connects as an external link.`
  String get noRemoteLinks {
    return Intl.message(
      'No device connects as an external link.',
      name: 'noRemoteLinks',
      desc: '',
      args: [],
    );
  }

  /// `No revisions.`
  String get noRevisions {
    return Intl.message(
      'No revisions.',
      name: 'noRevisions',
      desc: '',
      args: [],
    );
  }

  /// `Nothing waits in quarantine.`
  String get nothingInQuarantine {
    return Intl.message(
      'Nothing waits in quarantine.',
      name: 'nothingInQuarantine',
      desc: '',
      args: [],
    );
  }

  /// `On other devices`
  String get onOtherDevices {
    return Intl.message(
      'On other devices',
      name: 'onOtherDevices',
      desc: '',
      args: [],
    );
  }

  /// `On this broker`
  String get onThisBroker {
    return Intl.message(
      'On this broker',
      name: 'onThisBroker',
      desc: '',
      args: [],
    );
  }

  /// `package {name}`
  String packageNamed(Object name) {
    return Intl.message(
      'package $name',
      name: 'packageNamed',
      desc: '',
      args: [name],
    );
  }

  /// `Parameters (revision {rev}, JSON)`
  String paramsJson(Object rev) {
    return Intl.message(
      'Parameters (revision $rev, JSON)',
      name: 'paramsJson',
      desc: '',
      args: [rev],
    );
  }

  /// `Quarantine`
  String get quarantine {
    return Intl.message('Quarantine', name: 'quarantine', desc: '', args: []);
  }

  /// `Refresh`
  String get refresh {
    return Intl.message('Refresh', name: 'refresh', desc: '', args: []);
  }

  /// `Reject`
  String get reject {
    return Intl.message('Reject', name: 'reject', desc: '', args: []);
  }

  /// `This certificate is refused from now on.`
  String get rejectNote {
    return Intl.message(
      'This certificate is refused from now on.',
      name: 'rejectNote',
      desc: '',
      args: [],
    );
  }

  /// `Reject {cn}?`
  String rejectTitle(Object cn) {
    return Intl.message(
      'Reject $cn?',
      name: 'rejectTitle',
      desc: '',
      args: [cn],
    );
  }

  /// `If the device is lost or stolen: Remove for good. Deauthorize is the pause: approve it again from quarantine and it keeps its name and tree.`
  String get remoteFooter {
    return Intl.message(
      'If the device is lost or stolen: Remove for good. Deauthorize is the pause: approve it again from quarantine and it keeps its name and tree.',
      name: 'remoteFooter',
      desc: '',
      args: [],
    );
  }

  /// `Remove`
  String get remove {
    return Intl.message('Remove', name: 'remove', desc: '', args: []);
  }

  /// `It stops, and its tree is deleted. The name can be used again.`
  String get removeDeletesTree {
    return Intl.message(
      'It stops, and its tree is deleted. The name can be used again.',
      name: 'removeDeletesTree',
      desc: '',
      args: [],
    );
  }

  /// `Remove {id}?`
  String removeLinkTitle(Object id) {
    return Intl.message(
      'Remove $id?',
      name: 'removeLinkTitle',
      desc: '',
      args: [id],
    );
  }

  /// `It stops, its tree is deleted, and its id is retired: it cannot be used again.`
  String get removeRetiresId {
    return Intl.message(
      'It stops, its tree is deleted, and its id is retired: it cannot be used again.',
      name: 'removeRetiresId',
      desc: '',
      args: [],
    );
  }

  /// `Revision {rev}`
  String revision(Object rev) {
    return Intl.message(
      'Revision $rev',
      name: 'revision',
      desc: '',
      args: [rev],
    );
  }

  /// `Revision {rev} · in use`
  String revisionNow(Object rev) {
    return Intl.message(
      'Revision $rev · in use',
      name: 'revisionNow',
      desc: '',
      args: [rev],
    );
  }

  /// `Roll back`
  String get rollBack {
    return Intl.message('Roll back', name: 'rollBack', desc: '', args: []);
  }

  /// `Its parameters become a new revision and the link restarts with them.`
  String get rollBackNote {
    return Intl.message(
      'Its parameters become a new revision and the link restarts with them.',
      name: 'rollBackNote',
      desc: '',
      args: [],
    );
  }

  /// `Roll back to revision {rev}?`
  String rollBackTo(Object rev) {
    return Intl.message(
      'Roll back to revision $rev?',
      name: 'rollBackTo',
      desc: '',
      args: [rev],
    );
  }

  /// `Runs on {site}`
  String runsOn(Object site) {
    return Intl.message(
      'Runs on $site',
      name: 'runsOn',
      desc: '',
      args: [site],
    );
  }

  /// `Runs on another device`
  String get runsOnAnotherDevice {
    return Intl.message(
      'Runs on another device',
      name: 'runsOnAnotherDevice',
      desc: '',
      args: [],
    );
  }

  /// `Name`
  String get secretName {
    return Intl.message('Name', name: 'secretName', desc: '', args: []);
  }

  /// `Value (empty deletes it)`
  String get secretValue {
    return Intl.message(
      'Value (empty deletes it)',
      name: 'secretValue',
      desc: '',
      args: [],
    );
  }

  /// `A secret is sealed by the broker and never shown again; the link reads it by name.`
  String get secretsNote {
    return Intl.message(
      'A secret is sealed by the broker and never shown again; the link reads it by name.',
      name: 'secretsNote',
      desc: '',
      args: [],
    );
  }

  /// `Set`
  String get setSecret {
    return Intl.message('Set', name: 'setSecret', desc: '', args: []);
  }

  /// `Stage`
  String get stage {
    return Intl.message('Stage', name: 'stage', desc: '', args: []);
  }

  /// `Connected`
  String get stateConnected {
    return Intl.message(
      'Connected',
      name: 'stateConnected',
      desc: '',
      args: [],
    );
  }

  /// `Failed`
  String get stateFailed {
    return Intl.message('Failed', name: 'stateFailed', desc: '', args: []);
  }

  /// `Installed`
  String get stateInstalled {
    return Intl.message(
      'Installed',
      name: 'stateInstalled',
      desc: '',
      args: [],
    );
  }

  /// `Offline`
  String get stateOffline {
    return Intl.message('Offline', name: 'stateOffline', desc: '', args: []);
  }

  /// `Starting`
  String get stateStarting {
    return Intl.message('Starting', name: 'stateStarting', desc: '', args: []);
  }

  /// `Stopped`
  String get stateStopped {
    return Intl.message('Stopped', name: 'stateStopped', desc: '', args: []);
  }

  /// `Stopping`
  String get stateStopping {
    return Intl.message('Stopping', name: 'stateStopping', desc: '', args: []);
  }

  /// `Waiting`
  String get stateWaiting {
    return Intl.message('Waiting', name: 'stateWaiting', desc: '', args: []);
  }

  /// `Waiting in quarantine`
  String get waitingInQuarantine {
    return Intl.message(
      'Waiting in quarantine',
      name: 'waitingInQuarantine',
      desc: '',
      args: [],
    );
  }

  /// `Broker`
  String get whyBroker {
    return Intl.message('Broker', name: 'whyBroker', desc: '', args: []);
  }

  /// `Deauthorized`
  String get whyDeauthorized {
    return Intl.message(
      'Deauthorized',
      name: 'whyDeauthorized',
      desc: '',
      args: [],
    );
  }

  /// `New`
  String get whyNew {
    return Intl.message('New', name: 'whyNew', desc: '', args: []);
  }

  /// `A custom package`
  String get aCustomPackage {
    return Intl.message(
      'A custom package',
      name: 'aCustomPackage',
      desc: '',
      args: [],
    );
  }

  /// `Accept the requested rights first.`
  String get acceptFirst {
    return Intl.message(
      'Accept the requested rights first.',
      name: 'acceptFirst',
      desc: '',
      args: [],
    );
  }

  /// `Accept requested rights`
  String get acceptRequestedRights {
    return Intl.message(
      'Accept requested rights',
      name: 'acceptRequestedRights',
      desc: '',
      args: [],
    );
  }

  /// `accepted`
  String get accepted {
    return Intl.message('accepted', name: 'accepted', desc: '', args: []);
  }

  /// `Add another`
  String get addAnother {
    return Intl.message('Add another', name: 'addAnother', desc: '', args: []);
  }

  /// `Broker`
  String get answerBroker {
    return Intl.message('Broker', name: 'answerBroker', desc: '', args: []);
  }

  /// `From`
  String get answerFrom {
    return Intl.message('From', name: 'answerFrom', desc: '', args: []);
  }

  /// `Link`
  String get answerLink {
    return Intl.message('Link', name: 'answerLink', desc: '', args: []);
  }

  /// `Name`
  String get answerName {
    return Intl.message('Name', name: 'answerName', desc: '', args: []);
  }

  /// `Rights`
  String get answerRights {
    return Intl.message('Rights', name: 'answerRights', desc: '', args: []);
  }

  /// `Runs`
  String get answerRuns {
    return Intl.message('Runs', name: 'answerRuns', desc: '', args: []);
  }

  /// `Back`
  String get back {
    return Intl.message('Back', name: 'back', desc: '', args: []);
  }

  /// `Back to Links`
  String get backToLinks {
    return Intl.message(
      'Back to Links',
      name: 'backToLinks',
      desc: '',
      args: [],
    );
  }

  /// `branch or tag`
  String get branchOrTag {
    return Intl.message(
      'branch or tag',
      name: 'branchOrTag',
      desc: '',
      args: [],
    );
  }

  /// `Choose a file or type where the package is.`
  String get bringOne {
    return Intl.message(
      'Choose a file or type where the package is.',
      name: 'bringOne',
      desc: '',
      args: [],
    );
  }

  /// `The broker says`
  String get brokerSays {
    return Intl.message(
      'The broker says',
      name: 'brokerSays',
      desc: '',
      args: [],
    );
  }

  /// `built in`
  String get builtIn {
    return Intl.message('built in', name: 'builtIn', desc: '', args: []);
  }

  /// `Built into wyrmd · nothing to download`
  String get builtInSummary {
    return Intl.message(
      'Built into wyrmd · nothing to download',
      name: 'builtInSummary',
      desc: '',
      args: [],
    );
  }

  /// `Built in: in wyrmd, nothing to download. Package: from the index in packages.repository, SHA-256 checked; a broker lists only packages it can install.`
  String get catalogNote {
    return Intl.message(
      'Built in: in wyrmd, nothing to download. Package: from the index in packages.repository, SHA-256 checked; a broker lists only packages it can install.',
      name: 'catalogNote',
      desc: '',
      args: [],
    );
  }

  /// `Change the answers`
  String get changeAnswers {
    return Intl.message(
      'Change the answers',
      name: 'changeAnswers',
      desc: '',
      args: [],
    );
  }

  /// `The package did not pass: bring another one.`
  String get checkFailed {
    return Intl.message(
      'The package did not pass: bring another one.',
      name: 'checkFailed',
      desc: '',
      args: [],
    );
  }

  /// `Checked here; the broker checks again before it installs.`
  String get checkedHere {
    return Intl.message(
      'Checked here; the broker checks again before it installs.',
      name: 'checkedHere',
      desc: '',
      args: [],
    );
  }

  /// `Choose a .wasm component`
  String get chooseWasm {
    return Intl.message(
      'Choose a .wasm component',
      name: 'chooseWasm',
      desc: '',
      args: [],
    );
  }

  /// `Choose a package .zip`
  String get chooseZip {
    return Intl.message(
      'Choose a package .zip',
      name: 'chooseZip',
      desc: '',
      args: [],
    );
  }

  /// `config allowed for this upstream`
  String get configAllowed {
    return Intl.message(
      'config allowed for this upstream',
      name: 'configAllowed',
      desc: '',
      args: [],
    );
  }

  /// `Continue`
  String get continueLabel {
    return Intl.message('Continue', name: 'continueLabel', desc: '', args: []);
  }

  /// `Custom package`
  String get customPackage {
    return Intl.message(
      'Custom package',
      name: 'customPackage',
      desc: '',
      args: [],
    );
  }

  /// `A package archive you bring: a zip, a URL, a Git repository or one .wasm. It is checked before install.`
  String get customPackageNote {
    return Intl.message(
      'A package archive you bring: a zip, a URL, a Git repository or one .wasm. It is checked before install.',
      name: 'customPackageNote',
      desc: '',
      args: [],
    );
  }

  /// `downstream`
  String get downstream {
    return Intl.message('downstream', name: 'downstream', desc: '', args: []);
  }

  /// `failed`
  String get failed {
    return Intl.message('failed', name: 'failed', desc: '', args: []);
  }

  /// `From the official list`
  String get fromTheOfficialList {
    return Intl.message(
      'From the official list',
      name: 'fromTheOfficialList',
      desc: '',
      args: [],
    );
  }

  /// `Ref`
  String get gitRef {
    return Intl.message('Ref', name: 'gitRef', desc: '', args: []);
  }

  /// `Git repository (HTTPS)`
  String get gitRepository {
    return Intl.message(
      'Git repository (HTTPS)',
      name: 'gitRepository',
      desc: '',
      args: [],
    );
  }

  /// `How it runs there`
  String get howItRunsThere {
    return Intl.message(
      'How it runs there',
      name: 'howItRunsThere',
      desc: '',
      args: [],
    );
  }

  /// `Install`
  String get install {
    return Intl.message('Install', name: 'install', desc: '', args: []);
  }

  /// `Installing needs config on sys (the admin role). Nothing is installed before you press Install.`
  String get installRailNote {
    return Intl.message(
      'Installing needs config on sys (the admin role). Nothing is installed before you press Install.',
      name: 'installRailNote',
      desc: '',
      args: [],
    );
  }

  /// `{name} is installed on {broker}.`
  String installedOn(Object name, Object broker) {
    return Intl.message(
      '$name is installed on $broker.',
      name: 'installedOn',
      desc: '',
      args: [name, broker],
    );
  }

  /// `Link name`
  String get linkName {
    return Intl.message('Link name', name: 'linkName', desc: '', args: []);
  }

  /// `{n, plural, =1{1 link already} other{{n} links already}}`
  String linksAlready(num n) {
    return Intl.plural(
      n,
      one: '1 link already',
      other: '$n links already',
      name: 'linksAlready',
      desc: '',
      args: [n],
    );
  }

  /// `Manifest`
  String get manifest {
    return Intl.message('Manifest', name: 'manifest', desc: '', args: []);
  }

  /// `Inside the broker: the lightest; it stops when the broker stops.`
  String get modeEmbeddedNote {
    return Intl.message(
      'Inside the broker: the lightest; it stops when the broker stops.',
      name: 'modeEmbeddedNote',
      desc: '',
      args: [],
    );
  }

  /// `On another machine: it connects with a certificate from this site.`
  String get modeExternalNote {
    return Intl.message(
      'On another machine: it connects with a certificate from this site.',
      name: 'modeExternalNote',
      desc: '',
      args: [],
    );
  }

  /// `Its own process on this host, watched and restarted by the broker.`
  String get modeProcessNote {
    return Intl.message(
      'Its own process on this host, watched and restarted by the broker.',
      name: 'modeProcessNote',
      desc: '',
      args: [],
    );
  }

  /// `Inside the broker, in the sandbox: no files, only the network it is allowed, memory and time limits. Set by the package kind.`
  String get modeWasmNote {
    return Intl.message(
      'Inside the broker, in the sandbox: no files, only the network it is allowed, memory and time limits. Set by the package kind.',
      name: 'modeWasmNote',
      desc: '',
      args: [],
    );
  }

  /// `Give the link a name.`
  String get nameIt {
    return Intl.message(
      'Give the link a name.',
      name: 'nameIt',
      desc: '',
      args: [],
    );
  }

  /// `Letters, digits, . _ - · not used by another link, a removed link or a site`
  String get nameRule {
    return Intl.message(
      'Letters, digits, . _ - · not used by another link, a removed link or a site',
      name: 'nameRule',
      desc: '',
      args: [],
    );
  }

  /// `Another link has this name.`
  String get nameTaken {
    return Intl.message(
      'Another link has this name.',
      name: 'nameTaken',
      desc: '',
      args: [],
    );
  }

  /// `Needs config on sys`
  String get needsConfigOnSys {
    return Intl.message(
      'Needs config on sys',
      name: 'needsConfigOnSys',
      desc: '',
      args: [],
    );
  }

  /// `none asked`
  String get noneAsked {
    return Intl.message('none asked', name: 'noneAsked', desc: '', args: []);
  }

  /// `The broker did not install it.`
  String get notInstalled {
    return Intl.message(
      'The broker did not install it.',
      name: 'notInstalled',
      desc: '',
      args: [],
    );
  }

  /// `now`
  String get now {
    return Intl.message('now', name: 'now', desc: '', args: []);
  }

  /// `Official list`
  String get officialList {
    return Intl.message(
      'Official list',
      name: 'officialList',
      desc: '',
      args: [],
    );
  }

  /// `Drivers built into wyrmd and packages from your repository. Pick one, choose where it runs, install.`
  String get officialListNote {
    return Intl.message(
      'Drivers built into wyrmd and packages from your repository. Pick one, choose where it runs, install.',
      name: 'officialListNote',
      desc: '',
      args: [],
    );
  }

  /// `official`
  String get officialMark {
    return Intl.message('official', name: 'officialMark', desc: '', args: []);
  }

  /// `On which broker`
  String get onWhichBroker {
    return Intl.message(
      'On which broker',
      name: 'onWhichBroker',
      desc: '',
      args: [],
    );
  }

  /// `Open in Explorer`
  String get openInExplorer {
    return Intl.message(
      'Open in Explorer',
      name: 'openInExplorer',
      desc: '',
      args: [],
    );
  }

  /// `package`
  String get package {
    return Intl.message('package', name: 'package', desc: '', args: []);
  }

  /// `Package from your repository · SHA-256 checked against the index on download`
  String get packageSummary {
    return Intl.message(
      'Package from your repository · SHA-256 checked against the index on download',
      name: 'packageSummary',
      desc: '',
      args: [],
    );
  }

  /// `Package URL (HTTPS)`
  String get packageUrl {
    return Intl.message(
      'Package URL (HTTPS)',
      name: 'packageUrl',
      desc: '',
      args: [],
    );
  }

  /// `passed`
  String get passed {
    return Intl.message('passed', name: 'passed', desc: '', args: []);
  }

  /// `Pick a link from the list.`
  String get pickOne {
    return Intl.message(
      'Pick a link from the list.',
      name: 'pickOne',
      desc: '',
      args: [],
    );
  }

  /// `The package did not pass`
  String get qCheckFailed {
    return Intl.message(
      'The package did not pass',
      name: 'qCheckFailed',
      desc: '',
      args: [],
    );
  }

  /// `The package looks right`
  String get qCheckOk {
    return Intl.message(
      'The package looks right',
      name: 'qCheckOk',
      desc: '',
      args: [],
    );
  }

  /// `What do you want to add?`
  String get qChoose {
    return Intl.message(
      'What do you want to add?',
      name: 'qChoose',
      desc: '',
      args: [],
    );
  }

  /// `The broker did not install it`
  String get qFailed {
    return Intl.message(
      'The broker did not install it',
      name: 'qFailed',
      desc: '',
      args: [],
    );
  }

  /// `{name} is installed`
  String qInstalled(Object name) {
    return Intl.message(
      '$name is installed',
      name: 'qInstalled',
      desc: '',
      args: [name],
    );
  }

  /// `Installing {name}…`
  String qInstalling(Object name) {
    return Intl.message(
      'Installing $name…',
      name: 'qInstalling',
      desc: '',
      args: [name],
    );
  }

  /// `Where should it run, and under what name?`
  String get qRun {
    return Intl.message(
      'Where should it run, and under what name?',
      name: 'qRun',
      desc: '',
      args: [],
    );
  }

  /// `Without this the broker installs nothing. Grants change later with Grant access; other values with the link's params.`
  String get rightsNote {
    return Intl.message(
      'Without this the broker installs nothing. Grants change later with Grant access; other values with the link\'s params.',
      name: 'rightsNote',
      desc: '',
      args: [],
    );
  }

  /// `network`
  String get rightNetwork {
    return Intl.message('network', name: 'rightNetwork', desc: '', args: []);
  }

  /// `store`
  String get rightStore {
    return Intl.message('store', name: 'rightStore', desc: '', args: []);
  }

  /// `memory`
  String get rightMemory {
    return Intl.message('memory', name: 'rightMemory', desc: '', args: []);
  }

  /// `call`
  String get rightCall {
    return Intl.message('call', name: 'rightCall', desc: '', args: []);
  }

  /// `{n} MiB`
  String rightMib(int n) {
    return Intl.message('$n MiB', name: 'rightMib', desc: '', args: [n]);
  }

  /// `{n} ms`
  String rightMs(int n) {
    return Intl.message('$n ms', name: 'rightMs', desc: '', args: [n]);
  }

  /// `on {path}`
  String rightOn(String path) {
    return Intl.message('on $path', name: 'rightOn', desc: '', args: [path]);
  }

  /// `none`
  String get rightsNone {
    return Intl.message('none', name: 'rightsNone', desc: '', args: []);
  }

  /// `The package asks for these rights`
  String get rightsTitle {
    return Intl.message(
      'The package asks for these rights',
      name: 'rightsTitle',
      desc: '',
      args: [],
    );
  }

  /// `Bring`
  String get stepBring {
    return Intl.message('Bring', name: 'stepBring', desc: '', args: []);
  }

  /// `Check`
  String get stepCheck {
    return Intl.message('Check', name: 'stepCheck', desc: '', args: []);
  }

  /// `Choose`
  String get stepChoose {
    return Intl.message('Choose', name: 'stepChoose', desc: '', args: []);
  }

  /// `Install`
  String get stepInstall {
    return Intl.message('Install', name: 'stepInstall', desc: '', args: []);
  }

  /// `Step {n} of {total}`
  String stepOf(Object n, Object total) {
    return Intl.message(
      'Step $n of $total',
      name: 'stepOf',
      desc: '',
      args: [n, total],
    );
  }

  /// `Where it runs`
  String get stepWhere {
    return Intl.message('Where it runs', name: 'stepWhere', desc: '', args: []);
  }

  /// `Studio is signed in here`
  String get studioSignedInHere {
    return Intl.message(
      'Studio is signed in here',
      name: 'studioSignedInHere',
      desc: '',
      args: [],
    );
  }

  /// `to accept`
  String get toAccept {
    return Intl.message('to accept', name: 'toAccept', desc: '', args: []);
  }

  /// `Bring your own package only when it is not in the official list. A zip, a URL or a Git repository with a built package, or one component.`
  String get whyBring {
    return Intl.message(
      'Bring your own package only when it is not in the official list. A zip, a URL or a Git repository with a built package, or one component.',
      name: 'whyBring',
      desc: '',
      args: [],
    );
  }

  /// `Before anything is installed, the archive and what is in it are checked: size, paths, the manifest and its fields, the protocol version, which hosts it has binaries for.`
  String get whyCheck {
    return Intl.message(
      'Before anything is installed, the archive and what is in it are checked: size, paths, the manifest and its fields, the protocol version, which hosts it has binaries for.',
      name: 'whyCheck',
      desc: '',
      args: [],
    );
  }

  /// `Most links come from the official list: a driver built into wyrmd or a package from your repository. Bring your own package only when it is not there.`
  String get whyChoose {
    return Intl.message(
      'Most links come from the official list: a driver built into wyrmd or a package from your repository. Bring your own package only when it is not there.',
      name: 'whyChoose',
      desc: '',
      args: [],
    );
  }

  /// `The broker answered success: false. Its message tells why.`
  String get whyFailed {
    return Intl.message(
      'The broker answered success: false. Its message tells why.',
      name: 'whyFailed',
      desc: '',
      args: [],
    );
  }

  /// `It runs, has its own identity and has declared its branch.`
  String get whyInstalled {
    return Intl.message(
      'It runs, has its own identity and has declared its branch.',
      name: 'whyInstalled',
      desc: '',
      args: [],
    );
  }

  /// `This takes a few seconds. You can leave; it continues.`
  String get whyInstalling {
    return Intl.message(
      'This takes a few seconds. You can leave; it continues.',
      name: 'whyInstalling',
      desc: '',
      args: [],
    );
  }

  /// `Choose the broker. Only brokers whose host the package was built for can take it; how it runs is set by the package kind.`
  String get whyRunCustom {
    return Intl.message(
      'Choose the broker. Only brokers whose host the package was built for can take it; how it runs is set by the package kind.',
      name: 'whyRunCustom',
      desc: '',
      args: [],
    );
  }

  /// `Choose the broker, then how the link runs on it. A built-in driver can run inside the broker, as its own process or on another machine.`
  String get whyRunOfficial {
    return Intl.message(
      'Choose the broker, then how the link runs on it. A built-in driver can run inside the broker, as its own process or on another machine.',
      name: 'whyRunOfficial',
      desc: '',
      args: [],
    );
  }

  /// `Your answers`
  String get yourAnswers {
    return Intl.message(
      'Your answers',
      name: 'yourAnswers',
      desc: '',
      args: [],
    );
  }

  /// `Your answers. Click a step on the left to change one.`
  String get yourAnswersNote {
    return Intl.message(
      'Your answers. Click a step on the left to change one.',
      name: 'yourAnswersNote',
      desc: '',
      args: [],
    );
  }

  /// `Zip file`
  String get zipFile {
    return Intl.message('Zip file', name: 'zipFile', desc: '', args: []);
  }

  /// `All`
  String get catalogAll {
    return Intl.message('All', name: 'catalogAll', desc: '', args: []);
  }

  /// `Search the list`
  String get searchLinks {
    return Intl.message(
      'Search the list',
      name: 'searchLinks',
      desc: '',
      args: [],
    );
  }

  /// `Point`
  String get colPoint {
    return Intl.message('Point', name: 'colPoint', desc: '', args: []);
  }

  /// `Quality`
  String get colQuality {
    return Intl.message('Quality', name: 'colQuality', desc: '', args: []);
  }

  /// `Time`
  String get colTime {
    return Intl.message('Time', name: 'colTime', desc: '', args: []);
  }

  /// `Type`
  String get colType {
    return Intl.message('Type', name: 'colType', desc: '', args: []);
  }

  /// `Value`
  String get colValue {
    return Intl.message('Value', name: 'colValue', desc: '', args: []);
  }

  /// `Write`
  String get colWrite {
    return Intl.message('Write', name: 'colWrite', desc: '', args: []);
  }

  /// `Actions of {name}`
  String actionsOf(Object name) {
    return Intl.message(
      'Actions of $name',
      name: 'actionsOf',
      desc: '',
      args: [name],
    );
  }

  /// `Configure · staged`
  String get configureStaged {
    return Intl.message(
      'Configure · staged',
      name: 'configureStaged',
      desc: '',
      args: [],
    );
  }

  /// `Staged with your other edits; applied in Review.`
  String get configureStagedNote {
    return Intl.message(
      'Staged with your other edits; applied in Review.',
      name: 'configureStagedNote',
      desc: '',
      args: [],
    );
  }

  /// `History`
  String get factHistory {
    return Intl.message('History', name: 'factHistory', desc: '', args: []);
  }

  /// `New value`
  String get newValue {
    return Intl.message('New value', name: 'newValue', desc: '', args: []);
  }

  /// `No recorded values in this range. A watch in sys/history records a point.`
  String get noHistory {
    return Intl.message(
      'No recorded values in this range. A watch in sys/history records a point.',
      name: 'noHistory',
      desc: '',
      args: [],
    );
  }

  /// `No values here. Open a branch in the tree.`
  String get noPoints {
    return Intl.message(
      'No values here. Open a branch in the tree.',
      name: 'noPoints',
      desc: '',
      args: [],
    );
  }

  /// `no value`
  String get noValue {
    return Intl.message('no value', name: 'noValue', desc: '', args: []);
  }

  /// `not recorded`
  String get notRecorded {
    return Intl.message(
      'not recorded',
      name: 'notRecorded',
      desc: '',
      args: [],
    );
  }

  /// `Read only: the driver does not take a value here.`
  String get notWritable {
    return Intl.message(
      'Read only: the driver does not take a value here.',
      name: 'notWritable',
      desc: '',
      args: [],
    );
  }

  /// `Operate · runs now`
  String get operateRunsNow {
    return Intl.message(
      'Operate · runs now',
      name: 'operateRunsNow',
      desc: '',
      args: [],
    );
  }

  /// `Runs on the device with your rights and is written to the audit.`
  String get operateRunsNowNote {
    return Intl.message(
      'Runs on the device with your rights and is written to the audit.',
      name: 'operateRunsNowNote',
      desc: '',
      args: [],
    );
  }

  /// `{n, plural, =0{no parameters} =1{1 parameter} other{{n} parameters}}`
  String paramCount(num n) {
    return Intl.plural(
      n,
      zero: 'no parameters',
      one: '1 parameter',
      other: '$n parameters',
      name: 'paramCount',
      desc: '',
      args: [n],
    );
  }

  /// `The node's ~meta as the broker declares it: its profile, cfg and attr.`
  String get paramsNote {
    return Intl.message(
      'The node\'s ~meta as the broker declares it: its profile, cfg and attr.',
      name: 'paramsNote',
      desc: '',
      args: [],
    );
  }

  /// `Values update live. Edits are staged in this session; nothing is written to the device until you apply.`
  String get pointsNote {
    return Intl.message(
      'Values update live. Edits are staged in this session; nothing is written to the device until you apply.',
      name: 'pointsNote',
      desc: '',
      args: [],
    );
  }

  /// `recorded`
  String get recorded {
    return Intl.message('recorded', name: 'recorded', desc: '', args: []);
  }

  /// `Result · {action}`
  String resultOf(Object action) {
    return Intl.message(
      'Result · $action',
      name: 'resultOf',
      desc: '',
      args: [action],
    );
  }

  /// `returns {what}`
  String returns(Object what) {
    return Intl.message(
      'returns $what',
      name: 'returns',
      desc: '',
      args: [what],
    );
  }

  /// `Save as…`
  String get saveAnswerAs {
    return Intl.message('Save as…', name: 'saveAnswerAs', desc: '', args: []);
  }

  /// `Save the answer of {action}`
  String saveAnswerTitle(String action) {
    return Intl.message(
      'Save the answer of $action',
      name: 'saveAnswerTitle',
      desc: '',
      args: [action],
    );
  }

  /// `Saved {path}`
  String answerSaved(String path) {
    return Intl.message(
      'Saved $path',
      name: 'answerSaved',
      desc: '',
      args: [path],
    );
  }

  /// `Cannot save the answer`
  String get answerNotSaved {
    return Intl.message(
      'Cannot save the answer',
      name: 'answerNotSaved',
      desc: '',
      args: [],
    );
  }

  /// `{n, plural, =1{1 row} other{{n} rows}}`
  String rowsAnswered(num n) {
    return Intl.plural(
      n,
      one: '1 row',
      other: '$n rows',
      name: 'rowsAnswered',
      desc: '',
      args: [n],
    );
  }

  /// `Run now`
  String get runNow {
    return Intl.message('Run now', name: 'runNow', desc: '', args: []);
  }

  /// `Runs as {user}. Nothing else in the tree changes unless the result is used.`
  String runNowNote(Object user) {
    return Intl.message(
      'Runs as $user. Nothing else in the tree changes unless the result is used.',
      name: 'runNowNote',
      desc: '',
      args: [user],
    );
  }

  /// `Same call from the CLI`
  String get sameCallCli {
    return Intl.message(
      'Same call from the CLI',
      name: 'sameCallCli',
      desc: '',
      args: [],
    );
  }

  /// `Select a node in the tree.`
  String get selectANode {
    return Intl.message(
      'Select a node in the tree.',
      name: 'selectANode',
      desc: '',
      args: [],
    );
  }

  /// `Set value`
  String get setValue {
    return Intl.message('Set value', name: 'setValue', desc: '', args: []);
  }

  /// `Stage puts it into Review and apply with your other edits.`
  String get stagedActionNote {
    return Intl.message(
      'Stage puts it into Review and apply with your other edits.',
      name: 'stagedActionNote',
      desc: '',
      args: [],
    );
  }

  /// `Actions`
  String get tabActions {
    return Intl.message('Actions', name: 'tabActions', desc: '', args: []);
  }

  /// `History`
  String get tabHistory {
    return Intl.message('History', name: 'tabHistory', desc: '', args: []);
  }

  /// `Parameters`
  String get tabParameters {
    return Intl.message(
      'Parameters',
      name: 'tabParameters',
      desc: '',
      args: [],
    );
  }

  /// `Points`
  String get tabPoints {
    return Intl.message('Points', name: 'tabPoints', desc: '', args: []);
  }

  /// `needs {level}`
  String tagNeeds(Object level) {
    return Intl.message(
      'needs $level',
      name: 'tagNeeds',
      desc: '',
      args: [level],
    );
  }

  /// `runs now`
  String get tagRunsNow {
    return Intl.message('runs now', name: 'tagRunsNow', desc: '', args: []);
  }

  /// `staged`
  String get tagStaged {
    return Intl.message('staged', name: 'tagStaged', desc: '', args: []);
  }

  /// `Tree · {site}`
  String treeOf(Object site) {
    return Intl.message('Tree · $site', name: 'treeOf', desc: '', args: [site]);
  }

  /// `was {value}`
  String wasValue(Object value) {
    return Intl.message(
      'was $value',
      name: 'wasValue',
      desc: '',
      args: [value],
    );
  }

  /// `asks to join`
  String get asksToJoin {
    return Intl.message('asks to join', name: 'asksToJoin', desc: '', args: []);
  }

  /// `asks to join · relays {n}`
  String asksToJoinRelays(Object n) {
    return Intl.message(
      'asks to join · relays $n',
      name: 'asksToJoinRelays',
      desc: '',
      args: [n],
    );
  }

  /// `Broker waiting`
  String get brokerWaiting {
    return Intl.message(
      'Broker waiting',
      name: 'brokerWaiting',
      desc: '',
      args: [],
    );
  }

  /// `{brokers} brokers · {devices} devices`
  String brokersDevices(Object brokers, Object devices) {
    return Intl.message(
      '$brokers brokers · $devices devices',
      name: 'brokersDevices',
      desc: '',
      args: [brokers, devices],
    );
  }

  /// `Connect`
  String get connect {
    return Intl.message('Connect', name: 'connect', desc: '', args: []);
  }

  /// `{site} dials out to it; it authorizes {site} there.`
  String connectNote(Object site) {
    return Intl.message(
      '$site dials out to it; it authorizes $site there.',
      name: 'connectNote',
      desc: '',
      args: [site],
    );
  }

  /// `Connect to an upstream`
  String get connectUpstream {
    return Intl.message(
      'Connect to an upstream',
      name: 'connectUpstream',
      desc: '',
      args: [],
    );
  }

  /// `Its rights here are cut now and its next connection waits in quarantine. Its sites stay below it.`
  String get deauthorizeBrokerNote {
    return Intl.message(
      'Its rights here are cut now and its next connection waits in quarantine. Its sites stay below it.',
      name: 'deauthorizeBrokerNote',
      desc: '',
      args: [],
    );
  }

  /// `Decide in Links`
  String get decideInLinks {
    return Intl.message(
      'Decide in Links',
      name: 'decideInLinks',
      desc: '',
      args: [],
    );
  }

  /// `A link in quarantine is approved or rejected in Links › Quarantine.`
  String get decideInLinksNote {
    return Intl.message(
      'A link in quarantine is approved or rejected in Links › Quarantine.',
      name: 'decideInLinksNote',
      desc: '',
      args: [],
    );
  }

  /// `Downstream broker`
  String get downstreamBroker {
    return Intl.message(
      'Downstream broker',
      name: 'downstreamBroker',
      desc: '',
      args: [],
    );
  }

  /// `Config from it`
  String get factAllowConfig {
    return Intl.message(
      'Config from it',
      name: 'factAllowConfig',
      desc: '',
      args: [],
    );
  }

  /// `Config from its flows`
  String get factAllowFlowConfig {
    return Intl.message(
      'Config from its flows',
      name: 'factAllowFlowConfig',
      desc: '',
      args: [],
    );
  }

  /// `Below`
  String get factBelow {
    return Intl.message('Below', name: 'factBelow', desc: '', args: []);
  }

  /// `Status`
  String get factStatus {
    return Intl.message('Status', name: 'factStatus', desc: '', args: []);
  }

  /// `Through`
  String get factThrough {
    return Intl.message('Through', name: 'factThrough', desc: '', args: []);
  }

  /// `Tree`
  String get factTree {
    return Intl.message('Tree', name: 'factTree', desc: '', args: []);
  }

  /// `Upstreams`
  String get factUpstreams {
    return Intl.message('Upstreams', name: 'factUpstreams', desc: '', args: []);
  }

  /// `Go up`
  String get goUp {
    return Intl.message('Go up', name: 'goUp', desc: '', args: []);
  }

  /// `Work with it`
  String get groupWork {
    return Intl.message('Work with it', name: 'groupWork', desc: '', args: []);
  }

  /// `Issue`
  String get issue {
    return Intl.message('Issue', name: 'issue', desc: '', args: []);
  }

  /// `connected`
  String get legendConnected {
    return Intl.message(
      'connected',
      name: 'legendConnected',
      desc: '',
      args: [],
    );
  }

  /// `offline`
  String get legendOffline {
    return Intl.message('offline', name: 'legendOffline', desc: '', args: []);
  }

  /// `waiting in quarantine`
  String get legendWaiting {
    return Intl.message(
      'waiting in quarantine',
      name: 'legendWaiting',
      desc: '',
      args: [],
    );
  }

  /// `Let others in`
  String get letOthersIn {
    return Intl.message(
      'Let others in',
      name: 'letOthersIn',
      desc: '',
      args: [],
    );
  }

  /// `new certificate`
  String get newCertificate {
    return Intl.message(
      'new certificate',
      name: 'newCertificate',
      desc: '',
      args: [],
    );
  }

  /// `no`
  String get no {
    return Intl.message('no', name: 'no', desc: '', args: []);
  }

  /// `none: {site} is the top`
  String noUpstream(Object site) {
    return Intl.message(
      'none: $site is the top',
      name: 'noUpstream',
      desc: '',
      args: [site],
    );
  }

  /// `Open in Links`
  String get openInLinks {
    return Intl.message(
      'Open in Links',
      name: 'openInLinks',
      desc: '',
      args: [],
    );
  }

  /// `Grants, deauthorize and remove are in Links › On other devices.`
  String get openInLinksNote {
    return Intl.message(
      'Grants, deauthorize and remove are in Links › On other devices.',
      name: 'openInLinksNote',
      desc: '',
      args: [],
    );
  }

  /// `Open its tree`
  String get openItsTree {
    return Intl.message(
      'Open its tree',
      name: 'openItsTree',
      desc: '',
      args: [],
    );
  }

  /// `Explorer shows wy/{site}.`
  String openItsTreeNote(Object site) {
    return Intl.message(
      'Explorer shows wy/$site.',
      name: 'openItsTreeNote',
      desc: '',
      args: [site],
    );
  }

  /// `Quarantine and admission`
  String get quarantineAndAdmission {
    return Intl.message(
      'Quarantine and admission',
      name: 'quarantineAndAdmission',
      desc: '',
      args: [],
    );
  }

  /// `Unknown certificates wait in Links › Quarantine.`
  String get quarantineAndAdmissionNote {
    return Intl.message(
      'Unknown certificates wait in Links › Quarantine.',
      name: 'quarantineAndAdmissionNote',
      desc: '',
      args: [],
    );
  }

  /// `Nothing to do from here: it came in with its relay. Deauthorize the relay to cut it off.`
  String get relayedFooter {
    return Intl.message(
      'Nothing to do from here: it came in with its relay. Deauthorize the relay to cut it off.',
      name: 'relayedFooter',
      desc: '',
      args: [],
    );
  }

  /// `{n, plural, =1{relays 1 site} other{relays {n} sites}}`
  String relaysSites(num n) {
    return Intl.plural(
      n,
      one: 'relays 1 site',
      other: 'relays $n sites',
      name: 'relaysSites',
      desc: '',
      args: [n],
    );
  }

  /// `Site relayed below`
  String get siteRelayedBelow {
    return Intl.message(
      'Site relayed below',
      name: 'siteRelayedBelow',
      desc: '',
      args: [],
    );
  }

  /// `Sites around {site}`
  String sitesAround(Object site) {
    return Intl.message(
      'Sites around $site',
      name: 'sitesAround',
      desc: '',
      args: [site],
    );
  }

  /// `What {site} connects to and what connects to it: brokers above and below, the outputs its data leaves by, and devices whose links run outside any broker.`
  String sitesSubtitle(Object site) {
    return Intl.message(
      'What $site connects to and what connects to it: brokers above and below, the outputs its data leaves by, and devices whose links run outside any broker.',
      name: 'sitesSubtitle',
      desc: '',
      args: [site],
    );
  }

  /// `Token for a site below`
  String get tokenForBelow {
    return Intl.message(
      'Token for a site below',
      name: 'tokenForBelow',
      desc: '',
      args: [],
    );
  }

  /// `Valid for hours`
  String get tokenHours {
    return Intl.message(
      'Valid for hours',
      name: 'tokenHours',
      desc: '',
      args: [],
    );
  }

  /// `One token admits a broker at once. It is shown once; set its uses and hours.`
  String get tokenNote {
    return Intl.message(
      'One token admits a broker at once. It is shown once; set its uses and hours.',
      name: 'tokenNote',
      desc: '',
      args: [],
    );
  }

  /// `Uses`
  String get tokenUses {
    return Intl.message('Uses', name: 'tokenUses', desc: '', args: []);
  }

  /// `Upstream broker`
  String get upstreamBroker {
    return Intl.message(
      'Upstream broker',
      name: 'upstreamBroker',
      desc: '',
      args: [],
    );
  }

  /// `An upstream configured in wyrmd.json5 is changed there; one added here is removed with sys/upstream/<name> ▸ Remove.`
  String get upstreamFooter {
    return Intl.message(
      'An upstream configured in wyrmd.json5 is changed there; one added here is removed with sys/upstream/<name> ▸ Remove.',
      name: 'upstreamFooter',
      desc: '',
      args: [],
    );
  }

  /// `{n} waiting to be let in: {who}`
  String waitingToBeLetIn(Object n, Object who) {
    return Intl.message(
      '$n waiting to be let in: $who',
      name: 'waitingToBeLetIn',
      desc: '',
      args: [n, who],
    );
  }

  /// `yes`
  String get yes {
    return Intl.message('yes', name: 'yes', desc: '', args: []);
  }

  /// `YOU`
  String get youTag {
    return Intl.message('YOU', name: 'youTag', desc: '', args: []);
  }

  /// `your upstream`
  String get yourUpstream {
    return Intl.message(
      'your upstream',
      name: 'yourUpstream',
      desc: '',
      args: [],
    );
  }

  /// `Block`
  String get block {
    return Intl.message('Block', name: 'block', desc: '', args: []);
  }

  /// `{n, plural, =1{1 block} other{{n} blocks}}`
  String blocksCount(num n) {
    return Intl.plural(
      n,
      one: '1 block',
      other: '$n blocks',
      name: 'blocksCount',
      desc: '',
      args: [n],
    );
  }

  /// `Deployed by`
  String get colDeployedBy {
    return Intl.message(
      'Deployed by',
      name: 'colDeployedBy',
      desc: '',
      args: [],
    );
  }

  /// `Flow`
  String get colFlow {
    return Intl.message('Flow', name: 'colFlow', desc: '', args: []);
  }

  /// `Reads → writes`
  String get colReadsWrites {
    return Intl.message(
      'Reads → writes',
      name: 'colReadsWrites',
      desc: '',
      args: [],
    );
  }

  /// `Dataflow`
  String get dataflow {
    return Intl.message('Dataflow', name: 'dataflow', desc: '', args: []);
  }

  /// `Deploy`
  String get deploy {
    return Intl.message('Deploy', name: 'deploy', desc: '', args: []);
  }

  /// `Deploying…`
  String get deploying {
    return Intl.message('Deploying…', name: 'deploying', desc: '', args: []);
  }

  /// `Draft · valid, not deployed`
  String get draftValid {
    return Intl.message(
      'Draft · valid, not deployed',
      name: 'draftValid',
      desc: '',
      args: [],
    );
  }

  /// `Edit dataflow`
  String get editDataflow {
    return Intl.message(
      'Edit dataflow',
      name: 'editDataflow',
      desc: '',
      args: [],
    );
  }

  /// `Open it in the editor; nothing changes until you deploy.`
  String get editDataflowNote {
    return Intl.message(
      'Open it in the editor; nothing changes until you deploy.',
      name: 'editDataflowNote',
      desc: '',
      args: [],
    );
  }

  /// `About`
  String get factAbout {
    return Intl.message('About', name: 'factAbout', desc: '', args: []);
  }

  /// `Blocks`
  String get factBlocks {
    return Intl.message('Blocks', name: 'factBlocks', desc: '', args: []);
  }

  /// `Problem`
  String get factProblem {
    return Intl.message('Problem', name: 'factProblem', desc: '', args: []);
  }

  /// `Running`
  String get factRunning {
    return Intl.message('Running', name: 'factRunning', desc: '', args: []);
  }

  /// `The draft does not validate.`
  String get fixFirst {
    return Intl.message(
      'The draft does not validate.',
      name: 'fixFirst',
      desc: '',
      args: [],
    );
  }

  /// `v{v} deployed`
  String flowDeployed(Object v) {
    return Intl.message(
      'v$v deployed',
      name: 'flowDeployed',
      desc: '',
      args: [v],
    );
  }

  /// `v{v} · error`
  String flowError(Object v) {
    return Intl.message('v$v · error', name: 'flowError', desc: '', args: [v]);
  }

  /// `Flow id`
  String get flowName {
    return Intl.message('Flow id', name: 'flowName', desc: '', args: []);
  }

  /// `Every field has a value, an input and an output. Type a value, or drag from any output onto it to bind.`
  String get flowPropertiesNote {
    return Intl.message(
      'Every field has a value, an input and an output. Type a value, or drag from any output onto it to bind.',
      name: 'flowPropertiesNote',
      desc: '',
      args: [],
    );
  }

  /// `v{v} stopped`
  String flowStopped(Object v) {
    return Intl.message(
      'v$v stopped',
      name: 'flowStopped',
      desc: '',
      args: [v],
    );
  }

  /// `Version {v}`
  String flowVersion(Object v) {
    return Intl.message('Version $v', name: 'flowVersion', desc: '', args: [v]);
  }

  /// `A deploy needs config on dataflows; the gateway adds your proofs for each target. Viewers can open a flow and only look.`
  String get flowsFooter {
    return Intl.message(
      'A deploy needs config on dataflows; the gateway adds your proofs for each target. Viewers can open a flow and only look.',
      name: 'flowsFooter',
      desc: '',
      args: [],
    );
  }

  /// `Flows on {site}`
  String flowsOn(Object site) {
    return Intl.message(
      'Flows on $site',
      name: 'flowsOn',
      desc: '',
      args: [site],
    );
  }

  /// `Each flow runs in the broker. You edit a draft; nothing changes until you deploy it.`
  String get flowsSubtitle {
    return Intl.message(
      'Each flow runs in the broker. You edit a draft; nothing changes until you deploy it.',
      name: 'flowsSubtitle',
      desc: '',
      args: [],
    );
  }

  /// `New dataflow`
  String get newDataflow {
    return Intl.message(
      'New dataflow',
      name: 'newDataflow',
      desc: '',
      args: [],
    );
  }

  /// `No flows on this site yet.`
  String get noFlows {
    return Intl.message(
      'No flows on this site yet.',
      name: 'noFlows',
      desc: '',
      args: [],
    );
  }

  /// `not deployed`
  String get notDeployed {
    return Intl.message(
      'not deployed',
      name: 'notDeployed',
      desc: '',
      args: [],
    );
  }

  /// `Nothing to deploy`
  String get nothingToDeploy {
    return Intl.message(
      'Nothing to deploy',
      name: 'nothingToDeploy',
      desc: '',
      args: [],
    );
  }

  /// `Blocks`
  String get paletteBlocks {
    return Intl.message('Blocks', name: 'paletteBlocks', desc: '', args: []);
  }

  /// `Tree`
  String get paletteTree {
    return Intl.message('Tree', name: 'paletteTree', desc: '', args: []);
  }

  /// `Remove block`
  String get removeBlock {
    return Intl.message(
      'Remove block',
      name: 'removeBlock',
      desc: '',
      args: [],
    );
  }

  /// `Validate`
  String get validate {
    return Intl.message('Validate', name: 'validate', desc: '', args: []);
  }

  /// `Access on {site}`
  String accessOn(Object site) {
    return Intl.message(
      'Access on $site',
      name: 'accessOn',
      desc: '',
      args: [site],
    );
  }

  /// `Who may log in to this gateway, what each role may reach, and what was done.`
  String get accessSubtitle {
    return Intl.message(
      'Who may log in to this gateway, what each role may reach, and what was done.',
      name: 'accessSubtitle',
      desc: '',
      args: [],
    );
  }

  /// `Add a grant`
  String get addGrant {
    return Intl.message('Add a grant', name: 'addGrant', desc: '', args: []);
  }

  /// `Add a user`
  String get addUser {
    return Intl.message('Add a user', name: 'addUser', desc: '', args: []);
  }

  /// `Add a point`
  String get addWatchPath {
    return Intl.message(
      'Add a point',
      name: 'addWatchPath',
      desc: '',
      args: [],
    );
  }

  /// `Record one more point (a key under downstream, dataflows or storage).`
  String get addWatchPathNote {
    return Intl.message(
      'Record one more point (a key under downstream, dataflows or storage).',
      name: 'addWatchPathNote',
      desc: '',
      args: [],
    );
  }

  /// `Users are managed by the gateway's administrators.`
  String get adminsOnly {
    return Intl.message(
      'Users are managed by the gateway\'s administrators.',
      name: 'adminsOnly',
      desc: '',
      args: [],
    );
  }

  /// `Log`
  String get brokerLog {
    return Intl.message('Log', name: 'brokerLog', desc: '', args: []);
  }

  /// `Clear disconnected links`
  String get clearConns {
    return Intl.message(
      'Clear disconnected links',
      name: 'clearConns',
      desc: '',
      args: [],
    );
  }

  /// `Removes external links that are not connected; their ids are retired.`
  String get clearConnsNote {
    return Intl.message(
      'Removes external links that are not connected; their ids are retired.',
      name: 'clearConnsNote',
      desc: '',
      args: [],
    );
  }

  /// `Key`
  String get colKey {
    return Intl.message('Key', name: 'colKey', desc: '', args: []);
  }

  /// `Level`
  String get colLevel {
    return Intl.message('Level', name: 'colLevel', desc: '', args: []);
  }

  /// `Role`
  String get colRole {
    return Intl.message('Role', name: 'colRole', desc: '', args: []);
  }

  /// `Roles`
  String get colRoles {
    return Intl.message('Roles', name: 'colRoles', desc: '', args: []);
  }

  /// `Rows shown`
  String get colRows {
    return Intl.message('Rows shown', name: 'colRows', desc: '', args: []);
  }

  /// `From`
  String get colSource {
    return Intl.message('From', name: 'colSource', desc: '', args: []);
  }

  /// `User`
  String get colUser {
    return Intl.message('User', name: 'colUser', desc: '', args: []);
  }

  /// `Watch`
  String get colWatch {
    return Intl.message('Watch', name: 'colWatch', desc: '', args: []);
  }

  /// `Collecting values…`
  String get collecting {
    return Intl.message(
      'Collecting values…',
      name: 'collecting',
      desc: '',
      args: [],
    );
  }

  /// `connected`
  String get connected {
    return Intl.message('connected', name: 'connected', desc: '', args: []);
  }

  /// `Control plane`
  String get controlPlane {
    return Intl.message(
      'Control plane',
      name: 'controlPlane',
      desc: '',
      args: [],
    );
  }

  /// `data_dir {size}`
  String dataDir(Object size) {
    return Intl.message(
      'data_dir $size',
      name: 'dataDir',
      desc: '',
      args: [size],
    );
  }

  /// `Every part of the design system (development builds).`
  String get designGalleryNote {
    return Intl.message(
      'Every part of the design system (development builds).',
      name: 'designGalleryNote',
      desc: '',
      args: [],
    );
  }

  /// `Disable`
  String get disableUser {
    return Intl.message('Disable', name: 'disableUser', desc: '', args: []);
  }

  /// `A disabled user cannot log in; their roles stay.`
  String get disableUserNote {
    return Intl.message(
      'A disabled user cannot log in; their roles stay.',
      name: 'disableUserNote',
      desc: '',
      args: [],
    );
  }

  /// `Edit the group`
  String get editGroup {
    return Intl.message(
      'Edit the group',
      name: 'editGroup',
      desc: '',
      args: [],
    );
  }

  /// `How and how often its points are recorded.`
  String get editGroupNote {
    return Intl.message(
      'How and how often its points are recorded.',
      name: 'editGroupNote',
      desc: '',
      args: [],
    );
  }

  /// `Enable`
  String get enableUser {
    return Intl.message('Enable', name: 'enableUser', desc: '', args: []);
  }

  /// `every {s} s`
  String everySeconds(Object s) {
    return Intl.message(
      'every $s s',
      name: 'everySeconds',
      desc: '',
      args: [s],
    );
  }

  /// `Build`
  String get factBuild {
    return Intl.message('Build', name: 'factBuild', desc: '', args: []);
  }

  /// `Flush`
  String get factFlush {
    return Intl.message('Flush', name: 'factFlush', desc: '', args: []);
  }

  /// `Grants`
  String get factGrants {
    return Intl.message('Grants', name: 'factGrants', desc: '', args: []);
  }

  /// `Interval`
  String get factInterval {
    return Intl.message('Interval', name: 'factInterval', desc: '', args: []);
  }

  /// `Log level`
  String get factLogLevel {
    return Intl.message('Log level', name: 'factLogLevel', desc: '', args: []);
  }

  /// `Oldest day`
  String get factOldest {
    return Intl.message('Oldest day', name: 'factOldest', desc: '', args: []);
  }

  /// `Record`
  String get factRecord {
    return Intl.message('Record', name: 'factRecord', desc: '', args: []);
  }

  /// `Rows written`
  String get factRowsWritten {
    return Intl.message(
      'Rows written',
      name: 'factRowsWritten',
      desc: '',
      args: [],
    );
  }

  /// `Started`
  String get factStarted {
    return Intl.message('Started', name: 'factStarted', desc: '', args: []);
  }

  /// `Subject`
  String get factSubject {
    return Intl.message('Subject', name: 'factSubject', desc: '', args: []);
  }

  /// `Gateway user`
  String get gatewayUser {
    return Intl.message(
      'Gateway user',
      name: 'gatewayUser',
      desc: '',
      args: [],
    );
  }

  /// `raw kept {days} d`
  String historianKeep(Object days) {
    return Intl.message(
      'raw kept $days d',
      name: 'historianKeep',
      desc: '',
      args: [days],
    );
  }

  /// `{n} series`
  String historianSeries(Object n) {
    return Intl.message(
      '$n series',
      name: 'historianSeries',
      desc: '',
      args: [n],
    );
  }

  /// `Historian {size}`
  String historianSize(Object size) {
    return Intl.message(
      'Historian $size',
      name: 'historianSize',
      desc: '',
      args: [size],
    );
  }

  /// `Sync links read the historian's change journal, so nothing is lost while a database is down.`
  String get historyFooter {
    return Intl.message(
      'Sync links read the historian\'s change journal, so nothing is lost while a database is down.',
      name: 'historyFooter',
      desc: '',
      args: [],
    );
  }

  /// `lag {lag}`
  String lag(Object lag) {
    return Intl.message('lag $lag', name: 'lag', desc: '', args: [lag]);
  }

  /// `ACL denials`
  String get mAclDenials {
    return Intl.message('ACL denials', name: 'mAclDenials', desc: '', args: []);
  }

  /// `Audit records`
  String get mAuditRecords {
    return Intl.message(
      'Audit records',
      name: 'mAuditRecords',
      desc: '',
      args: [],
    );
  }

  /// `Free disk`
  String get mFreeDisk {
    return Intl.message('Free disk', name: 'mFreeDisk', desc: '', args: []);
  }

  /// `In quarantine`
  String get mInQuarantine {
    return Intl.message(
      'In quarantine',
      name: 'mInQuarantine',
      desc: '',
      args: [],
    );
  }

  /// `Links connected`
  String get mLinksConnected {
    return Intl.message(
      'Links connected',
      name: 'mLinksConnected',
      desc: '',
      args: [],
    );
  }

  /// `Memory`
  String get mMemory {
    return Intl.message('Memory', name: 'mMemory', desc: '', args: []);
  }

  /// `Sessions`
  String get mSessions {
    return Intl.message('Sessions', name: 'mSessions', desc: '', args: []);
  }

  /// `Standby`
  String get mStandby {
    return Intl.message('Standby', name: 'mStandby', desc: '', args: []);
  }

  /// `Upstreams / below`
  String get mUpDown {
    return Intl.message(
      'Upstreams / below',
      name: 'mUpDown',
      desc: '',
      args: [],
    );
  }

  /// `Router messages per second`
  String get messagesPerSecond {
    return Intl.message(
      'Router messages per second',
      name: 'messagesPerSecond',
      desc: '',
      args: [],
    );
  }

  /// `No audit records you may read.`
  String get noAudit {
    return Intl.message(
      'No audit records you may read.',
      name: 'noAudit',
      desc: '',
      args: [],
    );
  }

  /// `No grants you may read.`
  String get noGrants {
    return Intl.message(
      'No grants you may read.',
      name: 'noGrants',
      desc: '',
      args: [],
    );
  }

  /// `No users you may see.`
  String get noUsers {
    return Intl.message(
      'No users you may see.',
      name: 'noUsers',
      desc: '',
      args: [],
    );
  }

  /// `No watch groups yet. Add one to record points.`
  String get noWatchGroups {
    return Intl.message(
      'No watch groups yet. Add one to record points.',
      name: 'noWatchGroups',
      desc: '',
      args: [],
    );
  }

  /// `No points in this group.`
  String get noWatchPaths {
    return Intl.message(
      'No points in this group.',
      name: 'noWatchPaths',
      desc: '',
      args: [],
    );
  }

  /// `none`
  String get none {
    return Intl.message('none', name: 'none', desc: '', args: []);
  }

  /// `{n, plural, =1{1 point} other{{n} points}}`
  String pointsCount(num n) {
    return Intl.plural(
      n,
      one: '1 point',
      other: '$n points',
      name: 'pointsCount',
      desc: '',
      args: [n],
    );
  }

  /// `Purge a time range`
  String get purgeHistory {
    return Intl.message(
      'Purge a time range',
      name: 'purgeHistory',
      desc: '',
      args: [],
    );
  }

  /// `Deletes the recorded rows of a range, for every point.`
  String get purgeHistoryNote {
    return Intl.message(
      'Deletes the recorded rows of a range, for every point.',
      name: 'purgeHistoryNote',
      desc: '',
      args: [],
    );
  }

  /// `Remove the group`
  String get removeGroup {
    return Intl.message(
      'Remove the group',
      name: 'removeGroup',
      desc: '',
      args: [],
    );
  }

  /// `It stops recording; its rows stay unless you purge them.`
  String get removeGroupNote {
    return Intl.message(
      'It stops recording; its rows stay unless you purge them.',
      name: 'removeGroupNote',
      desc: '',
      args: [],
    );
  }

  /// `Remove user`
  String get removeUser {
    return Intl.message('Remove user', name: 'removeUser', desc: '', args: []);
  }

  /// `They cannot log in again; their sessions end.`
  String get removeUserNote {
    return Intl.message(
      'They cannot log in again; their sessions end.',
      name: 'removeUserNote',
      desc: '',
      args: [],
    );
  }

  /// `Remove {name}?`
  String removeUserTitle(Object name) {
    return Intl.message(
      'Remove $name?',
      name: 'removeUserTitle',
      desc: '',
      args: [name],
    );
  }

  /// `Running`
  String get running {
    return Intl.message('Running', name: 'running', desc: '', args: []);
  }

  /// `see Links`
  String get seeLinks {
    return Intl.message('see Links', name: 'seeLinks', desc: '', args: []);
  }

  /// `Log level {level}`
  String setLogLevel(Object level) {
    return Intl.message(
      'Log level $level',
      name: 'setLogLevel',
      desc: '',
      args: [level],
    );
  }

  /// `Takes effect at once, no restart. Staged with your other edits.`
  String get setLogLevelNote {
    return Intl.message(
      'Takes effect at once, no restart. Staged with your other edits.',
      name: 'setLogLevelNote',
      desc: '',
      args: [],
    );
  }

  /// `Set password`
  String get setPassword {
    return Intl.message(
      'Set password',
      name: 'setPassword',
      desc: '',
      args: [],
    );
  }

  /// `Their open sessions stay until they expire.`
  String get setPasswordNote {
    return Intl.message(
      'Their open sessions stay until they expire.',
      name: 'setPasswordNote',
      desc: '',
      args: [],
    );
  }

  /// `Set roles`
  String get setRoles {
    return Intl.message('Set roles', name: 'setRoles', desc: '', args: []);
  }

  /// `Roles decide what the user reaches (see Grants).`
  String get setRolesNote {
    return Intl.message(
      'Roles decide what the user reaches (see Grants).',
      name: 'setRolesNote',
      desc: '',
      args: [],
    );
  }

  /// `sys/**, admin only`
  String get sysAdminOnly {
    return Intl.message(
      'sys/**, admin only',
      name: 'sysAdminOnly',
      desc: '',
      args: [],
    );
  }

  /// `wyrmd.json5 states the intent at first start; everything changed here since lives in its write-ahead log.`
  String get systemFooter {
    return Intl.message(
      'wyrmd.json5 states the intent at first start; everything changed here since lives in its write-ahead log.',
      name: 'systemFooter',
      desc: '',
      args: [],
    );
  }

  /// `Audit`
  String get tabAudit {
    return Intl.message('Audit', name: 'tabAudit', desc: '', args: []);
  }

  /// `Grants`
  String get tabGrants {
    return Intl.message('Grants', name: 'tabGrants', desc: '', args: []);
  }

  /// `Users`
  String get tabUsers {
    return Intl.message('Users', name: 'tabUsers', desc: '', args: []);
  }

  /// `The point stops being recorded; its rows stay.`
  String get unsubscribeNote {
    return Intl.message(
      'The point stops being recorded; its rows stay.',
      name: 'unsubscribeNote',
      desc: '',
      args: [],
    );
  }

  /// `up {d}`
  String upFor(Object d) {
    return Intl.message('up $d', name: 'upFor', desc: '', args: [d]);
  }

  /// `Active`
  String get userActive {
    return Intl.message('Active', name: 'userActive', desc: '', args: []);
  }

  /// `Disabled`
  String get userDisabled {
    return Intl.message('Disabled', name: 'userDisabled', desc: '', args: []);
  }

  /// `Watch group`
  String get watchGroup {
    return Intl.message('Watch group', name: 'watchGroup', desc: '', args: []);
  }

  /// `Watch groups · {n}`
  String watchGroups(Object n) {
    return Intl.message(
      'Watch groups · $n',
      name: 'watchGroups',
      desc: '',
      args: [n],
    );
  }

  /// `wyrmd on {site}`
  String wyrmdOn(Object site) {
    return Intl.message(
      'wyrmd on $site',
      name: 'wyrmdOn',
      desc: '',
      args: [site],
    );
  }

  /// `New task`
  String get newTask {
    return Intl.message('New task', name: 'newTask', desc: '', args: []);
  }

  /// `Each task is a node: {agent}/tasks/<id>`
  String taskListNote(Object agent) {
    return Intl.message(
      'Each task is a node: $agent/tasks/<id>',
      name: 'taskListNote',
      desc: '',
      args: [agent],
    );
  }

  /// `Now`
  String get sectionNow {
    return Intl.message('Now', name: 'sectionNow', desc: '', args: []);
  }

  /// `Earlier`
  String get sectionEarlier {
    return Intl.message('Earlier', name: 'sectionEarlier', desc: '', args: []);
  }

  /// `planning`
  String get taskPlanning {
    return Intl.message('planning', name: 'taskPlanning', desc: '', args: []);
  }

  /// `awaiting approval`
  String get taskAwaiting {
    return Intl.message(
      'awaiting approval',
      name: 'taskAwaiting',
      desc: '',
      args: [],
    );
  }

  /// `running`
  String get taskRunning {
    return Intl.message('running', name: 'taskRunning', desc: '', args: []);
  }

  /// `done`
  String get taskDone {
    return Intl.message('done', name: 'taskDone', desc: '', args: []);
  }

  /// `failed or stopped`
  String get taskFailed {
    return Intl.message(
      'failed or stopped',
      name: 'taskFailed',
      desc: '',
      args: [],
    );
  }

  /// `Ask for a change, or a question about the network (Cmd+Enter)`
  String get askHint {
    return Intl.message(
      'Ask for a change, or a question about the network (Cmd+Enter)',
      name: 'askHint',
      desc: '',
      args: [],
    );
  }

  /// `Ask`
  String get askButton {
    return Intl.message('Ask', name: 'askButton', desc: '', args: []);
  }

  /// `This task`
  String get panelThisTask {
    return Intl.message('This task', name: 'panelThisTask', desc: '', args: []);
  }

  /// `What it may do`
  String get panelMayDo {
    return Intl.message(
      'What it may do',
      name: 'panelMayDo',
      desc: '',
      args: [],
    );
  }

  /// `Task`
  String get factTask {
    return Intl.message('Task', name: 'factTask', desc: '', args: []);
  }

  /// `State`
  String get factTaskState {
    return Intl.message('State', name: 'factTaskState', desc: '', args: []);
  }

  /// `Asked by`
  String get factAskedBy {
    return Intl.message('Asked by', name: 'factAskedBy', desc: '', args: []);
  }

  /// `Events`
  String get factEvents {
    return Intl.message('Events', name: 'factEvents', desc: '', args: []);
  }

  /// `What it read`
  String get whatItRead {
    return Intl.message('What it read', name: 'whatItRead', desc: '', args: []);
  }

  /// `Reading needs no approval. What it reads stays inside your rights and its own.`
  String get readsNote {
    return Intl.message(
      'Reading needs no approval. What it reads stays inside your rights and its own.',
      name: 'readsNote',
      desc: '',
      args: [],
    );
  }

  /// `These are the agent link's own settings. Change them in Links › Edit params.`
  String get mayDoNote {
    return Intl.message(
      'These are the agent link\'s own settings. Change them in Links › Edit params.',
      name: 'mayDoNote',
      desc: '',
      args: [],
    );
  }

  /// `Agent`
  String get factAgent {
    return Intl.message('Agent', name: 'factAgent', desc: '', args: []);
  }

  /// `No assistant on this site. The assistant is the agent link: add it, give it an API key, then ask here.`
  String get noAgent {
    return Intl.message(
      'No assistant on this site. The assistant is the agent link: add it, give it an API key, then ask here.',
      name: 'noAgent',
      desc: '',
      args: [],
    );
  }

  /// `Add the agent link`
  String get addAgent {
    return Intl.message(
      'Add the agent link',
      name: 'addAgent',
      desc: '',
      args: [],
    );
  }

  /// `Ask for a change. The agent reads the tree, writes a plan and waits for your approval. Nothing changes until you approve.`
  String get noTasks {
    return Intl.message(
      'Ask for a change. The agent reads the tree, writes a plan and waits for your approval. Nothing changes until you approve.',
      name: 'noTasks',
      desc: '',
      args: [],
    );
  }

  /// `Plan`
  String get planCard {
    return Intl.message('Plan', name: 'planCard', desc: '', args: []);
  }

  /// `The plan is in the task's record. Studio shows it when the gateway can read documents (docs/studio.md §10 item 11). Read it with wyrm-agent for now.`
  String get planNote {
    return Intl.message(
      'The plan is in the task\'s record. Studio shows it when the gateway can read documents (docs/studio.md §10 item 11). Read it with wyrm-agent for now.',
      name: 'planNote',
      desc: '',
      args: [],
    );
  }

  /// `The task is done. Its record keeps the plan and the log.`
  String get doneNote {
    return Intl.message(
      'The task is done. Its record keeps the plan and the log.',
      name: 'doneNote',
      desc: '',
      args: [],
    );
  }

  /// `The task stopped. What was done stays done.`
  String get failedNote {
    return Intl.message(
      'The task stopped. What was done stays done.',
      name: 'failedNote',
      desc: '',
      args: [],
    );
  }

  /// `The agent works on it. Cancel stops it; what was done stays done.`
  String get runningNote {
    return Intl.message(
      'The agent works on it. Cancel stops it; what was done stays done.',
      name: 'runningNote',
      desc: '',
      args: [],
    );
  }

  /// `Approving in Studio comes with its next step. Approve with wyrm-agent for now.`
  String get approveReasonNote {
    return Intl.message(
      'Approving in Studio comes with its next step. Approve with wyrm-agent for now.',
      name: 'approveReasonNote',
      desc: '',
      args: [],
    );
  }

  /// `Cancel task`
  String get cancelTask {
    return Intl.message('Cancel task', name: 'cancelTask', desc: '', args: []);
  }

  /// `Model`
  String get cfgModel {
    return Intl.message('Model', name: 'cfgModel', desc: '', args: []);
  }

  /// `Approval for`
  String get cfgApproval {
    return Intl.message(
      'Approval for',
      name: 'cfgApproval',
      desc: '',
      args: [],
    );
  }

  /// `May change`
  String get cfgPrefixes {
    return Intl.message('May change', name: 'cfgPrefixes', desc: '', args: []);
  }

  /// `Tokens a day`
  String get cfgBudget {
    return Intl.message('Tokens a day', name: 'cfgBudget', desc: '', args: []);
  }

  /// `API key secret`
  String get cfgApiKey {
    return Intl.message(
      'API key secret',
      name: 'cfgApiKey',
      desc: '',
      args: [],
    );
  }

  /// `The tree shows data only.`
  String get treeNoteLead {
    return Intl.message(
      'The tree shows data only.',
      name: 'treeNoteLead',
      desc: '',
      args: [],
    );
  }

  /// `is edited in`
  String get treeNoteMiddle {
    return Intl.message(
      'is edited in',
      name: 'treeNoteMiddle',
      desc: '',
      args: [],
    );
  }

  /// `and`
  String get andWord {
    return Intl.message('and', name: 'andWord', desc: '', args: []);
  }

  /// `Filter`
  String get filter {
    return Intl.message('Filter', name: 'filter', desc: '', args: []);
  }

  /// `Copy key`
  String get copyKey {
    return Intl.message('Copy key', name: 'copyKey', desc: '', args: []);
  }

  /// `Copy keys`
  String get copyKeys {
    return Intl.message('Copy keys', name: 'copyKeys', desc: '', args: []);
  }

  /// `Key copied`
  String get keyCopied {
    return Intl.message('Key copied', name: 'keyCopied', desc: '', args: []);
  }

  /// `{count} keys copied`
  String keysCopied(Object count) {
    return Intl.message(
      '$count keys copied',
      name: 'keysCopied',
      desc: '',
      args: [count],
    );
  }

  /// `Value copied`
  String get valueCopied {
    return Intl.message(
      'Value copied',
      name: 'valueCopied',
      desc: '',
      args: [],
    );
  }

  /// `Ping`
  String get ping {
    return Intl.message('Ping', name: 'ping', desc: '', args: []);
  }

  /// `Add point`
  String get addPoint {
    return Intl.message('Add point', name: 'addPoint', desc: '', args: []);
  }

  /// `Import CSV or DSA tree`
  String get importPoints {
    return Intl.message(
      'Import CSV or DSA tree',
      name: 'importPoints',
      desc: '',
      args: [],
    );
  }

  /// `Apply profile`
  String get applyProfile {
    return Intl.message(
      'Apply profile',
      name: 'applyProfile',
      desc: '',
      args: [],
    );
  }

  /// `Filter points`
  String get filterPoints {
    return Intl.message(
      'Filter points',
      name: 'filterPoints',
      desc: '',
      args: [],
    );
  }

  /// `Register`
  String get colRegister {
    return Intl.message('Register', name: 'colRegister', desc: '', args: []);
  }

  /// `Unit`
  String get colUnit {
    return Intl.message('Unit', name: 'colUnit', desc: '', args: []);
  }

  /// `Poll`
  String get colPoll {
    return Intl.message('Poll', name: 'colPoll', desc: '', args: []);
  }

  /// `What`
  String get colOp {
    return Intl.message('What', name: 'colOp', desc: '', args: []);
  }

  /// `Result`
  String get colResult {
    return Intl.message('Result', name: 'colResult', desc: '', args: []);
  }

  /// `was`
  String get wasWord {
    return Intl.message('was', name: 'wasWord', desc: '', args: []);
  }

  /// `No points yet`
  String get noPointsYet {
    return Intl.message(
      'No points yet',
      name: 'noPointsYet',
      desc: '',
      args: [],
    );
  }

  /// `{count} selected`
  String nSelected(Object count) {
    return Intl.message(
      '$count selected',
      name: 'nSelected',
      desc: '',
      args: [count],
    );
  }

  /// `Set poll…`
  String get setPoll {
    return Intl.message('Set poll…', name: 'setPoll', desc: '', args: []);
  }

  /// `Record in history…`
  String get recordInHistory {
    return Intl.message(
      'Record in history…',
      name: 'recordInHistory',
      desc: '',
      args: [],
    );
  }

  /// `Remove…`
  String get removeEllipsis {
    return Intl.message('Remove…', name: 'removeEllipsis', desc: '', args: []);
  }

  /// `Clear`
  String get clearSelection {
    return Intl.message('Clear', name: 'clearSelection', desc: '', args: []);
  }

  /// `not applied`
  String get notApplied {
    return Intl.message('not applied', name: 'notApplied', desc: '', args: []);
  }

  /// `stale`
  String get stale {
    return Intl.message('stale', name: 'stale', desc: '', args: []);
  }

  /// `last read {time}`
  String lastRead(Object time) {
    return Intl.message(
      'last read $time',
      name: 'lastRead',
      desc: '',
      args: [time],
    );
  }

  /// `unit {unit}`
  String unitNumber(Object unit) {
    return Intl.message(
      'unit $unit',
      name: 'unitNumber',
      desc: '',
      args: [unit],
    );
  }

  /// `device`
  String get kindDevice {
    return Intl.message('device', name: 'kindDevice', desc: '', args: []);
  }

  /// `connection`
  String get kindConnection {
    return Intl.message(
      'connection',
      name: 'kindConnection',
      desc: '',
      args: [],
    );
  }

  /// `link`
  String get kindLink {
    return Intl.message('link', name: 'kindLink', desc: '', args: []);
  }

  /// `node`
  String get kindNode {
    return Intl.message('node', name: 'kindNode', desc: '', args: []);
  }

  /// `Point`
  String get insPoint {
    return Intl.message('Point', name: 'insPoint', desc: '', args: []);
  }

  /// `Action`
  String get insAction {
    return Intl.message('Action', name: 'insAction', desc: '', args: []);
  }

  /// `Device`
  String get insDevice {
    return Intl.message('Device', name: 'insDevice', desc: '', args: []);
  }

  /// `Connection`
  String get insConnection {
    return Intl.message(
      'Connection',
      name: 'insConnection',
      desc: '',
      args: [],
    );
  }

  /// `Link`
  String get insLink {
    return Intl.message('Link', name: 'insLink', desc: '', args: []);
  }

  /// `Node`
  String get insNode {
    return Intl.message('Node', name: 'insNode', desc: '', args: []);
  }

  /// `Register`
  String get secRegister {
    return Intl.message('Register', name: 'secRegister', desc: '', args: []);
  }

  /// `Value`
  String get secValue {
    return Intl.message('Value', name: 'secValue', desc: '', args: []);
  }

  /// `Polling`
  String get secPolling {
    return Intl.message('Polling', name: 'secPolling', desc: '', args: []);
  }

  /// `Write`
  String get secWrite {
    return Intl.message('Write', name: 'secWrite', desc: '', args: []);
  }

  /// `What the tree will publish`
  String get secPublish {
    return Intl.message(
      'What the tree will publish',
      name: 'secPublish',
      desc: '',
      args: [],
    );
  }

  /// `Parameters`
  String get secParameters {
    return Intl.message(
      'Parameters',
      name: 'secParameters',
      desc: '',
      args: [],
    );
  }

  /// `Diagnostics`
  String get secDiagnostics {
    return Intl.message(
      'Diagnostics',
      name: 'secDiagnostics',
      desc: '',
      args: [],
    );
  }

  /// `Attributes`
  String get secAttributes {
    return Intl.message(
      'Attributes',
      name: 'secAttributes',
      desc: '',
      args: [],
    );
  }

  /// `staged · was {was}`
  String stagedWas(Object was) {
    return Intl.message(
      'staged · was $was',
      name: 'stagedWas',
      desc: '',
      args: [was],
    );
  }

  /// `Turning this on needs {level} level`
  String writableNeeds(Object level) {
    return Intl.message(
      'Turning this on needs $level level',
      name: 'writableNeeds',
      desc: '',
      args: [level],
    );
  }

  /// `Area`
  String get fieldArea {
    return Intl.message('Area', name: 'fieldArea', desc: '', args: []);
  }

  /// `Address`
  String get fieldAddress {
    return Intl.message('Address', name: 'fieldAddress', desc: '', args: []);
  }

  /// `Data type`
  String get fieldDataType {
    return Intl.message('Data type', name: 'fieldDataType', desc: '', args: []);
  }

  /// `Word order`
  String get fieldWordOrder {
    return Intl.message(
      'Word order',
      name: 'fieldWordOrder',
      desc: '',
      args: [],
    );
  }

  /// `Unit`
  String get fieldUnit {
    return Intl.message('Unit', name: 'fieldUnit', desc: '', args: []);
  }

  /// `Scale`
  String get fieldScale {
    return Intl.message('Scale', name: 'fieldScale', desc: '', args: []);
  }

  /// `Offset`
  String get fieldOffset {
    return Intl.message('Offset', name: 'fieldOffset', desc: '', args: []);
  }

  /// `Precision`
  String get fieldPrecision {
    return Intl.message(
      'Precision',
      name: 'fieldPrecision',
      desc: '',
      args: [],
    );
  }

  /// `Bit`
  String get fieldBit {
    return Intl.message('Bit', name: 'fieldBit', desc: '', args: []);
  }

  /// `Registers`
  String get fieldRegisters {
    return Intl.message(
      'Registers',
      name: 'fieldRegisters',
      desc: '',
      args: [],
    );
  }

  /// `Writable`
  String get fieldWritable {
    return Intl.message('Writable', name: 'fieldWritable', desc: '', args: []);
  }

  /// `Writable by the master`
  String get fieldWritableByMaster {
    return Intl.message(
      'Writable by the master',
      name: 'fieldWritableByMaster',
      desc: '',
      args: [],
    );
  }

  /// `Set by the data type: its _wswap, _bswap or _wbswap suffix.`
  String get wordOrderReason {
    return Intl.message(
      'Set by the data type: its _wswap, _bswap or _wbswap suffix.',
      name: 'wordOrderReason',
      desc: '',
      args: [],
    );
  }

  /// `The driver has no {param} parameter.`
  String noParamReason(Object param) {
    return Intl.message(
      'The driver has no $param parameter.',
      name: 'noParamReason',
      desc: '',
      args: [param],
    );
  }

  /// `This point has no edit action.`
  String get noEditReason {
    return Intl.message(
      'This point has no edit action.',
      name: 'noEditReason',
      desc: '',
      args: [],
    );
  }

  /// `This node has no ping action: the driver pings by itself (cfg ping).`
  String get noPingReason {
    return Intl.message(
      'This node has no ping action: the driver pings by itself (cfg ping).',
      name: 'noPingReason',
      desc: '',
      args: [],
    );
  }

  /// `The broker has no action to apply a profile to a device yet.`
  String get noProfileReason {
    return Intl.message(
      'The broker has no action to apply a profile to a device yet.',
      name: 'noProfileReason',
      desc: '',
      args: [],
    );
  }

  /// `This node has no {action} action.`
  String noActionReason(Object action) {
    return Intl.message(
      'This node has no $action action.',
      name: 'noActionReason',
      desc: '',
      args: [action],
    );
  }

  /// `Recording a point is set up in History (watch groups).`
  String get noHistoryAction {
    return Intl.message(
      'Recording a point is set up in History (watch groups).',
      name: 'noHistoryAction',
      desc: '',
      args: [],
    );
  }

  /// `The broker has no call to send a request to an admin yet.`
  String get askAdminReason {
    return Intl.message(
      'The broker has no call to send a request to an admin yet.',
      name: 'askAdminReason',
      desc: '',
      args: [],
    );
  }

  /// `The audit needs config on sys/audit.`
  String get auditNeeds {
    return Intl.message(
      'The audit needs config on sys/audit.',
      name: 'auditNeeds',
      desc: '',
      args: [],
    );
  }

  /// `done`
  String get auditDone {
    return Intl.message('done', name: 'auditDone', desc: '', args: []);
  }

  /// `refused ({code})`
  String auditRefused(Object code) {
    return Intl.message(
      'refused ($code)',
      name: 'auditRefused',
      desc: '',
      args: [code],
    );
  }

  /// `Recorded points · {n}`
  String recordedPoints(Object n) {
    return Intl.message(
      'Recorded points · $n',
      name: 'recordedPoints',
      desc: '',
      args: [n],
    );
  }

  /// `The values of this node that the historian records. Select one to see its trend and rows.`
  String get recordedPointsNote {
    return Intl.message(
      'The values of this node that the historian records. Select one to see its trend and rows.',
      name: 'recordedPointsNote',
      desc: '',
      args: [],
    );
  }

  /// `The historian records no value of this node.`
  String get noRecordedPoints {
    return Intl.message(
      'The historian records no value of this node.',
      name: 'noRecordedPoints',
      desc: '',
      args: [],
    );
  }

  /// `To record a value, add it to a watch group on the History screen.`
  String get noRecordedHow {
    return Intl.message(
      'To record a value, add it to a watch group on the History screen.',
      name: 'noRecordedHow',
      desc: '',
      args: [],
    );
  }

  /// `To record a value, ask an administrator to add it to a watch group on the History screen.`
  String get noRecordedAsk {
    return Intl.message(
      'To record a value, ask an administrator to add it to a watch group on the History screen.',
      name: 'noRecordedAsk',
      desc: '',
      args: [],
    );
  }

  /// `All recorded points`
  String get allRecordedPoints {
    return Intl.message(
      'All recorded points',
      name: 'allRecordedPoints',
      desc: '',
      args: [],
    );
  }

  /// `Open the history of {name}`
  String openHistoryOf(Object name) {
    return Intl.message(
      'Open the history of $name',
      name: 'openHistoryOf',
      desc: '',
      args: [name],
    );
  }

  /// `Site {site} · applied with your rights: {user}, {role} ({level})`
  String rightsLine(Object site, Object user, Object role, Object level) {
    return Intl.message(
      'Site $site · applied with your rights: $user, $role ($level)',
      name: 'rightsLine',
      desc: '',
      args: [site, user, role, level],
    );
  }

  /// `{count, plural, =1{Apply 1 change} other{Apply {count} changes}}`
  String applyChanges(num count) {
    return Intl.plural(
      count,
      one: 'Apply 1 change',
      other: 'Apply $count changes',
      name: 'applyChanges',
      desc: '',
      args: [count],
    );
  }

  /// `Ask an admin for {count}`
  String askAdminFor(Object count) {
    return Intl.message(
      'Ask an admin for $count',
      name: 'askAdminFor',
      desc: '',
      args: [count],
    );
  }

  /// `Each write is checked by the link and recorded in {audit}. A value shows only after it is read back.`
  String reviewNote(Object audit) {
    return Intl.message(
      'Each write is checked by the link and recorded in $audit. A value shows only after it is read back.',
      name: 'reviewNote',
      desc: '',
      args: [audit],
    );
  }

  /// `Close`
  String get closeLabel {
    return Intl.message('Close', name: 'closeLabel', desc: '', args: []);
  }

  /// `Discard all`
  String get discardAll {
    return Intl.message('Discard all', name: 'discardAll', desc: '', args: []);
  }

  /// `{kind} · {count} actions`
  String menuSubtitle(Object kind, Object count) {
    return Intl.message(
      '$kind · $count actions',
      name: 'menuSubtitle',
      desc: '',
      args: [kind, count],
    );
  }

  /// `Other`
  String get menuOther {
    return Intl.message('Other', name: 'menuOther', desc: '', args: []);
  }

  /// `No records for this node in the last 500 of sys/audit.`
  String get noAuditHere {
    return Intl.message(
      'No records for this node in the last 500 of sys/audit.',
      name: 'noAuditHere',
      desc: '',
      args: [],
    );
  }

  /// `My blocks`
  String get paletteMyBlocks {
    return Intl.message(
      'My blocks',
      name: 'paletteMyBlocks',
      desc: '',
      args: [],
    );
  }

  /// `Needs own blocks in the engine`
  String get myBlocksReason {
    return Intl.message(
      'Needs own blocks in the engine',
      name: 'myBlocksReason',
      desc: '',
      args: [],
    );
  }

  /// `Find a block`
  String get findBlock {
    return Intl.message('Find a block', name: 'findBlock', desc: '', args: []);
  }

  /// `Find a point or action`
  String get findInTree {
    return Intl.message(
      'Find a point or action',
      name: 'findInTree',
      desc: '',
      args: [],
    );
  }

  /// `Draft saved`
  String get draftSaved {
    return Intl.message('Draft saved', name: 'draftSaved', desc: '', args: []);
  }

  /// `Version {v} · deployed`
  String versionDeployed(Object v) {
    return Intl.message(
      'Version $v · deployed',
      name: 'versionDeployed',
      desc: '',
      args: [v],
    );
  }

  /// `reads a value`
  String get legendReads {
    return Intl.message(
      'reads a value',
      name: 'legendReads',
      desc: '',
      args: [],
    );
  }

  /// `writes to a device`
  String get legendWrites {
    return Intl.message(
      'writes to a device',
      name: 'legendWrites',
      desc: '',
      args: [],
    );
  }

  /// `free field`
  String get legendFree {
    return Intl.message('free field', name: 'legendFree', desc: '', args: []);
  }

  /// `no left port = read-only point`
  String get legendReadOnly {
    return Intl.message(
      'no left port = read-only point',
      name: 'legendReadOnly',
      desc: '',
      args: [],
    );
  }

  /// `Tree node`
  String get kindTreeNode {
    return Intl.message('Tree node', name: 'kindTreeNode', desc: '', args: []);
  }

  /// `Logic block`
  String get kindLogic {
    return Intl.message('Logic block', name: 'kindLogic', desc: '', args: []);
  }

  /// `Sink`
  String get kindSink {
    return Intl.message('Sink', name: 'kindSink', desc: '', args: []);
  }

  /// `Action`
  String get kindAction {
    return Intl.message('Action', name: 'kindAction', desc: '', args: []);
  }

  /// `Flow`
  String get kindFlow {
    return Intl.message('Flow', name: 'kindFlow', desc: '', args: []);
  }

  /// `A bound field shows the value that comes in; its wire and source light when you point at it. The link icon goes to the source or unbinds.`
  String get flowPropertiesNote2 {
    return Intl.message(
      'A bound field shows the value that comes in; its wire and source light when you point at it. The link icon goes to the source or unbinds.',
      name: 'flowPropertiesNote2',
      desc: '',
      args: [],
    );
  }

  /// `not bound`
  String get notBound {
    return Intl.message('not bound', name: 'notBound', desc: '', args: []);
  }

  /// `{n, plural, =1{1 input} other{{n} inputs}}`
  String inputsCount(num n) {
    return Intl.plural(
      n,
      one: '1 input',
      other: '$n inputs',
      name: 'inputsCount',
      desc: '',
      args: [n],
    );
  }

  /// `Add an input`
  String get addInput {
    return Intl.message('Add an input', name: 'addInput', desc: '', args: []);
  }

  /// `Remove the last input`
  String get removeInput {
    return Intl.message(
      'Remove the last input',
      name: 'removeInput',
      desc: '',
      args: [],
    );
  }

  /// `{n, plural, =1{1 case} other{{n} cases}}`
  String pairsCount(num n) {
    return Intl.plural(
      n,
      one: '1 case',
      other: '$n cases',
      name: 'pairsCount',
      desc: '',
      args: [n],
    );
  }

  /// `Add a case`
  String get addPair {
    return Intl.message('Add a case', name: 'addPair', desc: '', args: []);
  }

  /// `Remove the last case`
  String get removePair {
    return Intl.message(
      'Remove the last case',
      name: 'removePair',
      desc: '',
      args: [],
    );
  }

  /// `Unbind`
  String get unbind {
    return Intl.message('Unbind', name: 'unbind', desc: '', args: []);
  }

  /// `Drag an output here to bind`
  String get bindHint {
    return Intl.message(
      'Drag an output here to bind',
      name: 'bindHint',
      desc: '',
      args: [],
    );
  }

  /// `Deployed by`
  String get factDeployedBy {
    return Intl.message(
      'Deployed by',
      name: 'factDeployedBy',
      desc: '',
      args: [],
    );
  }

  /// `May write`
  String get factMayWrite {
    return Intl.message('May write', name: 'factMayWrite', desc: '', args: []);
  }

  /// `Reads`
  String get factReads {
    return Intl.message('Reads', name: 'factReads', desc: '', args: []);
  }

  /// `Writes`
  String get factWrites {
    return Intl.message('Writes', name: 'factWrites', desc: '', args: []);
  }

  /// `Problems`
  String get problems {
    return Intl.message('Problems', name: 'problems', desc: '', args: []);
  }

  /// `Point`
  String get treePoint {
    return Intl.message('Point', name: 'treePoint', desc: '', args: []);
  }

  /// `on a block: adds it as a field. On the canvas: a new block of that node.`
  String get treePointNote {
    return Intl.message(
      'on a block: adds it as a field. On the canvas: a new block of that node.',
      name: 'treePointNote',
      desc: '',
      args: [],
    );
  }

  /// `Action`
  String get treeAction {
    return Intl.message('Action', name: 'treeAction', desc: '', args: []);
  }

  /// `a block that runs it when run when turns true; its arguments are fields.`
  String get treeActionNote {
    return Intl.message(
      'a block that runs it when run when turns true; its arguments are fields.',
      name: 'treeActionNote',
      desc: '',
      args: [],
    );
  }

  /// `{n} in`
  String actionInputs(Object n) {
    return Intl.message('$n in', name: 'actionInputs', desc: '', args: [n]);
  }

  /// `A point of the tree. A read-only point has no input; binding into a writable one writes ~set.`
  String get noteTreeNode {
    return Intl.message(
      'A point of the tree. A read-only point has no input; binding into a writable one writes ~set.',
      name: 'noteTreeNode',
      desc: '',
      args: [],
    );
  }

  /// `Dragged from the tree. Runs when run when turns true.`
  String get noteAction {
    return Intl.message(
      'Dragged from the tree. Runs when run when turns true.',
      name: 'noteAction',
      desc: '',
      args: [],
    );
  }

  /// `Live values`
  String get factLive {
    return Intl.message('Live values', name: 'factLive', desc: '', args: []);
  }

  /// `You cannot read every source and target of this flow`
  String get liveRefused {
    return Intl.message(
      'You cannot read every source and target of this flow',
      name: 'liveRefused',
      desc: '',
      args: [],
    );
  }

  /// `fires at deploy`
  String get firesAtDeploy {
    return Intl.message(
      'fires at deploy',
      name: 'firesAtDeploy',
      desc: '',
      args: [],
    );
  }

  /// `A parameter sends its value when the flow starts, so this writes at every deploy.`
  String get firesAtDeployNote {
    return Intl.message(
      'A parameter sends its value when the flow starts, so this writes at every deploy.',
      name: 'firesAtDeployNote',
      desc: '',
      args: [],
    );
  }

  /// `Contents`
  String get tabContents {
    return Intl.message('Contents', name: 'tabContents', desc: '', args: []);
  }

  /// `folder`
  String get kindFolder {
    return Intl.message('folder', name: 'kindFolder', desc: '', args: []);
  }

  /// `dataflow`
  String get kindDataflow {
    return Intl.message('dataflow', name: 'kindDataflow', desc: '', args: []);
  }

  /// `storage`
  String get kindStorage {
    return Intl.message('storage', name: 'kindStorage', desc: '', args: []);
  }

  /// `broker`
  String get kindBroker {
    return Intl.message('broker', name: 'kindBroker', desc: '', args: []);
  }

  /// `Folder`
  String get insFolder {
    return Intl.message('Folder', name: 'insFolder', desc: '', args: []);
  }

  /// `Storage`
  String get insStorage {
    return Intl.message('Storage', name: 'insStorage', desc: '', args: []);
  }

  /// `Broker`
  String get insBroker {
    return Intl.message('Broker', name: 'insBroker', desc: '', args: []);
  }

  /// `State`
  String get secState {
    return Intl.message('State', name: 'secState', desc: '', args: []);
  }

  /// `Since`
  String get factSince {
    return Intl.message('Since', name: 'factSince', desc: '', args: []);
  }

  /// `deployed by {who}`
  String deployedByWho(Object who) {
    return Intl.message(
      'deployed by $who',
      name: 'deployedByWho',
      desc: '',
      args: [who],
    );
  }

  /// `{count, plural, =0{no children} =1{1 child} other{{count} children}}`
  String childCount(num count) {
    return Intl.plural(
      count,
      zero: 'no children',
      one: '1 child',
      other: '$count children',
      name: 'childCount',
      desc: '',
      args: [count],
    );
  }

  /// `Nothing under this node.`
  String get noChildren {
    return Intl.message(
      'Nothing under this node.',
      name: 'noChildren',
      desc: '',
      args: [],
    );
  }

  /// `Select a row: a node opens in the tree, a value opens in the inspector.`
  String get childrenNote {
    return Intl.message(
      'Select a row: a node opens in the tree, a value opens in the inspector.',
      name: 'childrenNote',
      desc: '',
      args: [],
    );
  }

  /// `Opening the editor needs read on this flow.`
  String get noReadFlow {
    return Intl.message(
      'Opening the editor needs read on this flow.',
      name: 'noReadFlow',
      desc: '',
      args: [],
    );
  }

  /// `Name`
  String get colName {
    return Intl.message('Name', name: 'colName', desc: '', args: []);
  }

  /// `Kind`
  String get colKind {
    return Intl.message('Kind', name: 'colKind', desc: '', args: []);
  }

  /// `Outputs cannot be bound`
  String get refuseOutput {
    return Intl.message(
      'Outputs cannot be bound',
      name: 'refuseOutput',
      desc: '',
      args: [],
    );
  }

  /// `{field} takes no input: type its value`
  String refuseNoInput(String field) {
    return Intl.message(
      '$field takes no input: type its value',
      name: 'refuseNoInput',
      desc: '',
      args: [field],
    );
  }

  /// `A block cannot feed itself`
  String get refuseSelf {
    return Intl.message(
      'A block cannot feed itself',
      name: 'refuseSelf',
      desc: '',
      args: [],
    );
  }

  /// `{from} does not fit {to}`
  String refuseType(String from, String to) {
    return Intl.message(
      '$from does not fit $to',
      name: 'refuseType',
      desc: '',
      args: [from, to],
    );
  }

  /// `This closes a loop (only a delay may)`
  String get refuseLoop {
    return Intl.message(
      'This closes a loop (only a delay may)',
      name: 'refuseLoop',
      desc: '',
      args: [],
    );
  }

  /// `Form`
  String get blockForm {
    return Intl.message('Form', name: 'blockForm', desc: '', args: []);
  }

  /// `Go to source`
  String get goToSource {
    return Intl.message('Go to source', name: 'goToSource', desc: '', args: []);
  }

  /// `bound`
  String get boundMark {
    return Intl.message('bound', name: 'boundMark', desc: '', args: []);
  }

  /// `would write {value}`
  String wouldWrite(String value) {
    return Intl.message(
      'would write $value',
      name: 'wouldWrite',
      desc: '',
      args: [value],
    );
  }

  /// `would run on {value}`
  String wouldRun(String value) {
    return Intl.message(
      'would run on $value',
      name: 'wouldRun',
      desc: '',
      args: [value],
    );
  }

  /// `preview`
  String get previewTag {
    return Intl.message('preview', name: 'previewTag', desc: '', args: []);
  }

  /// `Values`
  String get factValues {
    return Intl.message('Values', name: 'factValues', desc: '', args: []);
  }

  /// `a preview of the draft; nothing is written`
  String get valuesPreview {
    return Intl.message(
      'a preview of the draft; nothing is written',
      name: 'valuesPreview',
      desc: '',
      args: [],
    );
  }

  /// `the deployed version`
  String get valuesDeployed {
    return Intl.message(
      'the deployed version',
      name: 'valuesDeployed',
      desc: '',
      args: [],
    );
  }

  /// `The draft does not run: {message}`
  String previewInvalid(String message) {
    return Intl.message(
      'The draft does not run: $message',
      name: 'previewInvalid',
      desc: '',
      args: [message],
    );
  }

  /// `This field sends its value when the flow starts, so this wire writes at every deploy.`
  String get firesAtStartNote {
    return Intl.message(
      'This field sends its value when the flow starts, so this wire writes at every deploy.',
      name: 'firesAtStartNote',
      desc: '',
      args: [],
    );
  }

  /// `to a broker’s gateway. Your role there decides what you can change.`
  String get logInLead {
    return Intl.message(
      'to a broker’s gateway. Your role there decides what you can change.',
      name: 'logInLead',
      desc: '',
      args: [],
    );
  }

  /// `Broker`
  String get logInStepBroker {
    return Intl.message('Broker', name: 'logInStepBroker', desc: '', args: []);
  }

  /// `Way`
  String get logInStepWay {
    return Intl.message('Way', name: 'logInStepWay', desc: '', args: []);
  }

  /// `Log in`
  String get logInStepSignIn {
    return Intl.message('Log in', name: 'logInStepSignIn', desc: '', args: []);
  }

  /// `Where do you log in?`
  String get brokerTitle {
    return Intl.message(
      'Where do you log in?',
      name: 'brokerTitle',
      desc: '',
      args: [],
    );
  }

  /// `Pick a broker. Its ways to log in show once it answers.`
  String get brokerLead {
    return Intl.message(
      'Pick a broker. Its ways to log in show once it answers.',
      name: 'brokerLead',
      desc: '',
      args: [],
    );
  }

  /// `Your brokers`
  String get yourBrokers {
    return Intl.message(
      'Your brokers',
      name: 'yourBrokers',
      desc: '',
      args: [],
    );
  }

  /// `Broker address`
  String get brokerAddress {
    return Intl.message(
      'Broker address',
      name: 'brokerAddress',
      desc: '',
      args: [],
    );
  }

  /// `Next`
  String get brokerNext {
    return Intl.message('Next', name: 'brokerNext', desc: '', args: []);
  }

  /// `Change`
  String get brokerChange {
    return Intl.message('Change', name: 'brokerChange', desc: '', args: []);
  }

  /// `Another broker`
  String get brokerAnother {
    return Intl.message(
      'Another broker',
      name: 'brokerAnother',
      desc: '',
      args: [],
    );
  }

  /// `checking…`
  String get brokerChecking {
    return Intl.message(
      'checking…',
      name: 'brokerChecking',
      desc: '',
      args: [],
    );
  }

  /// `behind Cloudflare Access`
  String get brokerBehindAccess {
    return Intl.message(
      'behind Cloudflare Access',
      name: 'brokerBehindAccess',
      desc: '',
      args: [],
    );
  }

  /// `certificate not checked yet`
  String get brokerNotTrusted {
    return Intl.message(
      'certificate not checked yet',
      name: 'brokerNotTrusted',
      desc: '',
      args: [],
    );
  }

  /// `Check the certificate`
  String get wayTrustTitle {
    return Intl.message(
      'Check the certificate',
      name: 'wayTrustTitle',
      desc: '',
      args: [],
    );
  }

  /// `A pass is needed`
  String get wayAccessTitle {
    return Intl.message(
      'A pass is needed',
      name: 'wayAccessTitle',
      desc: '',
      args: [],
    );
  }

  /// `This is a pass to the address, not your log-in. Studio asks for your account next.`
  String get wayAccessNote {
    return Intl.message(
      'This is a pass to the address, not your log-in. Studio asks for your account next.',
      name: 'wayAccessNote',
      desc: '',
      args: [],
    );
  }

  /// `The broker does not answer`
  String get wayDownTitle {
    return Intl.message(
      'The broker does not answer',
      name: 'wayDownTitle',
      desc: '',
      args: [],
    );
  }

  /// `Asking the broker`
  String get wayCheckingTitle {
    return Intl.message(
      'Asking the broker',
      name: 'wayCheckingTitle',
      desc: '',
      args: [],
    );
  }

  /// `Its ways to log in show once it answers.`
  String get wayCheckingLead {
    return Intl.message(
      'Its ways to log in show once it answers.',
      name: 'wayCheckingLead',
      desc: '',
      args: [],
    );
  }

  /// `Gateway`
  String get gateway {
    return Intl.message('Gateway', name: 'gateway', desc: '', args: []);
  }

  /// `Remember the gateway and user on this computer`
  String get rememberGatewayAndUser {
    return Intl.message(
      'Remember the gateway and user on this computer',
      name: 'rememberGatewayAndUser',
      desc: '',
      args: [],
    );
  }

  /// `Signing in…`
  String get signingIn {
    return Intl.message('Signing in…', name: 'signingIn', desc: '', args: []);
  }

  /// `Reaching {host}`
  String stepReaching(Object host) {
    return Intl.message(
      'Reaching $host',
      name: 'stepReaching',
      desc: '',
      args: [host],
    );
  }

  /// `Checking user and password`
  String get stepChecking {
    return Intl.message(
      'Checking user and password',
      name: 'stepChecking',
      desc: '',
      args: [],
    );
  }

  /// `Reading your role and sites`
  String get stepReading {
    return Intl.message(
      'Reading your role and sites',
      name: 'stepReading',
      desc: '',
      args: [],
    );
  }

  /// `User or password is wrong. Ask an administrator to reset it; the gateway never sends it by mail.`
  String get wrongPassword {
    return Intl.message(
      'User or password is wrong. Ask an administrator to reset it; the gateway never sends it by mail.',
      name: 'wrongPassword',
      desc: '',
      args: [],
    );
  }

  /// `Can’t reach this gateway`
  String get cantReachGateway {
    return Intl.message(
      'Can’t reach this gateway',
      name: 'cantReachGateway',
      desc: '',
      args: [],
    );
  }

  /// `The broker may be restarting or this computer is on another network.`
  String get unreachableAdvice {
    return Intl.message(
      'The broker may be restarting or this computer is on another network.',
      name: 'unreachableAdvice',
      desc: '',
      args: [],
    );
  }

  /// `Its standby does not answer either:`
  String get standbySilentAt {
    return Intl.message(
      'Its standby does not answer either:',
      name: 'standbySilentAt',
      desc: '',
      args: [],
    );
  }

  /// `Try again`
  String get tryAgain {
    return Intl.message('Try again', name: 'tryAgain', desc: '', args: []);
  }

  /// `Use the standby`
  String get useStandby {
    return Intl.message(
      'Use the standby',
      name: 'useStandby',
      desc: '',
      args: [],
    );
  }

  /// `TLS · certificate of the {site} CA`
  String tlsCertificateOf(Object site) {
    return Intl.message(
      'TLS · certificate of the $site CA',
      name: 'tlsCertificateOf',
      desc: '',
      args: [site],
    );
  }

  /// `Add a standby gateway`
  String get addStandby {
    return Intl.message(
      'Add a standby gateway',
      name: 'addStandby',
      desc: '',
      args: [],
    );
  }

  /// `Standby: {host}`
  String standbyIs(Object host) {
    return Intl.message(
      'Standby: $host',
      name: 'standbyIs',
      desc: '',
      args: [host],
    );
  }

  /// `Standby gateway`
  String get standbyGateway {
    return Intl.message(
      'Standby gateway',
      name: 'standbyGateway',
      desc: '',
      args: [],
    );
  }

  /// `Studio {version} · {language}`
  String studioVersion(Object version, Object language) {
    return Intl.message(
      'Studio $version · $language',
      name: 'studioVersion',
      desc: '',
      args: [version, language],
    );
  }

  /// `English`
  String get languageName {
    return Intl.message('English', name: 'languageName', desc: '', args: []);
  }

  /// `answered in {ms} ms`
  String gatewayAnswered(Object ms) {
    return Intl.message(
      'answered in $ms ms',
      name: 'gatewayAnswered',
      desc: '',
      args: [ms],
    );
  }

  /// `no answer`
  String get gatewayNoAnswer {
    return Intl.message(
      'no answer',
      name: 'gatewayNoAnswer',
      desc: '',
      args: [],
    );
  }

  /// `Welcome, {user}`
  String welcomeUser(Object user) {
    return Intl.message(
      'Welcome, $user',
      name: 'welcomeUser',
      desc: '',
      args: [user],
    );
  }

  /// `Opening the tree of {site}…`
  String openingTreeOf(Object site) {
    return Intl.message(
      'Opening the tree of $site…',
      name: 'openingTreeOf',
      desc: '',
      args: [site],
    );
  }

  /// `Opening the tree`
  String get openingTree {
    return Intl.message(
      'Opening the tree',
      name: 'openingTree',
      desc: '',
      args: [],
    );
  }

  /// `{role} on {site}`
  String roleOnSite(Object role, Object site) {
    return Intl.message(
      '$role on $site',
      name: 'roleOnSite',
      desc: '',
      args: [role, site],
    );
  }

  /// `reaches {sites}`
  String reachesSites(Object sites) {
    return Intl.message(
      'reaches $sites',
      name: 'reachesSites',
      desc: '',
      args: [sites],
    );
  }

  /// `{roles} from your groups in {method}`
  String welcomeRolesFromGroups(Object roles, Object method) {
    return Intl.message(
      '$roles from your groups in $method',
      name: 'welcomeRolesFromGroups',
      desc: '',
      args: [roles, method],
    );
  }

  /// `{role} given by {by} ({end})`
  String welcomeRoleByHand(Object role, Object by, Object end) {
    return Intl.message(
      '$role given by $by ($end)',
      name: 'welcomeRoleByHand',
      desc: '',
      args: [role, by, end],
    );
  }

  /// `{first} and {last}`
  String listAnd(Object first, Object last) {
    return Intl.message(
      '$first and $last',
      name: 'listAnd',
      desc: '',
      args: [first, last],
    );
  }

  /// `{n, plural, =1{1 link} other{{n} links}}`
  String linksCount(num n) {
    return Intl.plural(
      n,
      one: '1 link',
      other: '$n links',
      name: 'linksCount',
      desc: '',
      args: [n],
    );
  }

  /// `Show password`
  String get showPassword {
    return Intl.message(
      'Show password',
      name: 'showPassword',
      desc: '',
      args: [],
    );
  }

  /// `Hide password`
  String get hidePassword {
    return Intl.message(
      'Hide password',
      name: 'hidePassword',
      desc: '',
      args: [],
    );
  }

  /// `Every device, link and site`
  String get heroHeadline1 {
    return Intl.message(
      'Every device, link and site',
      name: 'heroHeadline1',
      desc: '',
      args: [],
    );
  }

  /// `in one living tree.`
  String get heroHeadline2 {
    return Intl.message(
      'in one living tree.',
      name: 'heroHeadline2',
      desc: '',
      args: [],
    );
  }

  /// `Browse what your brokers hold, add links, let devices in, connect sites and build flows. Nothing changes until you apply it.`
  String get heroLead {
    return Intl.message(
      'Browse what your brokers hold, add links, let devices in, connect sites and build flows. Nothing changes until you apply it.',
      name: 'heroLead',
      desc: '',
      args: [],
    );
  }

  /// `values flowing`
  String get legendValues {
    return Intl.message(
      'values flowing',
      name: 'legendValues',
      desc: '',
      args: [],
    );
  }

  /// `commands`
  String get legendCommands {
    return Intl.message('commands', name: 'legendCommands', desc: '', args: []);
  }

  /// `The animation is decoration; it stops when the system asks for less motion.`
  String get legendNote {
    return Intl.message(
      'The animation is decoration; it stops when the system asks for less motion.',
      name: 'legendNote',
      desc: '',
      args: [],
    );
  }

  /// `Reading the tree of {site}`
  String preloadTree(Object site) {
    return Intl.message(
      'Reading the tree of $site',
      name: 'preloadTree',
      desc: '',
      args: [site],
    );
  }

  /// `Reading the flows`
  String get preloadFlows {
    return Intl.message(
      'Reading the flows',
      name: 'preloadFlows',
      desc: '',
      args: [],
    );
  }

  /// `Reading the flow blocks`
  String get preloadBlocks {
    return Intl.message(
      'Reading the flow blocks',
      name: 'preloadBlocks',
      desc: '',
      args: [],
    );
  }

  /// `Reading the links`
  String get preloadLinks {
    return Intl.message(
      'Reading the links',
      name: 'preloadLinks',
      desc: '',
      args: [],
    );
  }

  /// `Reading the sites`
  String get preloadSites {
    return Intl.message(
      'Reading the sites',
      name: 'preloadSites',
      desc: '',
      args: [],
    );
  }

  /// `{step} · later`
  String preloadLater(Object step) {
    return Intl.message(
      '$step · later',
      name: 'preloadLater',
      desc: '',
      args: [step],
    );
  }

  /// `Updating…`
  String get updating {
    return Intl.message('Updating…', name: 'updating', desc: '', args: []);
  }

  /// `View value`
  String get viewValue {
    return Intl.message('View value', name: 'viewValue', desc: '', args: []);
  }

  /// `Copy`
  String get copyValue {
    return Intl.message('Copy', name: 'copyValue', desc: '', args: []);
  }

  /// `Copied`
  String get copiedValue {
    return Intl.message('Copied', name: 'copiedValue', desc: '', args: []);
  }

  /// `{count, plural, =1{1 key} other{{count} keys}}`
  String sizeKeys(int count) {
    return Intl.plural(
      count,
      one: '1 key',
      other: '$count keys',
      name: 'sizeKeys',
      desc: '',
      args: [count],
    );
  }

  /// `{count, plural, =1{1 item} other{{count} items}}`
  String sizeItems(int count) {
    return Intl.plural(
      count,
      one: '1 item',
      other: '$count items',
      name: 'sizeItems',
      desc: '',
      args: [count],
    );
  }

  /// `{count, plural, =1{1 row} other{{count} rows}}`
  String sizeRows(int count) {
    return Intl.plural(
      count,
      one: '1 row',
      other: '$count rows',
      name: 'sizeRows',
      desc: '',
      args: [count],
    );
  }

  /// `{count, plural, =1{1 column} other{{count} columns}}`
  String sizeColumns(int count) {
    return Intl.plural(
      count,
      one: '1 column',
      other: '$count columns',
      name: 'sizeColumns',
      desc: '',
      args: [count],
    );
  }

  /// `a table with no columns`
  String get tableNoColumns {
    return Intl.message(
      'a table with no columns',
      name: 'tableNoColumns',
      desc: '',
      args: [],
    );
  }

  /// `{count, plural, =1{1 char} other{{count} chars}}`
  String sizeChars(int count) {
    return Intl.plural(
      count,
      one: '1 char',
      other: '$count chars',
      name: 'sizeChars',
      desc: '',
      args: [count],
    );
  }

  /// `{count, plural, =1{1 line} other{{count} lines}}`
  String sizeLines(int count) {
    return Intl.plural(
      count,
      one: '1 line',
      other: '$count lines',
      name: 'sizeLines',
      desc: '',
      args: [count],
    );
  }

  /// `{count, plural, =1{1 byte} other{{count} bytes}}`
  String sizeBytes(int count) {
    return Intl.plural(
      count,
      one: '1 byte',
      other: '$count bytes',
      name: 'sizeBytes',
      desc: '',
      args: [count],
    );
  }

  /// `{count, plural, =1{… 1 more byte} other{… {count} more bytes}}`
  String moreBytes(int count) {
    return Intl.plural(
      count,
      one: '… 1 more byte',
      other: '… $count more bytes',
      name: 'moreBytes',
      desc: '',
      args: [count],
    );
  }

  /// `Keyboard and mouse`
  String get scTitle {
    return Intl.message(
      'Keyboard and mouse',
      name: 'scTitle',
      desc: '',
      args: [],
    );
  }

  /// `Keys work while no text field has the focus.`
  String get scNote {
    return Intl.message(
      'Keys work while no text field has the focus.',
      name: 'scNote',
      desc: '',
      args: [],
    );
  }

  /// `Selection`
  String get scGroupSelect {
    return Intl.message('Selection', name: 'scGroupSelect', desc: '', args: []);
  }

  /// `Editing`
  String get scGroupEdit {
    return Intl.message('Editing', name: 'scGroupEdit', desc: '', args: []);
  }

  /// `View and flow`
  String get scGroupView {
    return Intl.message(
      'View and flow',
      name: 'scGroupView',
      desc: '',
      args: [],
    );
  }

  /// `or`
  String get scOr {
    return Intl.message('or', name: 'scOr', desc: '', args: []);
  }

  /// `Space`
  String get scSpace {
    return Intl.message('Space', name: 'scSpace', desc: '', args: []);
  }

  /// `click`
  String get scClick {
    return Intl.message('click', name: 'scClick', desc: '', args: []);
  }

  /// `double click`
  String get scDoubleClick {
    return Intl.message(
      'double click',
      name: 'scDoubleClick',
      desc: '',
      args: [],
    );
  }

  /// `drag`
  String get scDrag {
    return Intl.message('drag', name: 'scDrag', desc: '', args: []);
  }

  /// `drag on empty canvas`
  String get scDragEmpty {
    return Intl.message(
      'drag on empty canvas',
      name: 'scDragEmpty',
      desc: '',
      args: [],
    );
  }

  /// `drag a header`
  String get scDragHeader {
    return Intl.message(
      'drag a header',
      name: 'scDragHeader',
      desc: '',
      args: [],
    );
  }

  /// `middle button drag`
  String get scMiddleDrag {
    return Intl.message(
      'middle button drag',
      name: 'scMiddleDrag',
      desc: '',
      args: [],
    );
  }

  /// `wheel / two fingers`
  String get scScroll {
    return Intl.message(
      'wheel / two fingers',
      name: 'scScroll',
      desc: '',
      args: [],
    );
  }

  /// `wheel`
  String get scWheel {
    return Intl.message('wheel', name: 'scWheel', desc: '', args: []);
  }

  /// `pinch`
  String get scPinch {
    return Intl.message('pinch', name: 'scPinch', desc: '', args: []);
  }

  /// `10 steps`
  String get scNudgeFar {
    return Intl.message('10 steps', name: 'scNudgeFar', desc: '', args: []);
  }

  /// `Select all`
  String get scSelectAll {
    return Intl.message('Select all', name: 'scSelectAll', desc: '', args: []);
  }

  /// `Select with a marquee`
  String get scMarquee {
    return Intl.message(
      'Select with a marquee',
      name: 'scMarquee',
      desc: '',
      args: [],
    );
  }

  /// `Add to or take from the selection`
  String get scAddToSelection {
    return Intl.message(
      'Add to or take from the selection',
      name: 'scAddToSelection',
      desc: '',
      args: [],
    );
  }

  /// `Move the selection`
  String get scMoveSelection {
    return Intl.message(
      'Move the selection',
      name: 'scMoveSelection',
      desc: '',
      args: [],
    );
  }

  /// `Move by one grid step`
  String get scNudge {
    return Intl.message(
      'Move by one grid step',
      name: 'scNudge',
      desc: '',
      args: [],
    );
  }

  /// `Cancel, clear the selection`
  String get scEscape {
    return Intl.message(
      'Cancel, clear the selection',
      name: 'scEscape',
      desc: '',
      args: [],
    );
  }

  /// `Copy`
  String get scCopy {
    return Intl.message('Copy', name: 'scCopy', desc: '', args: []);
  }

  /// `Cut`
  String get scCut {
    return Intl.message('Cut', name: 'scCut', desc: '', args: []);
  }

  /// `Paste`
  String get scPaste {
    return Intl.message('Paste', name: 'scPaste', desc: '', args: []);
  }

  /// `Duplicate`
  String get scDuplicate {
    return Intl.message('Duplicate', name: 'scDuplicate', desc: '', args: []);
  }

  /// `Delete`
  String get scDelete {
    return Intl.message('Delete', name: 'scDelete', desc: '', args: []);
  }

  /// `Undo`
  String get scUndo {
    return Intl.message('Undo', name: 'scUndo', desc: '', args: []);
  }

  /// `Redo`
  String get scRedo {
    return Intl.message('Redo', name: 'scRedo', desc: '', args: []);
  }

  /// `Unbind a field`
  String get scUnbind {
    return Intl.message('Unbind a field', name: 'scUnbind', desc: '', args: []);
  }

  /// `Pan`
  String get scPan {
    return Intl.message('Pan', name: 'scPan', desc: '', args: []);
  }

  /// `Zoom`
  String get scZoom {
    return Intl.message('Zoom', name: 'scZoom', desc: '', args: []);
  }

  /// `Zoom in`
  String get scZoomIn {
    return Intl.message('Zoom in', name: 'scZoomIn', desc: '', args: []);
  }

  /// `Zoom out`
  String get scZoomOut {
    return Intl.message('Zoom out', name: 'scZoomOut', desc: '', args: []);
  }

  /// `Zoom to 100 %`
  String get scZoomReset {
    return Intl.message(
      'Zoom to 100 %',
      name: 'scZoomReset',
      desc: '',
      args: [],
    );
  }

  /// `Fit all blocks`
  String get scZoomFit {
    return Intl.message(
      'Fit all blocks',
      name: 'scZoomFit',
      desc: '',
      args: [],
    );
  }

  /// `View the value under the pointer`
  String get scViewValue {
    return Intl.message(
      'View the value under the pointer',
      name: 'scViewValue',
      desc: '',
      args: [],
    );
  }

  /// `Find a block`
  String get scSearchPalette {
    return Intl.message(
      'Find a block',
      name: 'scSearchPalette',
      desc: '',
      args: [],
    );
  }

  /// `Deploy (asks first)`
  String get scDeploy {
    return Intl.message(
      'Deploy (asks first)',
      name: 'scDeploy',
      desc: '',
      args: [],
    );
  }

  /// `This card`
  String get scHelp {
    return Intl.message('This card', name: 'scHelp', desc: '', args: []);
  }

  /// `Fields`
  String get fmFields {
    return Intl.message('Fields', name: 'fmFields', desc: '', args: []);
  }

  /// `Fields on the block`
  String get fmFieldsTitle {
    return Intl.message(
      'Fields on the block',
      name: 'fmFieldsTitle',
      desc: '',
      args: [],
    );
  }

  /// `Unpin from block`
  String get fmUnpin {
    return Intl.message(
      'Unpin from block',
      name: 'fmUnpin',
      desc: '',
      args: [],
    );
  }

  /// `Unpin “{label}” from block`
  String fmUnpinField(String label) {
    return Intl.message(
      'Unpin “$label” from block',
      name: 'fmUnpinField',
      desc: '',
      args: [label],
    );
  }

  /// `Create custom block…`
  String get fmCreateCustom {
    return Intl.message(
      'Create custom block…',
      name: 'fmCreateCustom',
      desc: '',
      args: [],
    );
  }

  /// `Edit custom block`
  String get fmEditCustom {
    return Intl.message(
      'Edit custom block',
      name: 'fmEditCustom',
      desc: '',
      args: [],
    );
  }

  /// `Tidy up`
  String get fmTidy {
    return Intl.message('Tidy up', name: 'fmTidy', desc: '', args: []);
  }

  /// `bound`
  String get fmBound {
    return Intl.message('bound', name: 'fmBound', desc: '', args: []);
  }

  /// `Needs custom blocks in the engine`
  String get fmNeedsEngine {
    return Intl.message(
      'Needs custom blocks in the engine',
      name: 'fmNeedsEngine',
      desc: '',
      args: [],
    );
  }

  /// `Select a block first`
  String get fmNothingSelected {
    return Intl.message(
      'Select a block first',
      name: 'fmNothingSelected',
      desc: '',
      args: [],
    );
  }

  /// `Nothing to undo`
  String get fmNothingToUndo {
    return Intl.message(
      'Nothing to undo',
      name: 'fmNothingToUndo',
      desc: '',
      args: [],
    );
  }

  /// `Nothing to redo`
  String get fmNothingToRedo {
    return Intl.message(
      'Nothing to redo',
      name: 'fmNothingToRedo',
      desc: '',
      args: [],
    );
  }

  /// `{count} blocks`
  String fmBlocks(int count) {
    return Intl.message(
      '$count blocks',
      name: 'fmBlocks',
      desc: '',
      args: [count],
    );
  }

  /// `Canvas`
  String get fmCanvas {
    return Intl.message('Canvas', name: 'fmCanvas', desc: '', args: []);
  }

  /// `Pin to block`
  String get pinField {
    return Intl.message('Pin to block', name: 'pinField', desc: '', args: []);
  }

  /// `Unpin from block`
  String get unpinField {
    return Intl.message(
      'Unpin from block',
      name: 'unpinField',
      desc: '',
      args: [],
    );
  }

  /// `A bound field stays on the block`
  String get pinLocked {
    return Intl.message(
      'A bound field stays on the block',
      name: 'pinLocked',
      desc: '',
      args: [],
    );
  }

  /// `Edit`
  String get viewerEdit {
    return Intl.message('Edit', name: 'viewerEdit', desc: '', args: []);
  }

  /// `Save`
  String get viewerSave {
    return Intl.message('Save', name: 'viewerSave', desc: '', args: []);
  }

  /// `{keys} saves · Esc cancels`
  String viewerSaveHint(String keys) {
    return Intl.message(
      '$keys saves · Esc cancels',
      name: 'viewerSaveHint',
      desc: '',
      args: [keys],
    );
  }

  /// `Read only: a wire feeds this field. Unbind it to type a value.`
  String get viewerLockedBound {
    return Intl.message(
      'Read only: a wire feeds this field. Unbind it to type a value.',
      name: 'viewerLockedBound',
      desc: '',
      args: [],
    );
  }

  /// `Read only: the block computes this output.`
  String get viewerLockedOutput {
    return Intl.message(
      'Read only: the block computes this output.',
      name: 'viewerLockedOutput',
      desc: '',
      args: [],
    );
  }

  /// `Read only: this input holds no typed value. Bind an output to it.`
  String get viewerLockedInput {
    return Intl.message(
      'Read only: this input holds no typed value. Bind an output to it.',
      name: 'viewerLockedInput',
      desc: '',
      args: [],
    );
  }

  /// `Not a number`
  String get viewerBadNumber {
    return Intl.message(
      'Not a number',
      name: 'viewerBadNumber',
      desc: '',
      args: [],
    );
  }

  /// `Not a JSON map or list`
  String get viewerBadJson {
    return Intl.message(
      'Not a JSON map or list',
      name: 'viewerBadJson',
      desc: '',
      args: [],
    );
  }

  /// `true or false`
  String get viewerBadBool {
    return Intl.message(
      'true or false',
      name: 'viewerBadBool',
      desc: '',
      args: [],
    );
  }

  /// `Empty: the field goes back to its default`
  String get viewerEmpty {
    return Intl.message(
      'Empty: the field goes back to its default',
      name: 'viewerEmpty',
      desc: '',
      args: [],
    );
  }

  /// `Deploy this flow?`
  String get deployAskTitle {
    return Intl.message(
      'Deploy this flow?',
      name: 'deployAskTitle',
      desc: '',
      args: [],
    );
  }

  /// `The draft of “{flow}” replaces the version that runs now.`
  String deployAskMessage(String flow) {
    return Intl.message(
      'The draft of “$flow” replaces the version that runs now.',
      name: 'deployAskMessage',
      desc: '',
      args: [flow],
    );
  }

  /// `Language`
  String get menuLanguage {
    return Intl.message('Language', name: 'menuLanguage', desc: '', args: []);
  }

  /// `Theme`
  String get menuTheme {
    return Intl.message('Theme', name: 'menuTheme', desc: '', args: []);
  }

  /// `Minimize`
  String get windowMinimize {
    return Intl.message('Minimize', name: 'windowMinimize', desc: '', args: []);
  }

  /// `Maximize`
  String get windowMaximize {
    return Intl.message('Maximize', name: 'windowMaximize', desc: '', args: []);
  }

  /// `Restore`
  String get windowRestore {
    return Intl.message('Restore', name: 'windowRestore', desc: '', args: []);
  }

  /// `Close window`
  String get windowClose {
    return Intl.message(
      'Close window',
      name: 'windowClose',
      desc: '',
      args: [],
    );
  }

  /// `Overview`
  String get sysTabOverview {
    return Intl.message('Overview', name: 'sysTabOverview', desc: '', args: []);
  }

  /// `Availability`
  String get sysTabAvailability {
    return Intl.message(
      'Availability',
      name: 'sysTabAvailability',
      desc: '',
      args: [],
    );
  }

  /// `Log`
  String get sysTabLog {
    return Intl.message('Log', name: 'sysTabLog', desc: '', args: []);
  }

  /// `Maintenance`
  String get sysTabMaintenance {
    return Intl.message(
      'Maintenance',
      name: 'sysTabMaintenance',
      desc: '',
      args: [],
    );
  }

  /// `System sections`
  String get sysTabsLabel {
    return Intl.message(
      'System sections',
      name: 'sysTabsLabel',
      desc: '',
      args: [],
    );
  }

  /// `Running · active`
  String get sysRunningActive {
    return Intl.message(
      'Running · active',
      name: 'sysRunningActive',
      desc: '',
      args: [],
    );
  }

  /// `Unreachable`
  String get sysUnreachable {
    return Intl.message(
      'Unreachable',
      name: 'sysUnreachable',
      desc: '',
      args: [],
    );
  }

  /// `started {t}`
  String sysMetaStarted(Object t) {
    return Intl.message(
      'started $t',
      name: 'sysMetaStarted',
      desc: '',
      args: [t],
    );
  }

  /// `Links and sites`
  String get sysGroupLinks {
    return Intl.message(
      'Links and sites',
      name: 'sysGroupLinks',
      desc: '',
      args: [],
    );
  }

  /// `Process and disk`
  String get sysGroupProcess {
    return Intl.message(
      'Process and disk',
      name: 'sysGroupProcess',
      desc: '',
      args: [],
    );
  }

  /// `Packages`
  String get sysPackages {
    return Intl.message('Packages', name: 'sysPackages', desc: '', args: []);
  }

  /// `Upstream`
  String get sysUpstream {
    return Intl.message('Upstream', name: 'sysUpstream', desc: '', args: []);
  }

  /// `Downstream`
  String get sysDownstream {
    return Intl.message(
      'Downstream',
      name: 'sysDownstream',
      desc: '',
      args: [],
    );
  }

  /// `of {n}`
  String sysOfTotal(Object n) {
    return Intl.message('of $n', name: 'sysOfTotal', desc: '', args: [n]);
  }

  /// `connected`
  String get sysUnitConnected {
    return Intl.message(
      'connected',
      name: 'sysUnitConnected',
      desc: '',
      args: [],
    );
  }

  /// `{id} failed · open Links`
  String sysSubLinkFailed(Object id) {
    return Intl.message(
      '$id failed · open Links',
      name: 'sysSubLinkFailed',
      desc: '',
      args: [id],
    );
  }

  /// `open Links`
  String get sysSubOpenLinks {
    return Intl.message(
      'open Links',
      name: 'sysSubOpenLinks',
      desc: '',
      args: [],
    );
  }

  /// `{cn} waits · open Quarantine`
  String sysSubWaits(Object cn) {
    return Intl.message(
      '$cn waits · open Quarantine',
      name: 'sysSubWaits',
      desc: '',
      args: [cn],
    );
  }

  /// `open Quarantine`
  String get sysSubOpenQuarantine {
    return Intl.message(
      'open Quarantine',
      name: 'sysSubOpenQuarantine',
      desc: '',
      args: [],
    );
  }

  /// `installed link packages`
  String get sysSubPackages {
    return Intl.message(
      'installed link packages',
      name: 'sysSubPackages',
      desc: '',
      args: [],
    );
  }

  /// `{site} · open Sites`
  String sysSubPeer(Object site) {
    return Intl.message(
      '$site · open Sites',
      name: 'sysSubPeer',
      desc: '',
      args: [site],
    );
  }

  /// `open Sites`
  String get sysSubOpenSites {
    return Intl.message(
      'open Sites',
      name: 'sysSubOpenSites',
      desc: '',
      args: [],
    );
  }

  /// `network sessions; gateway users not counted`
  String get sysSubSessions {
    return Intl.message(
      'network sessions; gateway users not counted',
      name: 'sysSubSessions',
      desc: '',
      args: [],
    );
  }

  /// `100 = one core`
  String get sysSubCpu {
    return Intl.message(
      '100 = one core',
      name: 'sysSubCpu',
      desc: '',
      args: [],
    );
  }

  /// `resident`
  String get sysSubMemory {
    return Intl.message('resident', name: 'sysSubMemory', desc: '', args: []);
  }

  /// `on the data_dir file system`
  String get sysSubDisk {
    return Intl.message(
      'on the data_dir file system',
      name: 'sysSubDisk',
      desc: '',
      args: [],
    );
  }

  /// `history {size} · open History`
  String sysSubData(Object size) {
    return Intl.message(
      'history $size · open History',
      name: 'sysSubData',
      desc: '',
      args: [size],
    );
  }

  /// `open History`
  String get sysSubOpenHistory {
    return Intl.message(
      'open History',
      name: 'sysSubOpenHistory',
      desc: '',
      args: [],
    );
  }

  /// `since the router started · open Audit`
  String get sysSubAcl {
    return Intl.message(
      'since the router started · open Audit',
      name: 'sysSubAcl',
      desc: '',
      args: [],
    );
  }

  /// `who did what · open Audit`
  String get sysSubAudit {
    return Intl.message(
      'who did what · open Audit',
      name: 'sysSubAudit',
      desc: '',
      args: [],
    );
  }

  /// `Router traffic`
  String get sysTraffic {
    return Intl.message(
      'Router traffic',
      name: 'sysTraffic',
      desc: '',
      args: [],
    );
  }

  /// `Messages`
  String get sysMessages {
    return Intl.message('Messages', name: 'sysMessages', desc: '', args: []);
  }

  /// `Frames`
  String get sysFrames {
    return Intl.message('Frames', name: 'sysFrames', desc: '', args: []);
  }

  /// `Bytes`
  String get sysBytes {
    return Intl.message('Bytes', name: 'sysBytes', desc: '', args: []);
  }

  /// `in`
  String get sysIn {
    return Intl.message('in', name: 'sysIn', desc: '', args: []);
  }

  /// `out`
  String get sysOut {
    return Intl.message('out', name: 'sysOut', desc: '', args: []);
  }

  /// `Sampled from the 'sys' rates while Studio is open (the broker keeps no history of them). Network sessions only: embedded links and gateway users talk in-process and are not counted.`
  String get sysTrafficNote {
    return Intl.message(
      'Sampled from the `sys` rates while Studio is open (the broker keeps no history of them). Network sessions only: embedded links and gateway users talk in-process and are not counted.',
      name: 'sysTrafficNote',
      desc: '',
      args: [],
    );
  }

  /// `Collecting…`
  String get sysCollecting {
    return Intl.message(
      'Collecting…',
      name: 'sysCollecting',
      desc: '',
      args: [],
    );
  }

  /// `{t} · now`
  String sysNow(Object t) {
    return Intl.message('$t · now', name: 'sysNow', desc: '', args: [t]);
  }

  /// `{measure} in and out per second from {from} to {to}`
  String sysTrafficDescribe(Object measure, Object from, Object to) {
    return Intl.message(
      '$measure in and out per second from $from to $to',
      name: 'sysTrafficDescribe',
      desc: '',
      args: [measure, from, to],
    );
  }

  /// `This broker · active`
  String get sysThisActive {
    return Intl.message(
      'This broker · active',
      name: 'sysThisActive',
      desc: '',
      args: [],
    );
  }

  /// `Serves links, flows, the gateway and peers. Answers 'sys/replication/**' for its standby.`
  String get sysActiveNote {
    return Intl.message(
      'Serves links, flows, the gateway and peers. Answers `sys/replication/**` for its standby.',
      name: 'sysActiveNote',
      desc: '',
      args: [],
    );
  }

  /// `WAL, files, storage, history`
  String get sysFlow {
    return Intl.message(
      'WAL, files, storage, history',
      name: 'sysFlow',
      desc: '',
      args: [],
    );
  }

  /// `pulled every 1 s`
  String get sysPulled {
    return Intl.message(
      'pulled every 1 s',
      name: 'sysPulled',
      desc: '',
      args: [],
    );
  }

  /// `Standby · following`
  String get sysStandbyFollowing {
    return Intl.message(
      'Standby · following',
      name: 'sysStandbyFollowing',
      desc: '',
      args: [],
    );
  }

  /// `Standby · behind`
  String get sysStandbyBehind {
    return Intl.message(
      'Standby · behind',
      name: 'sysStandbyBehind',
      desc: '',
      args: [],
    );
  }

  /// `Same keys, own 'data_dir'. Takes over only if this broker stops answering and a witness still answers it.`
  String get sysStandbyNote {
    return Intl.message(
      'Same keys, own `data_dir`. Takes over only if this broker stops answering and a witness still answers it.',
      name: 'sysStandbyNote',
      desc: '',
      args: [],
    );
  }

  /// `Standby connected`
  String get sysStandbyConnected {
    return Intl.message(
      'Standby connected',
      name: 'sysStandbyConnected',
      desc: '',
      args: [],
    );
  }

  /// `Lag`
  String get sysLag {
    return Intl.message('Lag', name: 'sysLag', desc: '', args: []);
  }

  /// `Arbiter lease`
  String get sysArbiterLease {
    return Intl.message(
      'Arbiter lease',
      name: 'sysArbiterLease',
      desc: '',
      args: [],
    );
  }

  /// `Forks moved aside`
  String get sysForks {
    return Intl.message(
      'Forks moved aside',
      name: 'sysForks',
      desc: '',
      args: [],
    );
  }

  /// `records`
  String get sysRecords {
    return Intl.message('records', name: 'sysRecords', desc: '', args: []);
  }

  /// `s left`
  String get sysSecondsLeft {
    return Intl.message('s left', name: 'sysSecondsLeft', desc: '', args: []);
  }

  /// `since start`
  String get sysSinceStart {
    return Intl.message(
      'since start',
      name: 'sysSinceStart',
      desc: '',
      args: [],
    );
  }

  /// `follows this broker over the peer link`
  String get sysSubFollows {
    return Intl.message(
      'follows this broker over the peer link',
      name: 'sysSubFollows',
      desc: '',
      args: [],
    );
  }

  /// `the standby has every registry record`
  String get sysSubLagNone {
    return Intl.message(
      'the standby has every registry record',
      name: 'sysSubLagNone',
      desc: '',
      args: [],
    );
  }

  /// `not on the standby yet: a takeover now loses them`
  String get sysSubLag {
    return Intl.message(
      'not on the standby yet: a takeover now loses them',
      name: 'sysSubLag',
      desc: '',
      args: [],
    );
  }

  /// `renewed by the lease arbiter`
  String get sysSubLease {
    return Intl.message(
      'renewed by the lease arbiter',
      name: 'sysSubLease',
      desc: '',
      args: [],
    );
  }

  /// `renewing late: check the arbiter host`
  String get sysSubLeaseLate {
    return Intl.message(
      'renewing late: check the arbiter host',
      name: 'sysSubLeaseLate',
      desc: '',
      args: [],
    );
  }

  /// `no arbiter configured`
  String get sysSubNoArbiter {
    return Intl.message(
      'no arbiter configured',
      name: 'sysSubNoArbiter',
      desc: '',
      args: [],
    );
  }

  /// `no split since this broker started`
  String get sysSubForksNone {
    return Intl.message(
      'no split since this broker started',
      name: 'sysSubForksNone',
      desc: '',
      args: [],
    );
  }

  /// `after a healed split · audit standby_forked`
  String get sysSubForks {
    return Intl.message(
      'after a healed split · audit standby_forked',
      name: 'sysSubForks',
      desc: '',
      args: [],
    );
  }

  /// `The standby is behind and moved a fork aside`
  String get sysBannerBoth {
    return Intl.message(
      'The standby is behind and moved a fork aside',
      name: 'sysBannerBoth',
      desc: '',
      args: [],
    );
  }

  /// `The standby is behind`
  String get sysBannerBehind {
    return Intl.message(
      'The standby is behind',
      name: 'sysBannerBehind',
      desc: '',
      args: [],
    );
  }

  /// `The standby moved a fork aside`
  String get sysBannerFork {
    return Intl.message(
      'The standby moved a fork aside',
      name: 'sysBannerFork',
      desc: '',
      args: [],
    );
  }

  /// `{n} registry records are not on the standby yet: a takeover now would lose them.`
  String sysBannerLag(Object n) {
    return Intl.message(
      '$n registry records are not on the standby yet: a takeover now would lose them.',
      name: 'sysBannerLag',
      desc: '',
      args: [n],
    );
  }

  /// `Sets of records moved aside after both brokers were active (a healed split): {n}. The audit record 'standby_forked' says which.`
  String sysBannerForks(Object n) {
    return Intl.message(
      'Sets of records moved aside after both brokers were active (a healed split): $n. The audit record `standby_forked` says which.',
      name: 'sysBannerForks',
      desc: '',
      args: [n],
    );
  }

  /// `Open the audit record ›`
  String get sysOpenAuditRecord {
    return Intl.message(
      'Open the audit record ›',
      name: 'sysOpenAuditRecord',
      desc: '',
      args: [],
    );
  }

  /// `What the standby holds`
  String get sysHeld {
    return Intl.message(
      'What the standby holds',
      name: 'sysHeld',
      desc: '',
      args: [],
    );
  }

  /// `Control plane`
  String get sysHeldControl {
    return Intl.message(
      'Control plane',
      name: 'sysHeldControl',
      desc: '',
      args: [],
    );
  }

  /// `Registry, flow definitions and gateway users: the WAL records themselves, checked against the HMAC chain.`
  String get sysHeldControlNote {
    return Intl.message(
      'Registry, flow definitions and gateway users: the WAL records themselves, checked against the HMAC chain.',
      name: 'sysHeldControlNote',
      desc: '',
      args: [],
    );
  }

  /// `Secrets and link data`
  String get sysHeldSecrets {
    return Intl.message(
      'Secrets and link data',
      name: 'sysHeldSecrets',
      desc: '',
      args: [],
    );
  }

  /// `secrets.bin, link tokens, link data_dirs and packages: sealed parts of 1 MiB, files up to 64 MiB, removed when gone here.`
  String get sysHeldSecretsNote {
    return Intl.message(
      'secrets.bin, link tokens, link data_dirs and packages: sealed parts of 1 MiB, files up to 64 MiB, removed when gone here.',
      name: 'sysHeldSecretsNote',
      desc: '',
      args: [],
    );
  }

  /// `Broker storage`
  String get sysHeldStorage {
    return Intl.message(
      'Broker storage',
      name: 'sysHeldStorage',
      desc: '',
      args: [],
    );
  }

  /// `The storage change journal, applied into the standby’s own storage (full tree beyond 20,000 changes).`
  String get sysHeldStorageNote {
    return Intl.message(
      'The storage change journal, applied into the standby’s own storage (full tree beyond 20,000 changes).',
      name: 'sysHeldStorageNote',
      desc: '',
      args: [],
    );
  }

  /// `History`
  String get sysHeldHistory {
    return Intl.message('History', name: 'sysHeldHistory', desc: '', args: []);
  }

  /// `Every series’ rows from the change journal, written into the standby’s own day files.`
  String get sysHeldHistoryNote {
    return Intl.message(
      'Every series’ rows from the change journal, written into the standby’s own day files.',
      name: 'sysHeldHistoryNote',
      desc: '',
      args: [],
    );
  }

  /// `No standby is following this broker`
  String get sysNoStandbyTitle {
    return Intl.message(
      'No standby is following this broker',
      name: 'sysNoStandbyTitle',
      desc: '',
      args: [],
    );
  }

  /// `'sys/standby_connected' is 0. Either no warm standby is configured, or the one configured cannot reach this broker. If this host fails, the site stops until it is back; links on other machines walk to their next endpoint only if they have one.`
  String get sysNoStandbyBody {
    return Intl.message(
      '`sys/standby_connected` is 0. Either no warm standby is configured, or the one configured cannot reach this broker. If this host fails, the site stops until it is back; links on other machines walk to their next endpoint only if they have one.',
      name: 'sysNoStandbyBody',
      desc: '',
      args: [],
    );
  }

  /// `To add one (on the hosts, not in Studio)`
  String get sysNoStandbySteps {
    return Intl.message(
      'To add one (on the hosts, not in Studio)',
      name: 'sysNoStandbySteps',
      desc: '',
      args: [],
    );
  }

  /// `1. Copy the keys to the second host: 'wyrmd keys export' here, 'wyrmd keys import' there.`
  String get sysNoStandbyStep1 {
    return Intl.message(
      '1. Copy the keys to the second host: `wyrmd keys export` here, `wyrmd keys import` there.',
      name: 'sysNoStandbyStep1',
      desc: '',
      args: [],
    );
  }

  /// `2. In 'wyrmd.json5' on both hosts: '{standby}' and 'peers.listen'; a lease 'arbiter' on a third host is recommended.`
  String sysNoStandbyStep2(Object standby) {
    return Intl.message(
      '2. In `wyrmd.json5` on both hosts: `$standby` and `peers.listen`; a lease `arbiter` on a third host is recommended.',
      name: 'sysNoStandbyStep2',
      desc: '',
      args: [standby],
    );
  }

  /// `3. Start the second host; this tab shows it within a second.`
  String get sysNoStandbyStep3 {
    return Intl.message(
      '3. Start the second host; this tab shows it within a second.',
      name: 'sysNoStandbyStep3',
      desc: '',
      args: [],
    );
  }

  /// `Guide: docs/operations.md › Warm standby ›`
  String get sysGuideLink {
    return Intl.message(
      'Guide: docs/operations.md › Warm standby ›',
      name: 'sysGuideLink',
      desc: '',
      args: [],
    );
  }

  /// `Link to the guide copied: {url}`
  String sysGuideCopied(Object url) {
    return Intl.message(
      'Link to the guide copied: $url',
      name: 'sysGuideCopied',
      desc: '',
      args: [url],
    );
  }

  /// `Source`
  String get sysSource {
    return Intl.message('Source', name: 'sysSource', desc: '', args: []);
  }

  /// `broker (all)`
  String get sysBrokerAll {
    return Intl.message(
      'broker (all)',
      name: 'sysBrokerAll',
      desc: '',
      args: [],
    );
  }

  /// `link: {id}`
  String sysLinkSource(Object id) {
    return Intl.message(
      'link: $id',
      name: 'sysLinkSource',
      desc: '',
      args: [id],
    );
  }

  /// `Level and more severe`
  String get sysLevelMore {
    return Intl.message(
      'Level and more severe',
      name: 'sysLevelMore',
      desc: '',
      args: [],
    );
  }

  /// `Filter`
  String get sysFilter {
    return Intl.message('Filter', name: 'sysFilter', desc: '', args: []);
  }

  /// `text in the target or message`
  String get sysFilterHint {
    return Intl.message(
      'text in the target or message',
      name: 'sysFilterHint',
      desc: '',
      args: [],
    );
  }

  /// `Lines`
  String get sysLines {
    return Intl.message('Lines', name: 'sysLines', desc: '', args: []);
  }

  /// `every 5 s`
  String get sysEvery5s {
    return Intl.message('every 5 s', name: 'sysEvery5s', desc: '', args: []);
  }

  /// `Get log`
  String get sysGetLog {
    return Intl.message('Get log', name: 'sysGetLog', desc: '', args: []);
  }

  /// `{n} lines from the broker's ring · newest first · 'sys/~act/get_log'`
  String sysLogSummary(Object n) {
    return Intl.message(
      '$n lines from the broker\'s ring · newest first · `sys/~act/get_log`',
      name: 'sysLogSummary',
      desc: '',
      args: [n],
    );
  }

  /// `'sys/~act/get_log' · config`
  String get sysLogSummaryNone {
    return Intl.message(
      '`sys/~act/get_log` · config',
      name: 'sysLogSummaryNone',
      desc: '',
      args: [],
    );
  }

  /// `Copy`
  String get sysCopy {
    return Intl.message('Copy', name: 'sysCopy', desc: '', args: []);
  }

  /// `Save as .log`
  String get sysSaveLog {
    return Intl.message('Save as .log', name: 'sysSaveLog', desc: '', args: []);
  }

  /// `No lines at this level.`
  String get sysNoLines {
    return Intl.message(
      'No lines at this level.',
      name: 'sysNoLines',
      desc: '',
      args: [],
    );
  }

  /// `The answer is not a log ({detail}).`
  String sysLogInvalid(String detail) {
    return Intl.message(
      'The answer is not a log ($detail).',
      name: 'sysLogInvalid',
      desc: '',
      args: [detail],
    );
  }

  /// `Around (UTC)`
  String get sysAround {
    return Intl.message('Around (UTC)', name: 'sysAround', desc: '', args: []);
  }

  /// `hh:mm:ss`
  String get sysAroundHint {
    return Intl.message('hh:mm:ss', name: 'sysAroundHint', desc: '', args: []);
  }

  /// `Show every time`
  String get sysAroundClear {
    return Intl.message(
      'Show every time',
      name: 'sysAroundClear',
      desc: '',
      args: [],
    );
  }

  /// `Type a time as hh:mm or hh:mm:ss.`
  String get sysAroundBad {
    return Intl.message(
      'Type a time as hh:mm or hh:mm:ss.',
      name: 'sysAroundBad',
      desc: '',
      args: [],
    );
  }

  /// `{n} of {m} lines within 2 min of {time} UTC · newest first · 'sys/~act/get_log'`
  String sysLogSummaryAround(int n, int m, String time) {
    return Intl.message(
      '$n of $m lines within 2 min of $time UTC · newest first · `sys/~act/get_log`',
      name: 'sysLogSummaryAround',
      desc: '',
      args: [n, m, time],
    );
  }

  /// `None of the newest {m} lines is within 2 min of {time} UTC. Ask for more lines, or clear the time.`
  String sysNoLinesAround(int m, String time) {
    return Intl.message(
      'None of the newest $m lines is within 2 min of $time UTC. Ask for more lines, or clear the time.',
      name: 'sysNoLinesAround',
      desc: '',
      args: [m, time],
    );
  }

  /// `The log is read with config on sys.`
  String get sysLogNeedsConfig {
    return Intl.message(
      'The log is read with config on sys.',
      name: 'sysLogNeedsConfig',
      desc: '',
      args: [],
    );
  }

  /// `Lines copied: {n}`
  String sysLogCopied(Object n) {
    return Intl.message(
      'Lines copied: $n',
      name: 'sysLogCopied',
      desc: '',
      args: [n],
    );
  }

  /// `Saved {path}`
  String sysLogSaved(Object path) {
    return Intl.message(
      'Saved $path',
      name: 'sysLogSaved',
      desc: '',
      args: [path],
    );
  }

  /// `Cannot save the log`
  String get sysLogNotSaved {
    return Intl.message(
      'Cannot save the log',
      name: 'sysLogNotSaved',
      desc: '',
      args: [],
    );
  }

  /// `The disk is full.`
  String get sysWriteNoRoom {
    return Intl.message(
      'The disk is full.',
      name: 'sysWriteNoRoom',
      desc: '',
      args: [],
    );
  }

  /// `The system does not let Studio write there.`
  String get sysWriteNoAccess {
    return Intl.message(
      'The system does not let Studio write there.',
      name: 'sysWriteNoAccess',
      desc: '',
      args: [],
    );
  }

  /// `The system did not write the file. The log of Studio says why.`
  String get sysWriteFailed {
    return Intl.message(
      'The system did not write the file. The log of Studio says why.',
      name: 'sysWriteFailed',
      desc: '',
      args: [],
    );
  }

  /// `Broker log level`
  String get sysBrokerLogLevel {
    return Intl.message(
      'Broker log level',
      name: 'sysBrokerLogLevel',
      desc: '',
      args: [],
    );
  }

  /// `Staged in Review and apply; once applied it takes effect at once, no restart, and replaces 'RUST_LOG'. Zenoh stays at warn below trace. Values and tokens are never logged below trace. A link's own level: Links › the link › Log.`
  String get sysLogLevelNote {
    return Intl.message(
      'Staged in Review and apply; once applied it takes effect at once, no restart, and replaces `RUST_LOG`. Zenoh stays at warn below trace. Values and tokens are never logged below trace. A link\'s own level: Links › the link › Log.',
      name: 'sysLogLevelNote',
      desc: '',
      args: [],
    );
  }

  /// `Disconnected links`
  String get sysStale {
    return Intl.message(
      'Disconnected links',
      name: 'sysStale',
      desc: '',
      args: [],
    );
  }

  /// `Links admitted at runtime that run on other machines and are not connected now. Clearing removes them from the registry; their ids are retired and cannot be used again.`
  String get sysStaleNote {
    return Intl.message(
      'Links admitted at runtime that run on other machines and are not connected now. Clearing removes them from the registry; their ids are retired and cannot be used again.',
      name: 'sysStaleNote',
      desc: '',
      args: [],
    );
  }

  /// `external · CN {cn}`
  String sysStaleRow(Object cn) {
    return Intl.message(
      'external · CN $cn',
      name: 'sysStaleRow',
      desc: '',
      args: [cn],
    );
  }

  /// `not connected`
  String get sysNotConnected {
    return Intl.message(
      'not connected',
      name: 'sysNotConnected',
      desc: '',
      args: [],
    );
  }

  /// `No disconnected links.`
  String get sysNoStale {
    return Intl.message(
      'No disconnected links.',
      name: 'sysNoStale',
      desc: '',
      args: [],
    );
  }

  /// `Clear disconnected links ({n})…`
  String sysClear(Object n) {
    return Intl.message(
      'Clear disconnected links ($n)…',
      name: 'sysClear',
      desc: '',
      args: [n],
    );
  }

  /// `Clear {n} disconnected links…`
  String sysClearBoard(Object n) {
    return Intl.message(
      'Clear $n disconnected links…',
      name: 'sysClearBoard',
      desc: '',
      args: [n],
    );
  }

  /// `Clear 1 disconnected link…`
  String get sysClearOne {
    return Intl.message(
      'Clear 1 disconnected link…',
      name: 'sysClearOne',
      desc: '',
      args: [],
    );
  }

  /// `Clear disconnected links…`
  String get sysClearNone {
    return Intl.message(
      'Clear disconnected links…',
      name: 'sysClearNone',
      desc: '',
      args: [],
    );
  }

  /// `No disconnected links to clear`
  String get sysNothingToClear {
    return Intl.message(
      'No disconnected links to clear',
      name: 'sysNothingToClear',
      desc: '',
      args: [],
    );
  }

  /// `'sys/~act/clear_conns' · config · asks before it runs`
  String get sysClearFooter {
    return Intl.message(
      '`sys/~act/clear_conns` · config · asks before it runs',
      name: 'sysClearFooter',
      desc: '',
      args: [],
    );
  }

  /// `Clear these disconnected links?`
  String get sysClearAsk {
    return Intl.message(
      'Clear these disconnected links?',
      name: 'sysClearAsk',
      desc: '',
      args: [],
    );
  }

  /// `{ids}\n\nTheir ids are retired and cannot be used again.`
  String sysClearAskBody(Object ids) {
    return Intl.message(
      '$ids\n\nTheir ids are retired and cannot be used again.',
      name: 'sysClearAskBody',
      desc: '',
      args: [ids],
    );
  }

  /// `Clear`
  String get sysClearConfirm {
    return Intl.message('Clear', name: 'sysClearConfirm', desc: '', args: []);
  }

  /// `Removed: {ids}`
  String sysCleared(Object ids) {
    return Intl.message(
      'Removed: $ids',
      name: 'sysCleared',
      desc: '',
      args: [ids],
    );
  }

  /// `The broker removed no link.`
  String get sysClearedNone {
    return Intl.message(
      'The broker removed no link.',
      name: 'sysClearedNone',
      desc: '',
      args: [],
    );
  }

  /// `Device profiles`
  String get sysProfiles {
    return Intl.message(
      'Device profiles',
      name: 'sysProfiles',
      desc: '',
      args: [],
    );
  }

  /// `Models served as 'pub/<vendor>:<model>': points, units and ranges that links and the assistant inherit.`
  String get sysProfilesNote {
    return Intl.message(
      'Models served as `pub/<vendor>:<model>`: points, units and ranges that links and the assistant inherit.',
      name: 'sysProfilesNote',
      desc: '',
      args: [],
    );
  }

  /// `Put profile…`
  String get sysPutProfile {
    return Intl.message(
      'Put profile…',
      name: 'sysPutProfile',
      desc: '',
      args: [],
    );
  }

  /// `Remove`
  String get sysRemove {
    return Intl.message('Remove', name: 'sysRemove', desc: '', args: []);
  }

  /// `Remove profile {name}`
  String sysRemoveProfile(Object name) {
    return Intl.message(
      'Remove profile $name',
      name: 'sysRemoveProfile',
      desc: '',
      args: [name],
    );
  }

  /// `The broker stops serving pub/{name} and records it in the audit journal (profile_remove).`
  String sysRemoveProfileAsk(Object name) {
    return Intl.message(
      'The broker stops serving pub/$name and records it in the audit journal (profile_remove).',
      name: 'sysRemoveProfileAsk',
      desc: '',
      args: [name],
    );
  }

  /// `No profiles.`
  String get sysNoProfiles {
    return Intl.message(
      'No profiles.',
      name: 'sysNoProfiles',
      desc: '',
      args: [],
    );
  }

  /// `This broker does not list its profiles through the gateway ({reason}). You can still put one; it is then served at pub/<name>.`
  String sysProfilesUnlisted(Object reason) {
    return Intl.message(
      'This broker does not list its profiles through the gateway ($reason). You can still put one; it is then served at pub/<name>.',
      name: 'sysProfilesUnlisted',
      desc: '',
      args: [reason],
    );
  }

  /// `'sys/profiles' › Put Profile, Remove Profile · config`
  String get sysProfilesFooter {
    return Intl.message(
      '`sys/profiles` › Put Profile, Remove Profile · config',
      name: 'sysProfilesFooter',
      desc: '',
      args: [],
    );
  }

  /// `Name`
  String get sysProfileName {
    return Intl.message('Name', name: 'sysProfileName', desc: '', args: []);
  }

  /// `<vendor>:<model>`
  String get sysProfileNameHint {
    return Intl.message(
      '<vendor>:<model>',
      name: 'sysProfileNameHint',
      desc: '',
      args: [],
    );
  }

  /// `File {name}. A .cbor file is sent as it is; a JSON file is encoded first.`
  String sysProfileFile(Object name) {
    return Intl.message(
      'File $name. A .cbor file is sent as it is; a JSON file is encoded first.',
      name: 'sysProfileFile',
      desc: '',
      args: [name],
    );
  }

  /// `Put profile`
  String get sysPut {
    return Intl.message('Put profile', name: 'sysPut', desc: '', args: []);
  }

  /// `Profile {name} put`
  String sysProfilePut(Object name) {
    return Intl.message(
      'Profile $name put',
      name: 'sysProfilePut',
      desc: '',
      args: [name],
    );
  }

  /// `Profile {name} removed`
  String sysProfileRemoved(Object name) {
    return Intl.message(
      'Profile $name removed',
      name: 'sysProfileRemoved',
      desc: '',
      args: [name],
    );
  }

  /// `Back up and restore`
  String get sysBackup {
    return Intl.message(
      'Back up and restore',
      name: 'sysBackup',
      desc: '',
      args: [],
    );
  }

  /// `Everything the broker owns is in its 'data_dir' (here {size}). Studio does not take backups: they hold the site's keys and are made on the host. The steps, ready to copy:`
  String sysBackupNote(Object size) {
    return Intl.message(
      'Everything the broker owns is in its `data_dir` (here $size). Studio does not take backups: they hold the site\'s keys and are made on the host. The steps, ready to copy:',
      name: 'sysBackupNote',
      desc: '',
      args: [size],
    );
  }

  /// `Everything the broker owns is in its 'data_dir'. Studio does not take backups: they hold the site's keys and are made on the host. The steps, ready to copy:`
  String get sysBackupNoteNoSize {
    return Intl.message(
      'Everything the broker owns is in its `data_dir`. Studio does not take backups: they hold the site\'s keys and are made on the host. The steps, ready to copy:',
      name: 'sysBackupNoteNoSize',
      desc: '',
      args: [],
    );
  }

  /// `Back up (broker stopped)`
  String get sysCmdBackup {
    return Intl.message(
      'Back up (broker stopped)',
      name: 'sysCmdBackup',
      desc: '',
      args: [],
    );
  }

  /// `Consistent and simplest. With a filesystem snapshot (LVM, btrfs, ZFS) the broker can keep running.`
  String get sysCmdBackupNote {
    return Intl.message(
      'Consistent and simplest. With a filesystem snapshot (LVM, btrfs, ZFS) the broker can keep running.',
      name: 'sysCmdBackupNote',
      desc: '',
      args: [],
    );
  }

  /// `Check a copy`
  String get sysCmdVerify {
    return Intl.message(
      'Check a copy',
      name: 'sysCmdVerify',
      desc: '',
      args: [],
    );
  }

  /// `Checks every control-plane store offline: CRC, HMAC chain, anchors. Run it on the restored data_dir before a start.`
  String get sysCmdVerifyNote {
    return Intl.message(
      'Checks every control-plane store offline: CRC, HMAC chain, anchors. Run it on the restored data_dir before a start.',
      name: 'sysCmdVerifyNote',
      desc: '',
      args: [],
    );
  }

  /// `Before a restart with a changed file`
  String get sysCmdCheck {
    return Intl.message(
      'Before a restart with a changed file',
      name: 'sysCmdCheck',
      desc: '',
      args: [],
    );
  }

  /// `The configuration parses and validates; exit code 1 otherwise.`
  String get sysCmdCheckNote {
    return Intl.message(
      'The configuration parses and validates; exit code 1 otherwise.',
      name: 'sysCmdCheckNote',
      desc: '',
      args: [],
    );
  }

  /// `Copy: {title}`
  String sysCopyCommand(Object title) {
    return Intl.message(
      'Copy: $title',
      name: 'sysCopyCommand',
      desc: '',
      args: [title],
    );
  }

  /// `Commands copied`
  String get sysCommandCopied {
    return Intl.message(
      'Commands copied',
      name: 'sysCommandCopied',
      desc: '',
      args: [],
    );
  }

  /// `A backup holds the site CA and the gateway key: whoever reads it is an administrator. Encrypt it and keep it where only the broker's administrators can read it.`
  String get sysBackupWarning {
    return Intl.message(
      'A backup holds the site CA and the gateway key: whoever reads it is an administrator. Encrypt it and keep it where only the broker\'s administrators can read it.',
      name: 'sysBackupWarning',
      desc: '',
      args: [],
    );
  }

  /// `Also broker settings, kept where they are used:`
  String get sysElsewhere {
    return Intl.message(
      'Also broker settings, kept where they are used:',
      name: 'sysElsewhere',
      desc: '',
      args: [],
    );
  }

  /// `Admission of new links › Links › Quarantine`
  String get sysElsewhereLinks {
    return Intl.message(
      'Admission of new links › Links › Quarantine',
      name: 'sysElsewhereLinks',
      desc: '',
      args: [],
    );
  }

  /// `Tokens for sites below › Sites`
  String get sysElsewhereSites {
    return Intl.message(
      'Tokens for sites below › Sites',
      name: 'sysElsewhereSites',
      desc: '',
      args: [],
    );
  }

  /// `Roles and grants › Access`
  String get sysElsewhereAccess {
    return Intl.message(
      'Roles and grants › Access',
      name: 'sysElsewhereAccess',
      desc: '',
      args: [],
    );
  }

  /// `Retention and purge › History`
  String get sysElsewhereHistory {
    return Intl.message(
      'Retention and purge › History',
      name: 'sysElsewhereHistory',
      desc: '',
      args: [],
    );
  }

  /// `Needs a look · {n}`
  String sysNeedsLook(Object n) {
    return Intl.message(
      'Needs a look · $n',
      name: 'sysNeedsLook',
      desc: '',
      args: [n],
    );
  }

  /// `From the broker's own values. Each opens the screen where it is fixed.`
  String get sysNeedsLookNote {
    return Intl.message(
      'From the broker\'s own values. Each opens the screen where it is fixed.',
      name: 'sysNeedsLookNote',
      desc: '',
      args: [],
    );
  }

  /// `Nothing needs a look.`
  String get sysNothing {
    return Intl.message(
      'Nothing needs a look.',
      name: 'sysNothing',
      desc: '',
      args: [],
    );
  }

  /// `This broker`
  String get sysThisBroker {
    return Intl.message(
      'This broker',
      name: 'sysThisBroker',
      desc: '',
      args: [],
    );
  }

  /// `Site`
  String get sysFactSite {
    return Intl.message('Site', name: 'sysFactSite', desc: '', args: []);
  }

  /// `Liveliness`
  String get sysFactLiveliness {
    return Intl.message(
      'Liveliness',
      name: 'sysFactLiveliness',
      desc: '',
      args: [],
    );
  }

  /// `Standby is {n} records behind`
  String sysAttnBehind(Object n) {
    return Intl.message(
      'Standby is $n records behind',
      name: 'sysAttnBehind',
      desc: '',
      args: [n],
    );
  }

  /// `The standby moved a fork aside`
  String get sysAttnFork {
    return Intl.message(
      'The standby moved a fork aside',
      name: 'sysAttnFork',
      desc: '',
      args: [],
    );
  }

  /// `Forks moved aside after a split: {n}`
  String sysAttnBehindDetail(Object n) {
    return Intl.message(
      'Forks moved aside after a split: $n',
      name: 'sysAttnBehindDetail',
      desc: '',
      args: [n],
    );
  }

  /// `standby_lag is above 0: a takeover now loses records`
  String get sysAttnBehindPlain {
    return Intl.message(
      'standby_lag is above 0: a takeover now loses records',
      name: 'sysAttnBehindPlain',
      desc: '',
      args: [],
    );
  }

  /// `Open Availability ›`
  String get sysAttnOpenAvail {
    return Intl.message(
      'Open Availability ›',
      name: 'sysAttnOpenAvail',
      desc: '',
      args: [],
    );
  }

  /// `{id} failed`
  String sysAttnLinkFailed(Object id) {
    return Intl.message(
      '$id failed',
      name: 'sysAttnLinkFailed',
      desc: '',
      args: [id],
    );
  }

  /// `sys/links/{id}/state is failed; its log says why`
  String sysAttnLinkDetail(Object id) {
    return Intl.message(
      'sys/links/$id/state is failed; its log says why',
      name: 'sysAttnLinkDetail',
      desc: '',
      args: [id],
    );
  }

  /// `Open in Links ›`
  String get sysAttnOpenLinks {
    return Intl.message(
      'Open in Links ›',
      name: 'sysAttnOpenLinks',
      desc: '',
      args: [],
    );
  }

  /// `{cn} waits in quarantine`
  String sysAttnQuarantine(Object cn) {
    return Intl.message(
      '$cn waits in quarantine',
      name: 'sysAttnQuarantine',
      desc: '',
      args: [cn],
    );
  }

  /// `Unknown certificate CN {cn} since {t}`
  String sysAttnQuarantineSince(Object cn, Object t) {
    return Intl.message(
      'Unknown certificate CN $cn since $t',
      name: 'sysAttnQuarantineSince',
      desc: '',
      args: [cn, t],
    );
  }

  /// `Unknown certificate CN {cn}`
  String sysAttnQuarantineDetail(Object cn) {
    return Intl.message(
      'Unknown certificate CN $cn',
      name: 'sysAttnQuarantineDetail',
      desc: '',
      args: [cn],
    );
  }

  /// `Open Quarantine ›`
  String get sysAttnOpenQuarantine {
    return Intl.message(
      'Open Quarantine ›',
      name: 'sysAttnOpenQuarantine',
      desc: '',
      args: [],
    );
  }

  /// `{site} waits for Authorize`
  String sysAttnBroker(Object site) {
    return Intl.message(
      '$site waits for Authorize',
      name: 'sysAttnBroker',
      desc: '',
      args: [site],
    );
  }

  /// `A downstream broker that relays sites: {n}`
  String sysAttnBrokerRelays(Object n) {
    return Intl.message(
      'A downstream broker that relays sites: $n',
      name: 'sysAttnBrokerRelays',
      desc: '',
      args: [n],
    );
  }

  /// `A downstream broker`
  String get sysAttnBrokerPlain {
    return Intl.message(
      'A downstream broker',
      name: 'sysAttnBrokerPlain',
      desc: '',
      args: [],
    );
  }

  /// `Open in Sites ›`
  String get sysAttnOpenSites {
    return Intl.message(
      'Open in Sites ›',
      name: 'sysAttnOpenSites',
      desc: '',
      args: [],
    );
  }

  /// `ACL denials grew by {n}`
  String sysAttnAcl(Object n) {
    return Intl.message(
      'ACL denials grew by $n',
      name: 'sysAttnAcl',
      desc: '',
      args: [n],
    );
  }

  /// `acl_denied was {from} when this screen was last shown`
  String sysAttnAclDetail(Object from) {
    return Intl.message(
      'acl_denied was $from when this screen was last shown',
      name: 'sysAttnAclDetail',
      desc: '',
      args: [from],
    );
  }

  /// `Open Audit ›`
  String get sysAttnOpenAudit {
    return Intl.message(
      'Open Audit ›',
      name: 'sysAttnOpenAudit',
      desc: '',
      args: [],
    );
  }

  /// `No standby follows this broker`
  String get sysAttnNoStandby {
    return Intl.message(
      'No standby follows this broker',
      name: 'sysAttnNoStandby',
      desc: '',
      args: [],
    );
  }

  /// `standby_connected is 0`
  String get sysAttnNoStandbyDetail {
    return Intl.message(
      'standby_connected is 0',
      name: 'sysAttnNoStandbyDetail',
      desc: '',
      args: [],
    );
  }

  /// `Nothing to show here.`
  String get treeEmpty {
    return Intl.message(
      'Nothing to show here.',
      name: 'treeEmpty',
      desc: '',
      args: [],
    );
  }

  /// `Reading the tree…`
  String get treeLoading {
    return Intl.message(
      'Reading the tree…',
      name: 'treeLoading',
      desc: '',
      args: [],
    );
  }

  /// `Read`
  String get dropRead {
    return Intl.message('Read', name: 'dropRead', desc: '', args: []);
  }

  /// `Write`
  String get dropWrite {
    return Intl.message('Write', name: 'dropWrite', desc: '', args: []);
  }

  /// `This flow`
  String get myBlocksThisFlow {
    return Intl.message(
      'This flow',
      name: 'myBlocksThisFlow',
      desc: '',
      args: [],
    );
  }

  /// `Site library`
  String get myBlocksLibrary {
    return Intl.message(
      'Site library',
      name: 'myBlocksLibrary',
      desc: '',
      args: [],
    );
  }

  /// `No custom blocks yet. Select blocks on the canvas and choose Create custom block… in their menu.`
  String get myBlocksEmpty {
    return Intl.message(
      'No custom blocks yet. Select blocks on the canvas and choose Create custom block… in their menu.',
      name: 'myBlocksEmpty',
      desc: '',
      args: [],
    );
  }

  /// `This broker has no custom blocks: its flow engine is older than ADR 0040.`
  String get myBlocksOff {
    return Intl.message(
      'This broker has no custom blocks: its flow engine is older than ADR 0040.',
      name: 'myBlocksOff',
      desc: '',
      args: [],
    );
  }

  /// `Save to library`
  String get mbSave {
    return Intl.message('Save to library', name: 'mbSave', desc: '', args: []);
  }

  /// `Rename`
  String get mbRename {
    return Intl.message('Rename', name: 'mbRename', desc: '', args: []);
  }

  /// `Delete`
  String get mbDelete {
    return Intl.message('Delete', name: 'mbDelete', desc: '', args: []);
  }

  /// `Update from library`
  String get mbUpdate {
    return Intl.message(
      'Update from library',
      name: 'mbUpdate',
      desc: '',
      args: [],
    );
  }

  /// `Edit custom block`
  String get mbEdit {
    return Intl.message(
      'Edit custom block',
      name: 'mbEdit',
      desc: '',
      args: [],
    );
  }

  /// `Delete from library`
  String get mbRemoveLibrary {
    return Intl.message(
      'Delete from library',
      name: 'mbRemoveLibrary',
      desc: '',
      args: [],
    );
  }

  /// `{n, plural, =1{1 instance uses it} other{{n} instances use it}}`
  String mbInUse(int n) {
    return Intl.plural(
      n,
      one: '1 instance uses it',
      other: '$n instances use it',
      name: 'mbInUse',
      desc: '',
      args: [n],
    );
  }

  /// `The flow has the library's version`
  String get mbSameVersion {
    return Intl.message(
      'The flow has the library\'s version',
      name: 'mbSameVersion',
      desc: '',
      args: [],
    );
  }

  /// `Waiting for the library to answer`
  String get mbLibraryBusy {
    return Intl.message(
      'Waiting for the library to answer',
      name: 'mbLibraryBusy',
      desc: '',
      args: [],
    );
  }

  /// `The library has no block of this name`
  String get mbNotInLibrary {
    return Intl.message(
      'The library has no block of this name',
      name: 'mbNotInLibrary',
      desc: '',
      args: [],
    );
  }

  /// `Go back to the flow first`
  String get mbBackFirst {
    return Intl.message(
      'Go back to the flow first',
      name: 'mbBackFirst',
      desc: '',
      args: [],
    );
  }

  /// `A block cannot contain itself`
  String get mbInsideItself {
    return Intl.message(
      'A block cannot contain itself',
      name: 'mbInsideItself',
      desc: '',
      args: [],
    );
  }

  /// `{n} used`
  String mbUsed(int n) {
    return Intl.message('$n used', name: 'mbUsed', desc: '', args: [n]);
  }

  /// `v{n}`
  String mbVersion(int n) {
    return Intl.message('v$n', name: 'mbVersion', desc: '', args: [n]);
  }

  /// `library v{n}`
  String mbUpdateTo(int n) {
    return Intl.message('library v$n', name: 'mbUpdateTo', desc: '', args: [n]);
  }

  /// `Set inside its block only: nothing outside binds this input`
  String get fieldReadOnlyInput {
    return Intl.message(
      'Set inside its block only: nothing outside binds this input',
      name: 'fieldReadOnlyInput',
      desc: '',
      args: [],
    );
  }

  /// `Open inside`
  String get openInside {
    return Intl.message('Open inside', name: 'openInside', desc: '', args: []);
  }

  /// `My block`
  String get kindMyBlock {
    return Intl.message('My block', name: 'kindMyBlock', desc: '', args: []);
  }

  /// `Custom block`
  String get kindBlockPorts {
    return Intl.message(
      'Custom block',
      name: 'kindBlockPorts',
      desc: '',
      args: [],
    );
  }

  /// `Inputs`
  String get blockInputs {
    return Intl.message('Inputs', name: 'blockInputs', desc: '', args: []);
  }

  /// `Outputs`
  String get blockOutputs {
    return Intl.message('Outputs', name: 'blockOutputs', desc: '', args: []);
  }

  /// `What the block takes. Drag from an input to every inner field it feeds; type its default here. + adds an input.`
  String get noteBlockInputs {
    return Intl.message(
      'What the block takes. Drag from an input to every inner field it feeds; type its default here. + adds an input.',
      name: 'noteBlockInputs',
      desc: '',
      args: [],
    );
  }

  /// `What the block gives. Drag an inner output onto each. + adds an output.`
  String get noteBlockOutputs {
    return Intl.message(
      'What the block gives. Drag an inner output onto each. + adds an output.',
      name: 'noteBlockOutputs',
      desc: '',
      args: [],
    );
  }

  /// `{n, plural, =1{1 port} other{{n} ports}}`
  String portsCount(int n) {
    return Intl.plural(
      n,
      one: '1 port',
      other: '$n ports',
      name: 'portsCount',
      desc: '',
      args: [n],
    );
  }

  /// `Add a port`
  String get addPort {
    return Intl.message('Add a port', name: 'addPort', desc: '', args: []);
  }

  /// `Remove the last port`
  String get removePort {
    return Intl.message(
      'Remove the last port',
      name: 'removePort',
      desc: '',
      args: [],
    );
  }

  /// `Back`
  String get flowBack {
    return Intl.message('Back', name: 'flowBack', desc: '', args: []);
  }

  /// `{n, plural, =0{no instance in this flow} =1{1 instance in this flow} other{{n} instances in this flow}} · a change here changes them all`
  String instancesInFlow(int n) {
    return Intl.message(
      '${Intl.plural(n, zero: 'no instance in this flow', one: '1 instance in this flow', other: '$n instances in this flow')} · a change here changes them all',
      name: 'instancesInFlow',
      desc: '',
      args: [n],
    );
  }

  /// `Go back to the flow to deploy`
  String get deployInside {
    return Intl.message(
      'Go back to the flow to deploy',
      name: 'deployInside',
      desc: '',
      args: [],
    );
  }

  /// `Create custom block`
  String get cbTitle {
    return Intl.message(
      'Create custom block',
      name: 'cbTitle',
      desc: '',
      args: [],
    );
  }

  /// `{n, plural, =1{1 block becomes} other{{n} blocks become}} one block of this flow. Wires that cross its edge become its inputs and outputs.`
  String cbNote(int n) {
    return Intl.message(
      '${Intl.plural(n, one: '1 block becomes', other: '$n blocks become')} one block of this flow. Wires that cross its edge become its inputs and outputs.',
      name: 'cbNote',
      desc: '',
      args: [n],
    );
  }

  /// `Name`
  String get cbName {
    return Intl.message('Name', name: 'cbName', desc: '', args: []);
  }

  /// `Description`
  String get cbDescription {
    return Intl.message(
      'Description',
      name: 'cbDescription',
      desc: '',
      args: [],
    );
  }

  /// `Inputs`
  String get cbInputs {
    return Intl.message('Inputs', name: 'cbInputs', desc: '', args: []);
  }

  /// `Outputs`
  String get cbOutputs {
    return Intl.message('Outputs', name: 'cbOutputs', desc: '', args: []);
  }

  /// `default`
  String get cbDefault {
    return Intl.message('default', name: 'cbDefault', desc: '', args: []);
  }

  /// `none`
  String get cbNone {
    return Intl.message('none', name: 'cbNone', desc: '', args: []);
  }

  /// `Create`
  String get cbCreate {
    return Intl.message('Create', name: 'cbCreate', desc: '', args: []);
  }

  /// `A name has letters, digits and _ only`
  String get cbBadName {
    return Intl.message(
      'A name has letters, digits and _ only',
      name: 'cbBadName',
      desc: '',
      args: [],
    );
  }

  /// `This flow already has a block of this name`
  String get cbTaken {
    return Intl.message(
      'This flow already has a block of this name',
      name: 'cbTaken',
      desc: '',
      args: [],
    );
  }

  /// `A port's name has letters, digits and _ only`
  String get cbBadPort {
    return Intl.message(
      'A port\'s name has letters, digits and _ only',
      name: 'cbBadPort',
      desc: '',
      args: [],
    );
  }

  /// `Two ports have the same name`
  String get cbDuplicate {
    return Intl.message(
      'Two ports have the same name',
      name: 'cbDuplicate',
      desc: '',
      args: [],
    );
  }

  /// `At most 64 blocks, and 64 inputs and 64 outputs each`
  String get cbLimit {
    return Intl.message(
      'At most 64 blocks, and 64 inputs and 64 outputs each',
      name: 'cbLimit',
      desc: '',
      args: [],
    );
  }

  /// `This broker has no custom blocks (its flow engine is older than ADR 0040)`
  String get fmNeedsBroker {
    return Intl.message(
      'This broker has no custom blocks (its flow engine is older than ADR 0040)',
      name: 'fmNeedsBroker',
      desc: '',
      args: [],
    );
  }

  /// `Not a custom block`
  String get fmNotCustom {
    return Intl.message(
      'Not a custom block',
      name: 'fmNotCustom',
      desc: '',
      args: [],
    );
  }

  /// `This block may read keys under`
  String get scopeTitle {
    return Intl.message(
      'This block may read keys under',
      name: 'scopeTitle',
      desc: '',
      args: [],
    );
  }

  /// `A key that comes on the wire is read only inside this scope. Whoever deploys must be able to read all of it.`
  String get scopeNote {
    return Intl.message(
      'A key that comes on the wire is read only inside this scope. Whoever deploys must be able to read all of it.',
      name: 'scopeNote',
      desc: '',
      args: [],
    );
  }

  /// `Edit the scope`
  String get scopeEdit {
    return Intl.message(
      'Edit the scope',
      name: 'scopeEdit',
      desc: '',
      args: [],
    );
  }

  /// `Type a scope: a key from a wire needs one`
  String get scopeEmpty {
    return Intl.message(
      'Type a scope: a key from a wire needs one',
      name: 'scopeEmpty',
      desc: '',
      args: [],
    );
  }

  /// `A scope starts with downstream, dataflows or storage`
  String get scopeSection {
    return Intl.message(
      'A scope starts with downstream, dataflows or storage',
      name: 'scopeSection',
      desc: '',
      args: [],
    );
  }

  /// `A scope lies in this site`
  String get scopeOtherSite {
    return Intl.message(
      'A scope lies in this site',
      name: 'scopeOtherSite',
      desc: '',
      args: [],
    );
  }

  /// `Not a key expression: segments of letters, digits, _ . - or * and **`
  String get scopeSegment {
    return Intl.message(
      'Not a key expression: segments of letters, digits, _ . - or * and **',
      name: 'scopeSegment',
      desc: '',
      args: [],
    );
  }

  /// `This broker cannot bind {field} (its flow engine is older than ADR 0040)`
  String refuseNeedsBroker(String field) {
    return Intl.message(
      'This broker cannot bind $field (its flow engine is older than ADR 0040)',
      name: 'refuseNeedsBroker',
      desc: '',
      args: [field],
    );
  }

  /// `Target`
  String get grpTarget {
    return Intl.message('Target', name: 'grpTarget', desc: '', args: []);
  }

  /// `Arguments`
  String get grpArguments {
    return Intl.message('Arguments', name: 'grpArguments', desc: '', args: []);
  }

  /// `Behaviour`
  String get grpBehaviour {
    return Intl.message('Behaviour', name: 'grpBehaviour', desc: '', args: []);
  }

  /// `Events`
  String get grpEvents {
    return Intl.message('Events', name: 'grpEvents', desc: '', args: []);
  }

  /// `State`
  String get grpState {
    return Intl.message('State', name: 'grpState', desc: '', args: []);
  }

  /// `Run`
  String get runBlock {
    return Intl.message('Run', name: 'runBlock', desc: '', args: []);
  }

  /// `This broker has no trigger action (its flow engine is older than ADR 0040)`
  String get runNoBroker {
    return Intl.message(
      'This broker has no trigger action (its flow engine is older than ADR 0040)',
      name: 'runNoBroker',
      desc: '',
      args: [],
    );
  }

  /// `A sample on its wire presses it. Wire an event into it (a timer, a change, a point); Studio cannot press it in a running flow.`
  String get commandNote {
    return Intl.message(
      'A sample on its wire presses it. Wire an event into it (a timer, a change, a point); Studio cannot press it in a running flow.',
      name: 'commandNote',
      desc: '',
      args: [],
    );
  }

  /// `Add a row`
  String get rowsAdd {
    return Intl.message('Add a row', name: 'rowsAdd', desc: '', args: []);
  }

  /// `Remove`
  String get rowsRemove {
    return Intl.message('Remove', name: 'rowsRemove', desc: '', args: []);
  }

  /// `No rows yet`
  String get rowsEmpty {
    return Intl.message('No rows yet', name: 'rowsEmpty', desc: '', args: []);
  }

  /// ` *`
  String get rowsRequiredMark {
    return Intl.message(' *', name: 'rowsRequiredMark', desc: '', args: []);
  }

  /// `A trigger port. An event fires it, or a value that differs from the one before. A start value, a constant and null never fire it.`
  String get triggerFires {
    return Intl.message(
      'A trigger port. An event fires it, or a value that differs from the one before. A start value, a constant and null never fire it.',
      name: 'triggerFires',
      desc: '',
      args: [],
    );
  }

  /// `An event output. It sends one event each time this happens.`
  String get eventSends {
    return Intl.message(
      'An event output. It sends one event each time this happens.',
      name: 'eventSends',
      desc: '',
      args: [],
    );
  }

  /// `Trigger block: it acts when a trigger port fires`
  String get triggerBlock {
    return Intl.message(
      'Trigger block: it acts when a trigger port fires',
      name: 'triggerBlock',
      desc: '',
      args: [],
    );
  }

  /// `This variable takes its table from a wire, so the engine refuses to edit it. Disconnect its input, or pick another variable.`
  String get warnLiveTable {
    return Intl.message(
      'This variable takes its table from a wire, so the engine refuses to edit it. Disconnect its input, or pick another variable.',
      name: 'warnLiveTable',
      desc: '',
      args: [],
    );
  }

  /// `No table variable of this flow has this id`
  String get warnNoTable {
    return Intl.message(
      'No table variable of this flow has this id',
      name: 'warnNoTable',
      desc: '',
      args: [],
    );
  }

  /// `Add condition`
  String get condAdd {
    return Intl.message('Add condition', name: 'condAdd', desc: '', args: []);
  }

  /// `Add group`
  String get condAddGroup {
    return Intl.message('Add group', name: 'condAddGroup', desc: '', args: []);
  }

  /// `Remove the condition`
  String get condRemove {
    return Intl.message(
      'Remove the condition',
      name: 'condRemove',
      desc: '',
      args: [],
    );
  }

  /// `Remove the group`
  String get condRemoveGroup {
    return Intl.message(
      'Remove the group',
      name: 'condRemoveGroup',
      desc: '',
      args: [],
    );
  }

  /// `Column`
  String get condColumn {
    return Intl.message('Column', name: 'condColumn', desc: '', args: []);
  }

  /// `Operator`
  String get condOperator {
    return Intl.message('Operator', name: 'condOperator', desc: '', args: []);
  }

  /// `Value`
  String get condValue {
    return Intl.message('Value', name: 'condValue', desc: '', args: []);
  }

  /// `Rows that pass`
  String get condMode {
    return Intl.message('Rows that pass', name: 'condMode', desc: '', args: []);
  }

  /// `{count} of {total} rows`
  String condCount(int count, int total) {
    return Intl.message(
      '$count of $total rows',
      name: 'condCount',
      desc: '',
      args: [count, total],
    );
  }

  /// `No conditions: every row passes`
  String get condEmpty {
    return Intl.message(
      'No conditions: every row passes',
      name: 'condEmpty',
      desc: '',
      args: [],
    );
  }

  /// `Advanced`
  String get condAdvanced {
    return Intl.message('Advanced', name: 'condAdvanced', desc: '', args: []);
  }

  /// `Back to conditions`
  String get condBack {
    return Intl.message(
      'Back to conditions',
      name: 'condBack',
      desc: '',
      args: [],
    );
  }

  /// `The expression picks the rows. The conditions are not used.`
  String get condExprNote {
    return Intl.message(
      'The expression picks the rows. The conditions are not used.',
      name: 'condExprNote',
      desc: '',
      args: [],
    );
  }

  /// `Go back to conditions?`
  String get condExprLostTitle {
    return Intl.message(
      'Go back to conditions?',
      name: 'condExprLostTitle',
      desc: '',
      args: [],
    );
  }

  /// `The expression is removed. The conditions pick the rows again.`
  String get condExprLostBody {
    return Intl.message(
      'The expression is removed. The conditions pick the rows again.',
      name: 'condExprLostBody',
      desc: '',
      args: [],
    );
  }

  /// `Remove the expression`
  String get condExprLostOk {
    return Intl.message(
      'Remove the expression',
      name: 'condExprLostOk',
      desc: '',
      args: [],
    );
  }

  /// `At most {n} conditions`
  String condMax(int n) {
    return Intl.message(
      'At most $n conditions',
      name: 'condMax',
      desc: '',
      args: [n],
    );
  }

  /// `The list takes at most {n} items`
  String condInMax(int n) {
    return Intl.message(
      'The list takes at most $n items',
      name: 'condInMax',
      desc: '',
      args: [n],
    );
  }

  /// `Port {port}: show it on the block. A wire into it replaces the value.`
  String condPort(String port) {
    return Intl.message(
      'Port $port: show it on the block. A wire into it replaces the value.',
      name: 'condPort',
      desc: '',
      args: [port],
    );
  }

  /// `Group`
  String get condGroup {
    return Intl.message('Group', name: 'condGroup', desc: '', args: []);
  }

  /// `Add column`
  String get columnsAdd {
    return Intl.message('Add column', name: 'columnsAdd', desc: '', args: []);
  }

  /// `No columns picked`
  String get columnsEmpty {
    return Intl.message(
      'No columns picked',
      name: 'columnsEmpty',
      desc: '',
      args: [],
    );
  }

  /// `Move up`
  String get columnsUp {
    return Intl.message('Move up', name: 'columnsUp', desc: '', args: []);
  }

  /// `Move down`
  String get columnsDown {
    return Intl.message('Move down', name: 'columnsDown', desc: '', args: []);
  }

  /// `Column name`
  String get columnsName {
    return Intl.message('Column name', name: 'columnsName', desc: '', args: []);
  }

  /// `Choose a value`
  String get suggestPick {
    return Intl.message(
      'Choose a value',
      name: 'suggestPick',
      desc: '',
      args: [],
    );
  }

  /// `Deploy first: Run acts on the deployed version, and the draft differs from it`
  String get runDraft {
    return Intl.message(
      'Deploy first: Run acts on the deployed version, and the draft differs from it',
      name: 'runDraft',
      desc: '',
      args: [],
    );
  }

  /// `Deploy the flow first`
  String get runNotDeployed {
    return Intl.message(
      'Deploy the flow first',
      name: 'runNotDeployed',
      desc: '',
      args: [],
    );
  }

  /// `The block is disabled`
  String get runOff {
    return Intl.message(
      'The block is disabled',
      name: 'runOff',
      desc: '',
      args: [],
    );
  }

  /// `Open the block from an instance to run it`
  String get runNoInstance {
    return Intl.message(
      'Open the block from an instance to run it',
      name: 'runNoInstance',
      desc: '',
      args: [],
    );
  }

  /// `Run on every start?`
  String get runOnStartTitle {
    return Intl.message(
      'Run on every start?',
      name: 'runOnStartTitle',
      desc: '',
      args: [],
    );
  }

  /// `Turn on`
  String get turnOn {
    return Intl.message('Turn on', name: 'turnOn', desc: '', args: []);
  }

  /// `not yet`
  String get eventNone {
    return Intl.message('not yet', name: 'eventNone', desc: '', args: []);
  }

  /// `would send {value}`
  String wouldSend(String value) {
    return Intl.message(
      'would send $value',
      name: 'wouldSend',
      desc: '',
      args: [value],
    );
  }

  /// `An action of the tree. It runs on its trigger, on a changed argument, on a period, or by Run.`
  String get noteActionBlock {
    return Intl.message(
      'An action of the tree. It runs on its trigger, on a changed argument, on a period, or by Run.',
      name: 'noteActionBlock',
      desc: '',
      args: [],
    );
  }

  /// `a block that runs it: its parameters are fields you fill from other blocks, with a trigger.`
  String get treeActionNote2 {
    return Intl.message(
      'a block that runs it: its parameters are fields you fill from other blocks, with a trigger.',
      name: 'treeActionNote2',
      desc: '',
      args: [],
    );
  }

  /// `on the canvas: a block that reads it (a writable point asks Read or Write; Alt writes). On a field: wired into it.`
  String get treePointNote2 {
    return Intl.message(
      'on the canvas: a block that reads it (a writable point asks Read or Write; Alt writes). On a field: wired into it.',
      name: 'treePointNote2',
      desc: '',
      args: [],
    );
  }

  /// `You can’t {what}`
  String errTitleRights(String what) {
    return Intl.message(
      'You can’t $what',
      name: 'errTitleRights',
      desc: '',
      args: [what],
    );
  }

  /// `{site} did not answer`
  String errTitleReach(String site) {
    return Intl.message(
      '$site did not answer',
      name: 'errTitleReach',
      desc: '',
      args: [site],
    );
  }

  /// `The broker did not answer`
  String get errTitleReachNoSite {
    return Intl.message(
      'The broker did not answer',
      name: 'errTitleReachNoSite',
      desc: '',
      args: [],
    );
  }

  /// `Studio is not connected to a gateway`
  String get errTitleNotConnected {
    return Intl.message(
      'Studio is not connected to a gateway',
      name: 'errTitleNotConnected',
      desc: '',
      args: [],
    );
  }

  /// `The broker refused these parameters`
  String get errTitleInput {
    return Intl.message(
      'The broker refused these parameters',
      name: 'errTitleInput',
      desc: '',
      args: [],
    );
  }

  /// `The broker refused this value`
  String get errTitleInputValue {
    return Intl.message(
      'The broker refused this value',
      name: 'errTitleInputValue',
      desc: '',
      args: [],
    );
  }

  /// `{site} is busy, {what} did not start`
  String errTitleBusy(String site, String what) {
    return Intl.message(
      '$site is busy, $what did not start',
      name: 'errTitleBusy',
      desc: '',
      args: [site, what],
    );
  }

  /// `{thing} is not there anymore`
  String errTitleGone(String thing) {
    return Intl.message(
      '$thing is not there anymore',
      name: 'errTitleGone',
      desc: '',
      args: [thing],
    );
  }

  /// `{thing} does not support {call}`
  String errTitleUnsupported(String thing, String call) {
    return Intl.message(
      '$thing does not support $call',
      name: 'errTitleUnsupported',
      desc: '',
      args: [thing, call],
    );
  }

  /// `{doing} failed on {site}`
  String errTitleBroker(String doing, String site) {
    return Intl.message(
      '$doing failed on $site',
      name: 'errTitleBroker',
      desc: '',
      args: [doing, site],
    );
  }

  /// `{doing} failed`
  String errTitleBrokerNoSite(String doing) {
    return Intl.message(
      '$doing failed',
      name: 'errTitleBrokerNoSite',
      desc: '',
      args: [doing],
    );
  }

  /// `Studio could not {what}`
  String errTitleStudio(String what) {
    return Intl.message(
      'Studio could not $what',
      name: 'errTitleStudio',
      desc: '',
      args: [what],
    );
  }

  /// `Live values from {site} stopped`
  String errTitleStream(String site) {
    return Intl.message(
      'Live values from $site stopped',
      name: 'errTitleStream',
      desc: '',
      args: [site],
    );
  }

  /// `Reading {thing} failed`
  String errTitleRead(String thing) {
    return Intl.message(
      'Reading $thing failed',
      name: 'errTitleRead',
      desc: '',
      args: [thing],
    );
  }

  /// `History of {thing} unavailable`
  String errTitleHistory(String thing) {
    return Intl.message(
      'History of $thing unavailable',
      name: 'errTitleHistory',
      desc: '',
      args: [thing],
    );
  }

  /// `this`
  String get errThingThis {
    return Intl.message('this', name: 'errThingThis', desc: '', args: []);
  }

  /// `the broker`
  String get errThingBroker {
    return Intl.message(
      'the broker',
      name: 'errThingBroker',
      desc: '',
      args: [],
    );
  }

  /// `deploy {thing}`
  String errDoDeploy(String thing) {
    return Intl.message(
      'deploy $thing',
      name: 'errDoDeploy',
      desc: '',
      args: [thing],
    );
  }

  /// `Deploying {thing}`
  String errDoingDeploy(String thing) {
    return Intl.message(
      'Deploying $thing',
      name: 'errDoingDeploy',
      desc: '',
      args: [thing],
    );
  }

  /// `the deploy`
  String get errNounDeploy {
    return Intl.message(
      'the deploy',
      name: 'errNounDeploy',
      desc: '',
      args: [],
    );
  }

  /// `install {thing}`
  String errDoInstall(String thing) {
    return Intl.message(
      'install $thing',
      name: 'errDoInstall',
      desc: '',
      args: [thing],
    );
  }

  /// `Installing {thing}`
  String errDoingInstall(String thing) {
    return Intl.message(
      'Installing $thing',
      name: 'errDoingInstall',
      desc: '',
      args: [thing],
    );
  }

  /// `the install`
  String get errNounInstall {
    return Intl.message(
      'the install',
      name: 'errNounInstall',
      desc: '',
      args: [],
    );
  }

  /// `write {thing}`
  String errDoWrite(String thing) {
    return Intl.message(
      'write $thing',
      name: 'errDoWrite',
      desc: '',
      args: [thing],
    );
  }

  /// `Writing {thing}`
  String errDoingWrite(String thing) {
    return Intl.message(
      'Writing $thing',
      name: 'errDoingWrite',
      desc: '',
      args: [thing],
    );
  }

  /// `the write`
  String get errNounWrite {
    return Intl.message('the write', name: 'errNounWrite', desc: '', args: []);
  }

  /// `read {thing}`
  String errDoRead(String thing) {
    return Intl.message(
      'read $thing',
      name: 'errDoRead',
      desc: '',
      args: [thing],
    );
  }

  /// `Reading {thing}`
  String errDoingRead(String thing) {
    return Intl.message(
      'Reading $thing',
      name: 'errDoingRead',
      desc: '',
      args: [thing],
    );
  }

  /// `the read`
  String get errNounRead {
    return Intl.message('the read', name: 'errNounRead', desc: '', args: []);
  }

  /// `list {thing}`
  String errDoList(String thing) {
    return Intl.message(
      'list $thing',
      name: 'errDoList',
      desc: '',
      args: [thing],
    );
  }

  /// `Listing {thing}`
  String errDoingList(String thing) {
    return Intl.message(
      'Listing $thing',
      name: 'errDoingList',
      desc: '',
      args: [thing],
    );
  }

  /// `the list`
  String get errNounList {
    return Intl.message('the list', name: 'errNounList', desc: '', args: []);
  }

  /// `remove {thing}`
  String errDoRemove(String thing) {
    return Intl.message(
      'remove $thing',
      name: 'errDoRemove',
      desc: '',
      args: [thing],
    );
  }

  /// `Removing {thing}`
  String errDoingRemove(String thing) {
    return Intl.message(
      'Removing $thing',
      name: 'errDoingRemove',
      desc: '',
      args: [thing],
    );
  }

  /// `the removal`
  String get errNounRemove {
    return Intl.message(
      'the removal',
      name: 'errNounRemove',
      desc: '',
      args: [],
    );
  }

  /// `save {thing}`
  String errDoSave(String thing) {
    return Intl.message(
      'save $thing',
      name: 'errDoSave',
      desc: '',
      args: [thing],
    );
  }

  /// `Saving {thing}`
  String errDoingSave(String thing) {
    return Intl.message(
      'Saving $thing',
      name: 'errDoingSave',
      desc: '',
      args: [thing],
    );
  }

  /// `the save`
  String get errNounSave {
    return Intl.message('the save', name: 'errNounSave', desc: '', args: []);
  }

  /// `start {thing}`
  String errDoStart(String thing) {
    return Intl.message(
      'start $thing',
      name: 'errDoStart',
      desc: '',
      args: [thing],
    );
  }

  /// `Starting {thing}`
  String errDoingStart(String thing) {
    return Intl.message(
      'Starting $thing',
      name: 'errDoingStart',
      desc: '',
      args: [thing],
    );
  }

  /// `the start`
  String get errNounStart {
    return Intl.message('the start', name: 'errNounStart', desc: '', args: []);
  }

  /// `stop {thing}`
  String errDoStop(String thing) {
    return Intl.message(
      'stop $thing',
      name: 'errDoStop',
      desc: '',
      args: [thing],
    );
  }

  /// `Stopping {thing}`
  String errDoingStop(String thing) {
    return Intl.message(
      'Stopping $thing',
      name: 'errDoingStop',
      desc: '',
      args: [thing],
    );
  }

  /// `the stop`
  String get errNounStop {
    return Intl.message('the stop', name: 'errNounStop', desc: '', args: []);
  }

  /// `open {thing}`
  String errDoOpen(String thing) {
    return Intl.message(
      'open $thing',
      name: 'errDoOpen',
      desc: '',
      args: [thing],
    );
  }

  /// `Opening {thing}`
  String errDoingOpen(String thing) {
    return Intl.message(
      'Opening $thing',
      name: 'errDoingOpen',
      desc: '',
      args: [thing],
    );
  }

  /// `the opening`
  String get errNounOpen {
    return Intl.message('the opening', name: 'errNounOpen', desc: '', args: []);
  }

  /// `log in to {thing}`
  String errDoLogIn(String thing) {
    return Intl.message(
      'log in to $thing',
      name: 'errDoLogIn',
      desc: '',
      args: [thing],
    );
  }

  /// `Logging in to {thing}`
  String errDoingLogIn(String thing) {
    return Intl.message(
      'Logging in to $thing',
      name: 'errDoingLogIn',
      desc: '',
      args: [thing],
    );
  }

  /// `the log-in`
  String get errNounLogIn {
    return Intl.message('the log-in', name: 'errNounLogIn', desc: '', args: []);
  }

  /// `run {call} on {thing}`
  String errDoRun(String call, String thing) {
    return Intl.message(
      'run $call on $thing',
      name: 'errDoRun',
      desc: '',
      args: [call, thing],
    );
  }

  /// `{call} on {thing}`
  String errDoingRun(String call, String thing) {
    return Intl.message(
      '$call on $thing',
      name: 'errDoingRun',
      desc: '',
      args: [call, thing],
    );
  }

  /// `{call}`
  String errNounRun(String call) {
    return Intl.message('$call', name: 'errNounRun', desc: '', args: [call]);
  }

  /// `finish “{step}”`
  String errDoStep(String step) {
    return Intl.message(
      'finish “$step”',
      name: 'errDoStep',
      desc: '',
      args: [step],
    );
  }

  /// `The broker said`
  String get errSaidBroker {
    return Intl.message(
      'The broker said',
      name: 'errSaidBroker',
      desc: '',
      args: [],
    );
  }

  /// `Studio waited`
  String get errSaidNoAnswer {
    return Intl.message(
      'Studio waited',
      name: 'errSaidNoAnswer',
      desc: '',
      args: [],
    );
  }

  /// `What happened`
  String get errSaidStudio {
    return Intl.message(
      'What happened',
      name: 'errSaidStudio',
      desc: '',
      args: [],
    );
  }

  /// `No answer from the broker at {site}.`
  String errSilentReach(String site) {
    return Intl.message(
      'No answer from the broker at $site.',
      name: 'errSilentReach',
      desc: '',
      args: [site],
    );
  }

  /// `The broker answered {status} and sent no message.`
  String errSilentStatus(String status) {
    return Intl.message(
      'The broker answered $status and sent no message.',
      name: 'errSilentStatus',
      desc: '',
      args: [status],
    );
  }

  /// `Something in Studio failed here. This is a fault in Studio, not on the broker; nothing more was sent.`
  String get errFaultMessage {
    return Intl.message(
      'Something in Studio failed here. This is a fault in Studio, not on the broker; nothing more was sent.',
      name: 'errFaultMessage',
      desc: '',
      args: [],
    );
  }

  /// `What you can do`
  String get errWhatYouCanDo {
    return Intl.message(
      'What you can do',
      name: 'errWhatYouCanDo',
      desc: '',
      args: [],
    );
  }

  /// `Ask an administrator for the right, or ask one to do it.`
  String get errAdviceRights {
    return Intl.message(
      'Ask an administrator for the right, or ask one to do it.',
      name: 'errAdviceRights',
      desc: '',
      args: [],
    );
  }

  /// `Your role is {role}. Nothing was changed on {site}.`
  String errAdviceRightsRole(String role, String site) {
    return Intl.message(
      'Your role is $role. Nothing was changed on $site.',
      name: 'errAdviceRightsRole',
      desc: '',
      args: [role, site],
    );
  }

  /// `Try again; if it keeps failing, look at the link’s status in Links.`
  String get errAdviceReach {
    return Intl.message(
      'Try again; if it keeps failing, look at the link’s status in Links.',
      name: 'errAdviceReach',
      desc: '',
      args: [],
    );
  }

  /// `Log in again: Studio has no session with a gateway.`
  String get errAdviceReachLogin {
    return Intl.message(
      'Log in again: Studio has no session with a gateway.',
      name: 'errAdviceReachLogin',
      desc: '',
      args: [],
    );
  }

  /// `Back in the form, the field {field} is marked; correct it and send again.`
  String errAdviceInputField(String field) {
    return Intl.message(
      'Back in the form, the field $field is marked; correct it and send again.',
      name: 'errAdviceInputField',
      desc: '',
      args: [field],
    );
  }

  /// `Back in the form, correct the values and send again.`
  String get errAdviceInput {
    return Intl.message(
      'Back in the form, correct the values and send again.',
      name: 'errAdviceInput',
      desc: '',
      args: [],
    );
  }

  /// `Studio can try again by itself when the broker is ready.`
  String get errAdviceBusyAuto {
    return Intl.message(
      'Studio can try again by itself when the broker is ready.',
      name: 'errAdviceBusyAuto',
      desc: '',
      args: [],
    );
  }

  /// `Wait a moment and try again.`
  String get errAdviceBusy {
    return Intl.message(
      'Wait a moment and try again.',
      name: 'errAdviceBusy',
      desc: '',
      args: [],
    );
  }

  /// `Someone removed or renamed it after this screen loaded. Refresh to see what is there now.`
  String get errAdviceGone {
    return Intl.message(
      'Someone removed or renamed it after this screen loaded. Refresh to see what is there now.',
      name: 'errAdviceGone',
      desc: '',
      args: [],
    );
  }

  /// `This broker or link does not have this call; it may be older than Studio expects.`
  String get errAdviceUnsupported {
    return Intl.message(
      'This broker or link does not have this call; it may be older than Studio expects.',
      name: 'errAdviceUnsupported',
      desc: '',
      args: [],
    );
  }

  /// `The broker log around {time} has the rest of the story.`
  String errAdviceBroker(String time) {
    return Intl.message(
      'The broker log around $time has the rest of the story.',
      name: 'errAdviceBroker',
      desc: '',
      args: [time],
    );
  }

  /// `The call reached the broker and it answered no. Check what it names above.`
  String get errAdviceBrokerSaid {
    return Intl.message(
      'The call reached the broker and it answered no. Check what it names above.',
      name: 'errAdviceBrokerSaid',
      desc: '',
      args: [],
    );
  }

  /// `Try it again; restart Studio if it keeps happening.`
  String get errAdviceStudio {
    return Intl.message(
      'Try it again; restart Studio if it keeps happening.',
      name: 'errAdviceStudio',
      desc: '',
      args: [],
    );
  }

  /// `Copy the report and send it to us: it holds no values or passwords.`
  String get errAdviceReport {
    return Intl.message(
      'Copy the report and send it to us: it holds no values or passwords.',
      name: 'errAdviceReport',
      desc: '',
      args: [],
    );
  }

  /// `A write that timed out may still have been applied. Check the value before you send it again.`
  String get errWriteNote {
    return Intl.message(
      'A write that timed out may still have been applied. Check the value before you send it again.',
      name: 'errWriteNote',
      desc: '',
      args: [],
    );
  }

  /// `Details`
  String get errDetails {
    return Intl.message('Details', name: 'errDetails', desc: '', args: []);
  }

  /// `Status`
  String get errRowStatus {
    return Intl.message('Status', name: 'errRowStatus', desc: '', args: []);
  }

  /// `Call`
  String get errRowCall {
    return Intl.message('Call', name: 'errRowCall', desc: '', args: []);
  }

  /// `Site`
  String get errRowSite {
    return Intl.message('Site', name: 'errRowSite', desc: '', args: []);
  }

  /// `As`
  String get errRowAs {
    return Intl.message('As', name: 'errRowAs', desc: '', args: []);
  }

  /// `Gateway`
  String get errRowGateway {
    return Intl.message('Gateway', name: 'errRowGateway', desc: '', args: []);
  }

  /// `Time`
  String get errRowTime {
    return Intl.message('Time', name: 'errRowTime', desc: '', args: []);
  }

  /// `Error`
  String get errRowError {
    return Intl.message('Error', name: 'errRowError', desc: '', args: []);
  }

  /// `In`
  String get errRowIn {
    return Intl.message('In', name: 'errRowIn', desc: '', args: []);
  }

  /// `Screen`
  String get errRowScreen {
    return Intl.message('Screen', name: 'errRowScreen', desc: '', args: []);
  }

  /// `Studio`
  String get errRowStudio {
    return Intl.message('Studio', name: 'errRowStudio', desc: '', args: []);
  }

  /// `Report`
  String get errRowReport {
    return Intl.message('Report', name: 'errRowReport', desc: '', args: []);
  }

  /// `the stack trace is in the copied report only`
  String get errReportNote {
    return Intl.message(
      'the stack trace is in the copied report only',
      name: 'errReportNote',
      desc: '',
      args: [],
    );
  }

  /// `{call} on {key}`
  String errCallOn(String call, String key) {
    return Intl.message(
      '$call on $key',
      name: 'errCallOn',
      desc: '',
      args: [call, key],
    );
  }

  /// `{time} (local)`
  String errTimeLocal(String time) {
    return Intl.message(
      '$time (local)',
      name: 'errTimeLocal',
      desc: '',
      args: [time],
    );
  }

  /// `{user} ({role})`
  String errUserRole(String user, String role) {
    return Intl.message(
      '$user ($role)',
      name: 'errUserRole',
      desc: '',
      args: [user, role],
    );
  }

  /// `Copy details`
  String get errCopyDetails {
    return Intl.message(
      'Copy details',
      name: 'errCopyDetails',
      desc: '',
      args: [],
    );
  }

  /// `Copy report`
  String get errCopyReport {
    return Intl.message(
      'Copy report',
      name: 'errCopyReport',
      desc: '',
      args: [],
    );
  }

  /// `Try again`
  String get errTryAgain {
    return Intl.message('Try again', name: 'errTryAgain', desc: '', args: []);
  }

  /// `Try again in {seconds} s`
  String errTryAgainIn(int seconds) {
    return Intl.message(
      'Try again in $seconds s',
      name: 'errTryAgainIn',
      desc: '',
      args: [seconds],
    );
  }

  /// `Back to the form`
  String get errBackToForm {
    return Intl.message(
      'Back to the form',
      name: 'errBackToForm',
      desc: '',
      args: [],
    );
  }

  /// `Refresh`
  String get errRefresh {
    return Intl.message('Refresh', name: 'errRefresh', desc: '', args: []);
  }

  /// `Open the log`
  String get errOpenLog {
    return Intl.message('Open the log', name: 'errOpenLog', desc: '', args: []);
  }

  /// `See my access`
  String get errSeeAccess {
    return Intl.message(
      'See my access',
      name: 'errSeeAccess',
      desc: '',
      args: [],
    );
  }

  /// `Copied`
  String get errCopied {
    return Intl.message('Copied', name: 'errCopied', desc: '', args: []);
  }

  /// `The details are on the clipboard.`
  String get errDetailsCopied {
    return Intl.message(
      'The details are on the clipboard.',
      name: 'errDetailsCopied',
      desc: '',
      args: [],
    );
  }

  /// `The report is on the clipboard.`
  String get errReportCopied {
    return Intl.message(
      'The report is on the clipboard.',
      name: 'errReportCopied',
      desc: '',
      args: [],
    );
  }

  /// `Problems · this session`
  String get problemsTitle {
    return Intl.message(
      'Problems · this session',
      name: 'problemsTitle',
      desc: '',
      args: [],
    );
  }

  /// `Clear all`
  String get problemsClear {
    return Intl.message('Clear all', name: 'problemsClear', desc: '', args: []);
  }

  /// `Close problems`
  String get problemsClose {
    return Intl.message(
      'Close problems',
      name: 'problemsClose',
      desc: '',
      args: [],
    );
  }

  /// `Failures of things Studio did on its own (reads, refreshes, live values) and every dialog you closed. Kept until Studio quits; newest first.`
  String get problemsNote {
    return Intl.message(
      'Failures of things Studio did on its own (reads, refreshes, live values) and every dialog you closed. Kept until Studio quits; newest first.',
      name: 'problemsNote',
      desc: '',
      args: [],
    );
  }

  /// `No problems in this session.`
  String get problemsEmpty {
    return Intl.message(
      'No problems in this session.',
      name: 'problemsEmpty',
      desc: '',
      args: [],
    );
  }

  /// `shown as a dialog`
  String get problemsShown {
    return Intl.message(
      'shown as a dialog',
      name: 'problemsShown',
      desc: '',
      args: [],
    );
  }

  /// `hides in {seconds} s`
  String toastHidesIn(int seconds) {
    return Intl.message(
      'hides in $seconds s',
      name: 'toastHidesIn',
      desc: '',
      args: [seconds],
    );
  }

  /// `stays until {site} is back`
  String toastStays(String site) {
    return Intl.message(
      'stays until $site is back',
      name: 'toastStays',
      desc: '',
      args: [site],
    );
  }

  /// `Dismiss`
  String get toastDismiss {
    return Intl.message('Dismiss', name: 'toastDismiss', desc: '', args: []);
  }

  /// `Studio reopens the streams when it is back.`
  String get toastStream {
    return Intl.message(
      'Studio reopens the streams when it is back.',
      name: 'toastStream',
      desc: '',
      args: [],
    );
  }

  /// `Notifications`
  String get toastNotifications {
    return Intl.message(
      'Notifications',
      name: 'toastNotifications',
      desc: '',
      args: [],
    );
  }

  /// `read failed`
  String get readFailed {
    return Intl.message('read failed', name: 'readFailed', desc: '', args: []);
  }

  /// `Reading the value failed: {status}. Details in Problems.`
  String readFailedTip(String status) {
    return Intl.message(
      'Reading the value failed: $status. Details in Problems.',
      name: 'readFailedTip',
      desc: '',
      args: [status],
    );
  }

  /// `Reading the list of children failed: {status}. Details in Problems.`
  String listFailedTip(String status) {
    return Intl.message(
      'Reading the list of children failed: $status. Details in Problems.',
      name: 'listFailedTip',
      desc: '',
      args: [status],
    );
  }

  /// `Reading the description failed: {status}. Details in Problems.`
  String metaFailedTip(String status) {
    return Intl.message(
      'Reading the description failed: $status. Details in Problems.',
      name: 'metaFailedTip',
      desc: '',
      args: [status],
    );
  }

  /// `Read again`
  String get readAgain {
    return Intl.message('Read again', name: 'readAgain', desc: '', args: []);
  }

  /// `history unavailable`
  String get historyUnavailable {
    return Intl.message(
      'history unavailable',
      name: 'historyUnavailable',
      desc: '',
      args: [],
    );
  }

  /// `Reading the history failed: {status}. Details in Problems.`
  String historyUnavailableTip(String status) {
    return Intl.message(
      'Reading the history failed: $status. Details in Problems.',
      name: 'historyUnavailableTip',
      desc: '',
      args: [status],
    );
  }

  /// `The {panel} could not be drawn`
  String faultTitle(String panel) {
    return Intl.message(
      'The $panel could not be drawn',
      name: 'faultTitle',
      desc: '',
      args: [panel],
    );
  }

  /// `This part could not be drawn`
  String get faultTitleThis {
    return Intl.message(
      'This part could not be drawn',
      name: 'faultTitleThis',
      desc: '',
      args: [],
    );
  }

  /// `The rest of Studio still works; values and actions elsewhere are not affected.`
  String get faultBody {
    return Intl.message(
      'The rest of Studio still works; values and actions elsewhere are not affected.',
      name: 'faultBody',
      desc: '',
      args: [],
    );
  }

  /// `Draw it again`
  String get faultDrawAgain {
    return Intl.message(
      'Draw it again',
      name: 'faultDrawAgain',
      desc: '',
      args: [],
    );
  }

  /// `Studio could not draw {panel}`
  String faultProblem(String panel) {
    return Intl.message(
      'Studio could not draw $panel',
      name: 'faultProblem',
      desc: '',
      args: [panel],
    );
  }

  /// `this part`
  String get faultThisPart {
    return Intl.message('this part', name: 'faultThisPart', desc: '', args: []);
  }

  /// `Studio hit a fault in the background`
  String get faultUncaught {
    return Intl.message(
      'Studio hit a fault in the background',
      name: 'faultUncaught',
      desc: '',
      args: [],
    );
  }

  /// `tree`
  String get panelTree {
    return Intl.message('tree', name: 'panelTree', desc: '', args: []);
  }

  /// `inspector`
  String get panelInspector {
    return Intl.message(
      'inspector',
      name: 'panelInspector',
      desc: '',
      args: [],
    );
  }

  /// `editor canvas`
  String get panelCanvas {
    return Intl.message(
      'editor canvas',
      name: 'panelCanvas',
      desc: '',
      args: [],
    );
  }

  /// `drawer`
  String get panelDrawer {
    return Intl.message('drawer', name: 'panelDrawer', desc: '', args: []);
  }

  /// `workspace`
  String get panelWorkspace {
    return Intl.message(
      'workspace',
      name: 'panelWorkspace',
      desc: '',
      args: [],
    );
  }

  /// `Studio could not start`
  String get fatalTitle {
    return Intl.message(
      'Studio could not start',
      name: 'fatalTitle',
      desc: '',
      args: [],
    );
  }

  /// `The settings it saved on this computer are unreadable, so it cannot tell which gateways you use. Your brokers are not affected: nothing on them depends on Studio.`
  String get fatalBody {
    return Intl.message(
      'The settings it saved on this computer are unreadable, so it cannot tell which gateways you use. Your brokers are not affected: nothing on them depends on Studio.',
      name: 'fatalBody',
      desc: '',
      args: [],
    );
  }

  /// `File`
  String get fatalFile {
    return Intl.message('File', name: 'fatalFile', desc: '', args: []);
  }

  /// `Start with fresh settings`
  String get fatalFresh {
    return Intl.message(
      'Start with fresh settings',
      name: 'fatalFresh',
      desc: '',
      args: [],
    );
  }

  /// `Quit`
  String get fatalQuit {
    return Intl.message('Quit', name: 'fatalQuit', desc: '', args: []);
  }

  /// `Fresh settings keep the unreadable file beside the new one as {name}. You add your gateways and log in again.`
  String fatalNote(String name) {
    return Intl.message(
      'Fresh settings keep the unreadable file beside the new one as $name. You add your gateways and log in again.',
      name: 'fatalNote',
      desc: '',
      args: [name],
    );
  }

  /// `The unreadable file could not be moved aside: {reason}`
  String fatalMoveFailed(String reason) {
    return Intl.message(
      'The unreadable file could not be moved aside: $reason',
      name: 'fatalMoveFailed',
      desc: '',
      args: [reason],
    );
  }

  /// `Not JSON: {detail}`
  String paramsNotJson(String detail) {
    return Intl.message(
      'Not JSON: $detail',
      name: 'paramsNotJson',
      desc: '',
      args: [detail],
    );
  }

  /// `The parameters must be one JSON object.`
  String get paramsNotObject {
    return Intl.message(
      'The parameters must be one JSON object.',
      name: 'paramsNotObject',
      desc: '',
      args: [],
    );
  }

  /// `{version} ({os})`
  String studioAbout(String version, String os) {
    return Intl.message(
      '$version ($os)',
      name: 'studioAbout',
      desc: '',
      args: [version, os],
    );
  }

  /// `{count, plural, =1{1 problem} other{{count} problems}}`
  String problemsCount(int count) {
    return Intl.plural(
      count,
      one: '1 problem',
      other: '$count problems',
      name: 'problemsCount',
      desc: '',
      args: [count],
    );
  }

  /// `{status}: {message}`
  String errStatusLine(String status, String message) {
    return Intl.message(
      '$status: $message',
      name: 'errStatusLine',
      desc: '',
      args: [status, message],
    );
  }

  /// `rights`
  String get errKindRights {
    return Intl.message('rights', name: 'errKindRights', desc: '', args: []);
  }

  /// `reach`
  String get errKindReach {
    return Intl.message('reach', name: 'errKindReach', desc: '', args: []);
  }

  /// `input`
  String get errKindInput {
    return Intl.message('input', name: 'errKindInput', desc: '', args: []);
  }

  /// `busy`
  String get errKindBusy {
    return Intl.message('busy', name: 'errKindBusy', desc: '', args: []);
  }

  /// `gone`
  String get errKindGone {
    return Intl.message('gone', name: 'errKindGone', desc: '', args: []);
  }

  /// `broker`
  String get errKindBroker {
    return Intl.message('broker', name: 'errKindBroker', desc: '', args: []);
  }

  /// `studio`
  String get errKindStudio {
    return Intl.message('studio', name: 'errKindStudio', desc: '', args: []);
  }

  /// `studio · {type}`
  String errChipStudio(String type) {
    return Intl.message(
      'studio · $type',
      name: 'errChipStudio',
      desc: '',
      args: [type],
    );
  }

  /// `Studio could not finish this`
  String get errTitlePlain {
    return Intl.message(
      'Studio could not finish this',
      name: 'errTitlePlain',
      desc: '',
      args: [],
    );
  }

  /// `{name}`
  String screenOf(String name) {
    return Intl.message('$name', name: 'screenOf', desc: '', args: [name]);
  }

  /// `Pick a point to see its trend`
  String get pickPointTrend {
    return Intl.message(
      'Pick a point to see its trend',
      name: 'pickPointTrend',
      desc: '',
      args: [],
    );
  }

  /// `Click a point to see its trend; ⌘/Ctrl-click adds up to three.`
  String get pickPointHint {
    return Intl.message(
      'Click a point to see its trend; ⌘/Ctrl-click adds up to three.',
      name: 'pickPointHint',
      desc: '',
      args: [],
    );
  }

  /// `Stop recording`
  String get stopRecording {
    return Intl.message(
      'Stop recording',
      name: 'stopRecording',
      desc: '',
      args: [],
    );
  }

  /// `Values on the trend`
  String get colReadRows {
    return Intl.message(
      'Values on the trend',
      name: 'colReadRows',
      desc: '',
      args: [],
    );
  }

  /// `Filter rows`
  String get tableFilter {
    return Intl.message('Filter rows', name: 'tableFilter', desc: '', args: []);
  }

  /// `{shown} of {total} rows`
  String tableFiltered(int shown, int total) {
    return Intl.message(
      '$shown of $total rows',
      name: 'tableFiltered',
      desc: '',
      args: [shown, total],
    );
  }

  /// `Add row`
  String get tableAddRow {
    return Intl.message('Add row', name: 'tableAddRow', desc: '', args: []);
  }

  /// `Add column`
  String get tableAddColumn {
    return Intl.message(
      'Add column',
      name: 'tableAddColumn',
      desc: '',
      args: [],
    );
  }

  /// `More`
  String get tableMore {
    return Intl.message('More', name: 'tableMore', desc: '', args: []);
  }

  /// `Rename column`
  String get tableRenameColumn {
    return Intl.message(
      'Rename column',
      name: 'tableRenameColumn',
      desc: '',
      args: [],
    );
  }

  /// `Remove row`
  String get tableRemoveRow {
    return Intl.message(
      'Remove row',
      name: 'tableRemoveRow',
      desc: '',
      args: [],
    );
  }

  /// `Remove column`
  String get tableRemoveColumn {
    return Intl.message(
      'Remove column',
      name: 'tableRemoveColumn',
      desc: '',
      args: [],
    );
  }

  /// `No rows`
  String get tableNoRows {
    return Intl.message('No rows', name: 'tableNoRows', desc: '', args: []);
  }

  /// `No columns yet. Add one with Add column.`
  String get tableNoColumnsEdit {
    return Intl.message(
      'No columns yet. Add one with Add column.',
      name: 'tableNoColumnsEdit',
      desc: '',
      args: [],
    );
  }

  /// `Refused: a table holds at most 10 000 rows.`
  String get tableRefusedRows {
    return Intl.message(
      'Refused: a table holds at most 10 000 rows.',
      name: 'tableRefusedRows',
      desc: '',
      args: [],
    );
  }

  /// `Refused: a table holds at most 128 columns.`
  String get tableRefusedColumns {
    return Intl.message(
      'Refused: a table holds at most 128 columns.',
      name: 'tableRefusedColumns',
      desc: '',
      args: [],
    );
  }

  /// `Refused: the cells of a table hold at most 512 KiB.`
  String get tableRefusedBytes {
    return Intl.message(
      'Refused: the cells of a table hold at most 512 KiB.',
      name: 'tableRefusedBytes',
      desc: '',
      args: [],
    );
  }

  /// `Refused: a column name has 1 to 256 bytes.`
  String get tableRefusedName {
    return Intl.message(
      'Refused: a column name has 1 to 256 bytes.',
      name: 'tableRefusedName',
      desc: '',
      args: [],
    );
  }

  /// `Refused: the table already has a column with this name.`
  String get tableRefusedNameTaken {
    return Intl.message(
      'Refused: the table already has a column with this name.',
      name: 'tableRefusedNameTaken',
      desc: '',
      args: [],
    );
  }

  /// `{count, plural, =1{1 more line} other{{count} more lines}}`
  String moreLines(int count) {
    return Intl.plural(
      count,
      one: '1 more line',
      other: '$count more lines',
      name: 'moreLines',
      desc: '',
      args: [count],
    );
  }

  /// `Copy CSV`
  String get viewerCopyCsv {
    return Intl.message('Copy CSV', name: 'viewerCopyCsv', desc: '', args: []);
  }

  /// `Copy JSON`
  String get viewerCopyJson {
    return Intl.message(
      'Copy JSON',
      name: 'viewerCopyJson',
      desc: '',
      args: [],
    );
  }

  /// `Edit as JSON`
  String get viewerEditJson {
    return Intl.message(
      'Edit as JSON',
      name: 'viewerEditJson',
      desc: '',
      args: [],
    );
  }

  /// `Text`
  String get viewerTabText {
    return Intl.message('Text', name: 'viewerTabText', desc: '', args: []);
  }

  /// `As table`
  String get viewerTabTable {
    return Intl.message('As table', name: 'viewerTabTable', desc: '', args: []);
  }

  /// `Read as the block reads it: delimiter {delimiter}, {header}`
  String viewerCsvRules(String delimiter, String header) {
    return Intl.message(
      'Read as the block reads it: delimiter $delimiter, $header',
      name: 'viewerCsvRules',
      desc: '',
      args: [delimiter, header],
    );
  }

  /// `the first row names the columns`
  String get viewerCsvHeaderOn {
    return Intl.message(
      'the first row names the columns',
      name: 'viewerCsvHeaderOn',
      desc: '',
      args: [],
    );
  }

  /// `no header row`
  String get viewerCsvHeaderOff {
    return Intl.message(
      'no header row',
      name: 'viewerCsvHeaderOff',
      desc: '',
      args: [],
    );
  }

  /// `A wire feeds the delimiter or the header: the table uses the values they hold now.`
  String get viewerCsvWired {
    return Intl.message(
      'A wire feeds the delimiter or the header: the table uses the values they hold now.',
      name: 'viewerCsvWired',
      desc: '',
      args: [],
    );
  }

  /// `The block refuses this text (parse_error): it has no row, or it passes a bound of a table.`
  String get viewerCsvRefused {
    return Intl.message(
      'The block refuses this text (parse_error): it has no row, or it passes a bound of a table.',
      name: 'viewerCsvRefused',
      desc: '',
      args: [],
    );
  }

  /// `Discard`
  String get viewerDiscard {
    return Intl.message('Discard', name: 'viewerDiscard', desc: '', args: []);
  }

  /// `{keys} saves · Esc discards the changes`
  String viewerTableHint(String keys) {
    return Intl.message(
      '$keys saves · Esc discards the changes',
      name: 'viewerTableHint',
      desc: '',
      args: [keys],
    );
  }

  /// `Hover for values · drag on the chart to zoom · click to set marker A · drag or resize the window below · double-click resets · ← → move the focused handle`
  String get trendHint {
    return Intl.message(
      'Hover for values · drag on the chart to zoom · click to set marker A · drag or resize the window below · double-click resets · ← → move the focused handle',
      name: 'trendHint',
      desc: '',
      args: [],
    );
  }

  /// `Reset zoom`
  String get trendResetZoom {
    return Intl.message(
      'Reset zoom',
      name: 'trendResetZoom',
      desc: '',
      args: [],
    );
  }

  /// `Follow now`
  String get trendFollowNow {
    return Intl.message(
      'Follow now',
      name: 'trendFollowNow',
      desc: '',
      args: [],
    );
  }

  /// `no data`
  String get trendNoData {
    return Intl.message('no data', name: 'trendNoData', desc: '', args: []);
  }

  /// `no data recorded`
  String get trendNoDataRecorded {
    return Intl.message(
      'no data recorded',
      name: 'trendNoDataRecorded',
      desc: '',
      args: [],
    );
  }

  /// `bad quality recorded`
  String get trendBadRecorded {
    return Intl.message(
      'bad quality recorded',
      name: 'trendBadRecorded',
      desc: '',
      args: [],
    );
  }

  /// `all`
  String get trendAll {
    return Intl.message('all', name: 'trendAll', desc: '', args: []);
  }

  /// `now`
  String get trendNow {
    return Intl.message('now', name: 'trendNow', desc: '', args: []);
  }

  /// `No values recorded in this range.`
  String get trendNothing {
    return Intl.message(
      'No values recorded in this range.',
      name: 'trendNothing',
      desc: '',
      args: [],
    );
  }

  /// `All series are hidden.`
  String get trendAllHidden {
    return Intl.message(
      'All series are hidden.',
      name: 'trendAllHidden',
      desc: '',
      args: [],
    );
  }

  /// `You may not read {key}`
  String trendLocked(String key) {
    return Intl.message(
      'You may not read $key',
      name: 'trendLocked',
      desc: '',
      args: [key],
    );
  }

  /// `Show or hide {name}`
  String trendShowHide(String name) {
    return Intl.message(
      'Show or hide $name',
      name: 'trendShowHide',
      desc: '',
      args: [name],
    );
  }

  /// `Click to set marker A`
  String get trendSetMarker {
    return Intl.message(
      'Click to set marker A',
      name: 'trendSetMarker',
      desc: '',
      args: [],
    );
  }

  /// `Click A again to clear it`
  String get trendClearMarker {
    return Intl.message(
      'Click A again to clear it',
      name: 'trendClearMarker',
      desc: '',
      args: [],
    );
  }

  /// `A · {t}`
  String trendMarker(String t) {
    return Intl.message('A · $t', name: 'trendMarker', desc: '', args: [t]);
  }

  /// `min {min} · max {max}`
  String trendMinMax(String min, String max) {
    return Intl.message(
      'min $min · max $max',
      name: 'trendMinMax',
      desc: '',
      args: [min, max],
    );
  }

  /// `uncertain · stale reads in this bucket`
  String get trendUncertain {
    return Intl.message(
      'uncertain · stale reads in this bucket',
      name: 'trendUncertain',
      desc: '',
      args: [],
    );
  }

  /// `Δ from A ({at}): {delta} {key} over {over}`
  String trendDelta(String at, String delta, String key, String over) {
    return Intl.message(
      'Δ from A ($at): $delta $key over $over',
      name: 'trendDelta',
      desc: '',
      args: [at, delta, key, over],
    );
  }

  /// `{h} h {m} min`
  String trendHoursMinutes(String h, String m) {
    return Intl.message(
      '$h h $m min',
      name: 'trendHoursMinutes',
      desc: '',
      args: [h, m],
    );
  }

  /// `{m} min`
  String trendMinutes(String m) {
    return Intl.message('$m min', name: 'trendMinutes', desc: '', args: [m]);
  }

  /// `{s} s`
  String trendSeconds(String s) {
    return Intl.message('$s s', name: 'trendSeconds', desc: '', args: [s]);
  }

  /// `{rollup} · {from}–{to}`
  String trendBucket(String rollup, String from, String to) {
    return Intl.message(
      '$rollup · $from–$to',
      name: 'trendBucket',
      desc: '',
      args: [rollup, from, to],
    );
  }

  /// `raw · {t}`
  String trendRawAt(String t) {
    return Intl.message('raw · $t', name: 'trendRawAt', desc: '', args: [t]);
  }

  /// `raw`
  String get trendRaw {
    return Intl.message('raw', name: 'trendRaw', desc: '', args: []);
  }

  /// `{step} avg`
  String trendAvg(String step) {
    return Intl.message('$step avg', name: 'trendAvg', desc: '', args: [step]);
  }

  /// `{n} min`
  String trendStepMinutes(String n) {
    return Intl.message(
      '$n min',
      name: 'trendStepMinutes',
      desc: '',
      args: [n],
    );
  }

  /// `{n} h`
  String trendStepHours(String n) {
    return Intl.message('$n h', name: 'trendStepHours', desc: '', args: [n]);
  }

  /// `{n} d`
  String trendStepDays(String n) {
    return Intl.message('$n d', name: 'trendStepDays', desc: '', args: [n]);
  }

  /// `Start of the window`
  String get trendWindowStart {
    return Intl.message(
      'Start of the window',
      name: 'trendWindowStart',
      desc: '',
      args: [],
    );
  }

  /// `End of the window`
  String get trendWindowEnd {
    return Intl.message(
      'End of the window',
      name: 'trendWindowEnd',
      desc: '',
      args: [],
    );
  }

  /// `Drag to move the window`
  String get trendMoveWindow {
    return Intl.message(
      'Drag to move the window',
      name: 'trendMoveWindow',
      desc: '',
      args: [],
    );
  }

  /// `{what}, {range}. Use the window below to choose the range.`
  String trendDescribe(String what, String range) {
    return Intl.message(
      '$what, $range. Use the window below to choose the range.',
      name: 'trendDescribe',
      desc: '',
      args: [what, range],
    );
  }

  /// `Mon,Tue,Wed,Thu,Fri,Sat,Sun`
  String get trendWeekdays {
    return Intl.message(
      'Mon,Tue,Wed,Thu,Fri,Sat,Sun',
      name: 'trendWeekdays',
      desc: '',
      args: [],
    );
  }

  /// `Jan,Feb,Mar,Apr,May,Jun,Jul,Aug,Sep,Oct,Nov,Dec`
  String get trendMonths {
    return Intl.message(
      'Jan,Feb,Mar,Apr,May,Jun,Jul,Aug,Sep,Oct,Nov,Dec',
      name: 'trendMonths',
      desc: '',
      args: [],
    );
  }

  /// `Updates`
  String get updTab {
    return Intl.message('Updates', name: 'updTab', desc: '', args: []);
  }

  /// `Links whose package has a newer version. Every link of a package is updated together, and the broker keeps what it needs to go back.`
  String get updTabNote {
    return Intl.message(
      'Links whose package has a newer version. Every link of a package is updated together, and the broker keeps what it needs to go back.',
      name: 'updTabNote',
      desc: '',
      args: [],
    );
  }

  /// `Update all official…`
  String get updAllOfficial {
    return Intl.message(
      'Update all official…',
      name: 'updAllOfficial',
      desc: '',
      args: [],
    );
  }

  /// `Package`
  String get updColPackage {
    return Intl.message('Package', name: 'updColPackage', desc: '', args: []);
  }

  /// `Version`
  String get updColVersion {
    return Intl.message('Version', name: 'updColVersion', desc: '', args: []);
  }

  /// `Update from file…`
  String get updFromFileRow {
    return Intl.message(
      'Update from file…',
      name: 'updFromFileRow',
      desc: '',
      args: [],
    );
  }

  /// `updated together`
  String get updTogether {
    return Intl.message(
      'updated together',
      name: 'updTogether',
      desc: '',
      args: [],
    );
  }

  /// `Every package is up to date.`
  String get updNothing {
    return Intl.message(
      'Every package is up to date.',
      name: 'updNothing',
      desc: '',
      args: [],
    );
  }

  /// `being checked`
  String get updRowChecking {
    return Intl.message(
      'being checked',
      name: 'updRowChecking',
      desc: '',
      args: [],
    );
  }

  /// `Update {package} {from} → {to}`
  String updTitle(Object package, Object from, Object to) {
    return Intl.message(
      'Update $package $from → $to',
      name: 'updTitle',
      desc: '',
      args: [package, from, to],
    );
  }

  /// `Update {package} {from} from a file`
  String updTitleCustom(Object package, Object from) {
    return Intl.message(
      'Update $package $from from a file',
      name: 'updTitleCustom',
      desc: '',
      args: [package, from],
    );
  }

  /// `official`
  String get updOfficial {
    return Intl.message('official', name: 'updOfficial', desc: '', args: []);
  }

  /// `custom`
  String get updCustom {
    return Intl.message('custom', name: 'updCustom', desc: '', args: []);
  }

  /// `Package of the repository · links that run it: {n}`
  String updSubOfficial(Object n) {
    return Intl.message(
      'Package of the repository · links that run it: $n',
      name: 'updSubOfficial',
      desc: '',
      args: [n],
    );
  }

  /// `Custom package · links that run it: {n}`
  String updSubCustom(Object n) {
    return Intl.message(
      'Custom package · links that run it: $n',
      name: 'updSubCustom',
      desc: '',
      args: [n],
    );
  }

  /// `What is new in {version}`
  String updWhatIsNew(Object version) {
    return Intl.message(
      'What is new in $version',
      name: 'updWhatIsNew',
      desc: '',
      args: [version],
    );
  }

  /// `The repository gives no notes for this version.`
  String get updNoNotes {
    return Intl.message(
      'The repository gives no notes for this version.',
      name: 'updNoNotes',
      desc: '',
      args: [],
    );
  }

  /// `A newer archive`
  String get updFromFile {
    return Intl.message(
      'A newer archive',
      name: 'updFromFile',
      desc: '',
      args: [],
    );
  }

  /// `Bring a zip of the package {package} with a higher version. The broker checks it as any install and updates every link of the package.`
  String updFromFileNote(Object package) {
    return Intl.message(
      'Bring a zip of the package $package with a higher version. The broker checks it as any install and updates every link of the package.',
      name: 'updFromFileNote',
      desc: '',
      args: [package],
    );
  }

  /// `What changes for the broker`
  String get updWhatChanges {
    return Intl.message(
      'What changes for the broker',
      name: 'updWhatChanges',
      desc: '',
      args: [],
    );
  }

  /// `Links that restart ({n}): {links}`
  String updLinksRestart(Object n, Object links) {
    return Intl.message(
      'Links that restart ($n): $links',
      name: 'updLinksRestart',
      desc: '',
      args: [n, links],
    );
  }

  /// `Their values pause while each restarts; their nodes are declared again from the settings they keep.`
  String get updLinksRestartNote {
    return Intl.message(
      'Their values pause while each restarts; their nodes are declared again from the settings they keep.',
      name: 'updLinksRestartNote',
      desc: '',
      args: [],
    );
  }

  /// `Hot start, no restart: {links}`
  String updHotStart(Object links) {
    return Intl.message(
      'Hot start, no restart: $links',
      name: 'updHotStart',
      desc: '',
      args: [links],
    );
  }

  /// `The running app gets the new code in place.`
  String get updHotStartNote {
    return Intl.message(
      'The running app gets the new code in place.',
      name: 'updHotStartNote',
      desc: '',
      args: [],
    );
  }

  /// `Settings and nodes are kept`
  String get updKept {
    return Intl.message(
      'Settings and nodes are kept',
      name: 'updKept',
      desc: '',
      args: [],
    );
  }

  /// `Each link keeps its private data; the new version reads it.`
  String get updKeptNote {
    return Intl.message(
      'Each link keeps its private data; the new version reads it.',
      name: 'updKeptNote',
      desc: '',
      args: [],
    );
  }

  /// `It asks for more rights`
  String get updAsksMore {
    return Intl.message(
      'It asks for more rights',
      name: 'updAsksMore',
      desc: '',
      args: [],
    );
  }

  /// `Rights and network`
  String get updRights {
    return Intl.message(
      'Rights and network',
      name: 'updRights',
      desc: '',
      args: [],
    );
  }

  /// `If the new version asks for more than the links have, the broker installs nothing and lists them here for you to accept.`
  String get updRightsNote {
    return Intl.message(
      'If the new version asks for more than the links have, the broker installs nothing and lists them here for you to accept.',
      name: 'updRightsNote',
      desc: '',
      args: [],
    );
  }

  /// `Store format: same (state {state})`
  String updStateSame(Object state) {
    return Intl.message(
      'Store format: same (state $state)',
      name: 'updStateSame',
      desc: '',
      args: [state],
    );
  }

  /// `The new version reads the store of the installed one.`
  String get updStateSameNote {
    return Intl.message(
      'The new version reads the store of the installed one.',
      name: 'updStateSameNote',
      desc: '',
      args: [],
    );
  }

  /// `It changes the store format (from state {state})`
  String updStateChanges(Object state) {
    return Intl.message(
      'It changes the store format (from state $state)',
      name: 'updStateChanges',
      desc: '',
      args: [state],
    );
  }

  /// `The old version cannot read the new store: a rollback restores the store of the restore point.`
  String get updStateChangesNote {
    return Intl.message(
      'The old version cannot read the new store: a rollback restores the store of the restore point.',
      name: 'updStateChangesNote',
      desc: '',
      args: [],
    );
  }

  /// `Store format: the archive says`
  String get updStateCustom {
    return Intl.message(
      'Store format: the archive says',
      name: 'updStateCustom',
      desc: '',
      args: [],
    );
  }

  /// `If the archive does not read the installed store format, the broker refuses an update without a restore point.`
  String get updStateCustomNote {
    return Intl.message(
      'If the archive does not read the installed store format, the broker refuses an update without a restore point.',
      name: 'updStateCustomNote',
      desc: '',
      args: [],
    );
  }

  /// `Before it starts`
  String get updBefore {
    return Intl.message(
      'Before it starts',
      name: 'updBefore',
      desc: '',
      args: [],
    );
  }

  /// `Save a restore point of each link (settings, secrets, private data)`
  String get updOptPoint {
    return Intl.message(
      'Save a restore point of each link (settings, secrets, private data)',
      name: 'updOptPoint',
      desc: '',
      args: [],
    );
  }

  /// `The store format changes: a rollback needs the restore point`
  String get updOptPointLocked {
    return Intl.message(
      'The store format changes: a rollback needs the restore point',
      name: 'updOptPointLocked',
      desc: '',
      args: [],
    );
  }

  /// `Roll back by itself if a link does not come back with all its nodes in 2 min`
  String get updOptAuto {
    return Intl.message(
      'Roll back by itself if a link does not come back with all its nodes in 2 min',
      name: 'updOptAuto',
      desc: '',
      args: [],
    );
  }

  /// `Accept the new rights it asks for`
  String get updOptAccept {
    return Intl.message(
      'Accept the new rights it asks for',
      name: 'updOptAccept',
      desc: '',
      args: [],
    );
  }

  /// `Then`
  String get updThen {
    return Intl.message('Then', name: 'updThen', desc: '', args: []);
  }

  /// `Needs config on sys/links`
  String get updNeedsConfig {
    return Intl.message(
      'Needs config on sys/links',
      name: 'updNeedsConfig',
      desc: '',
      args: [],
    );
  }

  /// `Update links: {n}`
  String updDo(Object n) {
    return Intl.message('Update links: $n', name: 'updDo', desc: '', args: [n]);
  }

  /// `Choose the archive…`
  String get updChooseArchive {
    return Intl.message(
      'Choose the archive…',
      name: 'updChooseArchive',
      desc: '',
      args: [],
    );
  }

  /// `Updating {package}`
  String updUpdating(Object package) {
    return Intl.message(
      'Updating $package',
      name: 'updUpdating',
      desc: '',
      args: [package],
    );
  }

  /// `Values of its links pause while each restarts.`
  String get updUpdatingSub {
    return Intl.message(
      'Values of its links pause while each restarts.',
      name: 'updUpdatingSub',
      desc: '',
      args: [],
    );
  }

  /// `health check`
  String get updChecking {
    return Intl.message(
      'health check',
      name: 'updChecking',
      desc: '',
      args: [],
    );
  }

  /// `installing`
  String get updWorking {
    return Intl.message('installing', name: 'updWorking', desc: '', args: []);
  }

  /// `Restore points saved`
  String get updStepPoint {
    return Intl.message(
      'Restore points saved',
      name: 'updStepPoint',
      desc: '',
      args: [],
    );
  }

  /// `one for each link`
  String get updStepPointSaved {
    return Intl.message(
      'one for each link',
      name: 'updStepPointSaved',
      desc: '',
      args: [],
    );
  }

  /// `Package fetched, checked and unpacked beside the old version`
  String get updStepPackage {
    return Intl.message(
      'Package fetched, checked and unpacked beside the old version',
      name: 'updStepPackage',
      desc: '',
      args: [],
    );
  }

  /// `Links restarted`
  String get updStepRestart {
    return Intl.message(
      'Links restarted',
      name: 'updStepRestart',
      desc: '',
      args: [],
    );
  }

  /// `Health: every link back with its nodes`
  String get updStepNodes {
    return Intl.message(
      'Health: every link back with its nodes',
      name: 'updStepNodes',
      desc: '',
      args: [],
    );
  }

  /// `declared again: {back} · not back yet or gone: {gone}`
  String updStepNodesCount(Object back, Object gone) {
    return Intl.message(
      'declared again: $back · not back yet or gone: $gone',
      name: 'updStepNodesCount',
      desc: '',
      args: [back, gone],
    );
  }

  /// `You can leave this screen; it goes on.`
  String get updLeave {
    return Intl.message(
      'You can leave this screen; it goes on.',
      name: 'updLeave',
      desc: '',
      args: [],
    );
  }

  /// `Stop and roll back`
  String get updStopAndRollBack {
    return Intl.message(
      'Stop and roll back',
      name: 'updStopAndRollBack',
      desc: '',
      args: [],
    );
  }

  /// `Updating…`
  String get updUpdatingButton {
    return Intl.message(
      'Updating…',
      name: 'updUpdatingButton',
      desc: '',
      args: [],
    );
  }

  /// `Rolled back to {version}`
  String updRolledBackTo(Object version) {
    return Intl.message(
      'Rolled back to $version',
      name: 'updRolledBackTo',
      desc: '',
      args: [version],
    );
  }

  /// `The links run the kept version again.`
  String get updRolledBackNote {
    return Intl.message(
      'The links run the kept version again.',
      name: 'updRolledBackNote',
      desc: '',
      args: [],
    );
  }

  /// `{version} stays, a link did not answer`
  String updFailed(Object version) {
    return Intl.message(
      '$version stays, a link did not answer',
      name: 'updFailed',
      desc: '',
      args: [version],
    );
  }

  /// `The health check ended without an answer from every link.`
  String get updFailedNote {
    return Intl.message(
      'The health check ended without an answer from every link.',
      name: 'updFailedNote',
      desc: '',
      args: [],
    );
  }

  /// `The links run {version}`
  String updRuns(Object version) {
    return Intl.message(
      'The links run $version',
      name: 'updRuns',
      desc: '',
      args: [version],
    );
  }

  /// `{links}: back with all their nodes.`
  String updRunsNote(Object links) {
    return Intl.message(
      '$links: back with all their nodes.',
      name: 'updRunsNote',
      desc: '',
      args: [links],
    );
  }

  /// `{package} update rolled back`
  String updTitleRolledBack(Object package) {
    return Intl.message(
      '$package update rolled back',
      name: 'updTitleRolledBack',
      desc: '',
      args: [package],
    );
  }

  /// `{package} updated`
  String updTitleDone(Object package) {
    return Intl.message(
      '$package updated',
      name: 'updTitleDone',
      desc: '',
      args: [package],
    );
  }

  /// `links: {n}`
  String updLinksCount(Object n) {
    return Intl.message(
      'links: $n',
      name: 'updLinksCount',
      desc: '',
      args: [n],
    );
  }

  /// `rolled back`
  String get updPillRolledBack {
    return Intl.message(
      'rolled back',
      name: 'updPillRolledBack',
      desc: '',
      args: [],
    );
  }

  /// `unknown`
  String get updPillUnknown {
    return Intl.message('unknown', name: 'updPillUnknown', desc: '', args: []);
  }

  /// `The broker ended it as “{result}”`
  String updUnknownResult(String result) {
    return Intl.message(
      'The broker ended it as “$result”',
      name: 'updUnknownResult',
      desc: '',
      args: [result],
    );
  }

  /// `Studio does not know this result. The broker's log says more.`
  String get updUnknownResultNote {
    return Intl.message(
      'Studio does not know this result. The broker\'s log says more.',
      name: 'updUnknownResultNote',
      desc: '',
      args: [],
    );
  }

  /// `The broker gave no reason.`
  String get installNoWords {
    return Intl.message(
      'The broker gave no reason.',
      name: 'installNoWords',
      desc: '',
      args: [],
    );
  }

  /// `failed`
  String get updPillFailed {
    return Intl.message('failed', name: 'updPillFailed', desc: '', args: []);
  }

  /// `done`
  String get updPillDone {
    return Intl.message('done', name: 'updPillDone', desc: '', args: []);
  }

  /// `Nodes before and after`
  String get updNodes {
    return Intl.message(
      'Nodes before and after',
      name: 'updNodes',
      desc: '',
      args: [],
    );
  }

  /// `kept`
  String get updKeptTile {
    return Intl.message('kept', name: 'updKeptTile', desc: '', args: []);
  }

  /// `new`
  String get updNewTile {
    return Intl.message('new', name: 'updNewTile', desc: '', args: []);
  }

  /// `gone`
  String get updGoneTile {
    return Intl.message('gone', name: 'updGoneTile', desc: '', args: []);
  }

  /// `Restore points`
  String get updPoints {
    return Intl.message(
      'Restore points',
      name: 'updPoints',
      desc: '',
      args: [],
    );
  }

  /// `No restore point is kept for its links.`
  String get updNoPoints {
    return Intl.message(
      'No restore point is kept for its links.',
      name: 'updNoPoints',
      desc: '',
      args: [],
    );
  }

  /// `{link} · {version} · before update`
  String updPointBeforeUpdate(Object link, Object version) {
    return Intl.message(
      '$link · $version · before update',
      name: 'updPointBeforeUpdate',
      desc: '',
      args: [link, version],
    );
  }

  /// `{link} · before a restore from a backup`
  String updPointBeforeRestore(Object link) {
    return Intl.message(
      '$link · before a restore from a backup',
      name: 'updPointBeforeRestore',
      desc: '',
      args: [link],
    );
  }

  /// `Roll back to {version}…`
  String updRollBackTo(Object version) {
    return Intl.message(
      'Roll back to $version…',
      name: 'updRollBackTo',
      desc: '',
      args: [version],
    );
  }

  /// `{version} stays installed until {when}. A restore point is sealed for this broker and stays on it.`
  String updKeptUntil(Object version, Object when) {
    return Intl.message(
      '$version stays installed until $when. A restore point is sealed for this broker and stays on it.',
      name: 'updKeptUntil',
      desc: '',
      args: [version, when],
    );
  }

  /// `Audit: update_rollback`
  String get updAuditRollback {
    return Intl.message(
      'Audit: update_rollback',
      name: 'updAuditRollback',
      desc: '',
      args: [],
    );
  }

  /// `Audit: package_update, restore_point`
  String get updAuditUpdate {
    return Intl.message(
      'Audit: package_update, restore_point',
      name: 'updAuditUpdate',
      desc: '',
      args: [],
    );
  }

  /// `Close`
  String get updClose {
    return Intl.message('Close', name: 'updClose', desc: '', args: []);
  }

  /// `Open the log`
  String get updOpenLog {
    return Intl.message('Open the log', name: 'updOpenLog', desc: '', args: []);
  }

  /// `Open {link}`
  String updOpenLink(Object link) {
    return Intl.message(
      'Open $link',
      name: 'updOpenLink',
      desc: '',
      args: [link],
    );
  }

  /// `Roll back {package} to {version}?`
  String updRollBackTitle(Object package, Object version) {
    return Intl.message(
      'Roll back $package to $version?',
      name: 'updRollBackTitle',
      desc: '',
      args: [package, version],
    );
  }

  /// `These links stop and start on {version}: {links}. The broker puts their private data back to the restore point of the update when the update changed the store format or did not end well; after an update that ended well they keep the data they have. After it no version is kept: there is no second rollback.`
  String updRollBackNote(Object version, Object links) {
    return Intl.message(
      'These links stop and start on $version: $links. The broker puts their private data back to the restore point of the update when the update changed the store format or did not end well; after an update that ended well they keep the data they have. After it no version is kept: there is no second rollback.',
      name: 'updRollBackNote',
      desc: '',
      args: [version, links],
    );
  }

  /// `Roll back`
  String get updRollBack {
    return Intl.message('Roll back', name: 'updRollBack', desc: '', args: []);
  }

  /// `Update to {version}`
  String actUpdateTo(Object version) {
    return Intl.message(
      'Update to $version',
      name: 'actUpdateTo',
      desc: '',
      args: [version],
    );
  }

  /// `A newer version of its package is in the repository. Review what changes first.`
  String get actUpdateToNote {
    return Intl.message(
      'A newer version of its package is in the repository. Review what changes first.',
      name: 'actUpdateToNote',
      desc: '',
      args: [],
    );
  }

  /// `Versions and restore points`
  String get actVersions {
    return Intl.message(
      'Versions and restore points',
      name: 'actVersions',
      desc: '',
      args: [],
    );
  }

  /// `The last update, the restore points of this link, roll back to the kept version.`
  String get actVersionsNote {
    return Intl.message(
      'The last update, the restore points of this link, roll back to the kept version.',
      name: 'actVersionsNote',
      desc: '',
      args: [],
    );
  }

  /// `Update from file…`
  String get actUpdateFromFile {
    return Intl.message(
      'Update from file…',
      name: 'actUpdateFromFile',
      desc: '',
      args: [],
    );
  }

  /// `A custom package: bring a newer archive of it.`
  String get actUpdateFromFileNote {
    return Intl.message(
      'A custom package: bring a newer archive of it.',
      name: 'actUpdateFromFileNote',
      desc: '',
      args: [],
    );
  }

  /// `Restore points`
  String get factRestorePoints {
    return Intl.message(
      'Restore points',
      name: 'factRestorePoints',
      desc: '',
      args: [],
    );
  }

  /// `This session reaches the site through an upstream broker: its keys and a passphrase-sealed file never travel up. Sign in at the site's own gateway.`
  String get bakSecretsUpstream {
    return Intl.message(
      'This session reaches the site through an upstream broker: its keys and a passphrase-sealed file never travel up. Sign in at the site\'s own gateway.',
      name: 'bakSecretsUpstream',
      desc: '',
      args: [],
    );
  }

  /// `The host does not let secrets leave this broker (backups.export_secrets is false in wyrmd.json5). Secrets are sealed for this site.`
  String get bakSecretsHost {
    return Intl.message(
      'The host does not let secrets leave this broker (backups.export_secrets is false in wyrmd.json5). Secrets are sealed for this site.',
      name: 'bakSecretsHost',
      desc: '',
      args: [],
    );
  }

  /// `Control plane`
  String get bakSecControl {
    return Intl.message(
      'Control plane',
      name: 'bakSecControl',
      desc: '',
      args: [],
    );
  }

  /// `Keys and secrets`
  String get bakSecKeys {
    return Intl.message(
      'Keys and secrets',
      name: 'bakSecKeys',
      desc: '',
      args: [],
    );
  }

  /// `Dataflows`
  String get bakSecDataflows {
    return Intl.message(
      'Dataflows',
      name: 'bakSecDataflows',
      desc: '',
      args: [],
    );
  }

  /// `Broker storage`
  String get bakSecStorage {
    return Intl.message(
      'Broker storage',
      name: 'bakSecStorage',
      desc: '',
      args: [],
    );
  }

  /// `History`
  String get bakSecHistory {
    return Intl.message('History', name: 'bakSecHistory', desc: '', args: []);
  }

  /// `Links`
  String get bakSecLinks {
    return Intl.message('Links', name: 'bakSecLinks', desc: '', args: []);
  }

  /// `Installed packages`
  String get bakSecPackages {
    return Intl.message(
      'Installed packages',
      name: 'bakSecPackages',
      desc: '',
      args: [],
    );
  }

  /// `wyrmd.json5 (read only)`
  String get bakSecConfig {
    return Intl.message(
      'wyrmd.json5 (read only)',
      name: 'bakSecConfig',
      desc: '',
      args: [],
    );
  }

  /// `Settings`
  String get bakSecSettings {
    return Intl.message('Settings', name: 'bakSecSettings', desc: '', args: []);
  }

  /// `Private data`
  String get bakSecData {
    return Intl.message('Private data', name: 'bakSecData', desc: '', args: []);
  }

  /// `Package`
  String get bakSecPackage {
    return Intl.message('Package', name: 'bakSecPackage', desc: '', args: []);
  }

  /// `Registry (links, grants, peers, tokens), users and roles, flow store, audit. Needed to restore anything else.`
  String get bakSecControlNote {
    return Intl.message(
      'Registry (links, grants, peers, tokens), users and roles, flow store, audit. Needed to restore anything else.',
      name: 'bakSecControlNote',
      desc: '',
      args: [],
    );
  }

  /// `Site CA, state and secrets keys, gateway keys, link tokens and sealed secrets. Sealed with the passphrase below.`
  String get bakSecKeysNote {
    return Intl.message(
      'Site CA, state and secrets keys, gateway keys, link tokens and sealed secrets. Sealed with the passphrase below.',
      name: 'bakSecKeysNote',
      desc: '',
      args: [],
    );
  }

  /// `The artifacts of the flow engine; the flows themselves are in the control plane.`
  String get bakSecDataflowsNote {
    return Intl.message(
      'The artifacts of the flow engine; the flows themselves are in the control plane.',
      name: 'bakSecDataflowsNote',
      desc: '',
      args: [],
    );
  }

  /// `The storage tree and its values, with a JSON export for people.`
  String get bakSecStorageNote {
    return Intl.message(
      'The storage tree and its values, with a JSON export for people.',
      name: 'bakSecStorageNote',
      desc: '',
      args: [],
    );
  }

  /// `The recorded days of the historian and its index.`
  String get bakSecHistoryNote {
    return Intl.message(
      'The recorded days of the historian and its index.',
      name: 'bakSecHistoryNote',
      desc: '',
      args: [],
    );
  }

  /// `The recorded rows of its points.`
  String get bakSecLinkHistoryNote {
    return Intl.message(
      'The recorded rows of its points.',
      name: 'bakSecLinkHistoryNote',
      desc: '',
      args: [],
    );
  }

  /// `Per link: its definition, its secrets and its private data, sealed. Their packages go in too.`
  String get bakSecLinksNote {
    return Intl.message(
      'Per link: its definition, its secrets and its private data, sealed. Their packages go in too.',
      name: 'bakSecLinksNote',
      desc: '',
      args: [],
    );
  }

  /// `Every installed package as its files, so a restore needs no repository.`
  String get bakSecPackagesNote {
    return Intl.message(
      'Every installed package as its files, so a restore needs no repository.',
      name: 'bakSecPackagesNote',
      desc: '',
      args: [],
    );
  }

  /// `The configuration with secrets masked, for reference; a restore never writes it.`
  String get bakSecConfigNote {
    return Intl.message(
      'The configuration with secrets masked, for reference; a restore never writes it.',
      name: 'bakSecConfigNote',
      desc: '',
      args: [],
    );
  }

  /// `The link's definition: driver, mode, params, grants.`
  String get bakSecSettingsNote {
    return Intl.message(
      'The link\'s definition: driver, mode, params, grants.',
      name: 'bakSecSettingsNote',
      desc: '',
      args: [],
    );
  }

  /// `Its secrets and its private directory: the runtime edits of a driver (connections, devices, points), a portable app's store.`
  String get bakSecDataNote {
    return Intl.message(
      'Its secrets and its private directory: the runtime edits of a driver (connections, devices, points), a portable app\'s store.',
      name: 'bakSecDataNote',
      desc: '',
      args: [],
    );
  }

  /// `The package it runs, as its files, so it restores where the repository cannot be reached.`
  String get bakSecPackageNote {
    return Intl.message(
      'The package it runs, as its files, so it restores where the repository cannot be reached.',
      name: 'bakSecPackageNote',
      desc: '',
      args: [],
    );
  }

  /// `Last 7 days`
  String get bakLast7 {
    return Intl.message('Last 7 days', name: 'bakLast7', desc: '', args: []);
  }

  /// `Last 30 days`
  String get bakLast30 {
    return Intl.message('Last 30 days', name: 'bakLast30', desc: '', args: []);
  }

  /// `Last 90 days`
  String get bakLast90 {
    return Intl.message('Last 90 days', name: 'bakLast90', desc: '', args: []);
  }

  /// `All`
  String get bakAll {
    return Intl.message('All', name: 'bakAll', desc: '', args: []);
  }

  /// `Give a passphrase of at least 12 characters below: the keys are sealed with it.`
  String get bakKeysNeedPassphrase {
    return Intl.message(
      'Give a passphrase of at least 12 characters below: the keys are sealed with it.',
      name: 'bakKeysNeedPassphrase',
      desc: '',
      args: [],
    );
  }

  /// `The host lists no file-store link for backups (backups.send_links in wyrmd.json5).`
  String get bakNoSendLinks {
    return Intl.message(
      'The host lists no file-store link for backups (backups.send_links in wyrmd.json5).',
      name: 'bakNoSendLinks',
      desc: '',
      args: [],
    );
  }

  /// `A backup with Keys and secrets is never sent: download it at the site's own gateway.`
  String get bakKeysNeverSent {
    return Intl.message(
      'A backup with Keys and secrets is never sent: download it at the site\'s own gateway.',
      name: 'bakKeysNeverSent',
      desc: '',
      args: [],
    );
  }

  /// `Back up {site}`
  String bakTitle(Object site) {
    return Intl.message(
      'Back up $site',
      name: 'bakTitle',
      desc: '',
      args: [site],
    );
  }

  /// `Back up the link {link}`
  String bakTitleLink(Object link) {
    return Intl.message(
      'Back up the link $link',
      name: 'bakTitleLink',
      desc: '',
      args: [link],
    );
  }

  /// `Pick what goes in. One .wyrm-backup file (a zip with a manifest); the broker keeps running while it is made.`
  String get bakSub {
    return Intl.message(
      'Pick what goes in. One .wyrm-backup file (a zip with a manifest); the broker keeps running while it is made.',
      name: 'bakSub',
      desc: '',
      args: [],
    );
  }

  /// `One .wyrm-link file with what {link} needs to come back, here or on another broker.`
  String bakSubLink(Object link) {
    return Intl.message(
      'One .wyrm-link file with what $link needs to come back, here or on another broker.',
      name: 'bakSubLink',
      desc: '',
      args: [link],
    );
  }

  /// `What goes in`
  String get bakWhatGoesIn {
    return Intl.message(
      'What goes in',
      name: 'bakWhatGoesIn',
      desc: '',
      args: [],
    );
  }

  /// `always`
  String get bakTagAlways {
    return Intl.message('always', name: 'bakTagAlways', desc: '', args: []);
  }

  /// `passphrase`
  String get bakTagPassphrase {
    return Intl.message(
      'passphrase',
      name: 'bakTagPassphrase',
      desc: '',
      args: [],
    );
  }

  /// `sealed for this site`
  String get bakTagSite {
    return Intl.message(
      'sealed for this site',
      name: 'bakTagSite',
      desc: '',
      args: [],
    );
  }

  /// `Link`
  String get bakFactLink {
    return Intl.message('Link', name: 'bakFactLink', desc: '', args: []);
  }

  /// `Restore it with Links › Add a link › From backup: on this broker (it replaces the link, after a restore point) or on another one as a new link.`
  String get bakLinkRestoreNote {
    return Intl.message(
      'Restore it with Links › Add a link › From backup: on this broker (it replaces the link, after a restore point) or on another one as a new link.',
      name: 'bakLinkRestoreNote',
      desc: '',
      args: [],
    );
  }

  /// `Passphrase for the keys and secrets`
  String get bakPassphrase {
    return Intl.message(
      'Passphrase for the keys and secrets',
      name: 'bakPassphrase',
      desc: '',
      args: [],
    );
  }

  /// `Passphrase for its private data`
  String get bakPassphraseLink {
    return Intl.message(
      'Passphrase for its private data',
      name: 'bakPassphraseLink',
      desc: '',
      args: [],
    );
  }

  /// `At least {n} characters`
  String bakPassphraseShort(Object n) {
    return Intl.message(
      'At least $n characters',
      name: 'bakPassphraseShort',
      desc: '',
      args: [n],
    );
  }

  /// `Seals Keys and secrets and the links' secrets (Argon2id). Without it the keys stay out, and the file opens only on a broker with this site's keys. Studio never stores it.`
  String get bakPassphraseNote {
    return Intl.message(
      'Seals Keys and secrets and the links\' secrets (Argon2id). Without it the keys stay out, and the file opens only on a broker with this site\'s keys. Studio never stores it.',
      name: 'bakPassphraseNote',
      desc: '',
      args: [],
    );
  }

  /// `With it the file opens on any broker. Without it Private data is sealed for this site and opens only on a broker with its keys. Studio never stores it.`
  String get bakPassphraseLinkNote {
    return Intl.message(
      'With it the file opens on any broker. Without it Private data is sealed for this site and opens only on a broker with its keys. Studio never stores it.',
      name: 'bakPassphraseLinkNote',
      desc: '',
      args: [],
    );
  }

  /// `Where`
  String get bakWhere {
    return Intl.message('Where', name: 'bakWhere', desc: '', args: []);
  }

  /// `This computer`
  String get bakWhereComputer {
    return Intl.message(
      'This computer',
      name: 'bakWhereComputer',
      desc: '',
      args: [],
    );
  }

  /// `File store link…`
  String get bakWhereStore {
    return Intl.message(
      'File store link…',
      name: 'bakWhereStore',
      desc: '',
      args: [],
    );
  }

  /// `Keep on the broker`
  String get bakWhereBroker {
    return Intl.message(
      'Keep on the broker',
      name: 'bakWhereBroker',
      desc: '',
      args: [],
    );
  }

  /// `Downloaded in parts when it is ready; also kept on the broker for {days, plural, one{{days} day} other{{days} days}}.`
  String bakWhereComputerNote(num days) {
    return Intl.message(
      'Downloaded in parts when it is ready; also kept on the broker for ${Intl.plural(days, one: '$days day', other: '$days days')}.',
      name: 'bakWhereComputerNote',
      desc: '',
      args: [days],
    );
  }

  /// `A file-store link (S3, WebDAV, a disk) takes it from the broker without passing through this computer.`
  String get bakWhereStoreNote {
    return Intl.message(
      'A file-store link (S3, WebDAV, a disk) takes it from the broker without passing through this computer.',
      name: 'bakWhereStoreNote',
      desc: '',
      args: [],
    );
  }

  /// `Kept in Backups for {days, plural, one{{days} day} other{{days} days}}.`
  String bakWhereBrokerNote(num days) {
    return Intl.message(
      'Kept in Backups for ${Intl.plural(days, one: '$days day', other: '$days days')}.',
      name: 'bakWhereBrokerNote',
      desc: '',
      args: [days],
    );
  }

  /// `File-store link`
  String get bakSendLink {
    return Intl.message(
      'File-store link',
      name: 'bakSendLink',
      desc: '',
      args: [],
    );
  }

  /// `Connection`
  String get bakSendConnection {
    return Intl.message(
      'Connection',
      name: 'bakSendConnection',
      desc: '',
      args: [],
    );
  }

  /// `This link has no connection.`
  String get bakNoConnections {
    return Intl.message(
      'This link has no connection.',
      name: 'bakNoConnections',
      desc: '',
      args: [],
    );
  }

  /// `Folder (set on the host)`
  String get bakSendFolder {
    return Intl.message(
      'Folder (set on the host)',
      name: 'bakSendFolder',
      desc: '',
      args: [],
    );
  }

  /// `File name or sub-path`
  String get bakSendPath {
    return Intl.message(
      'File name or sub-path',
      name: 'bakSendPath',
      desc: '',
      args: [],
    );
  }

  /// `Empty: the backup's own file name. A sub-folder must exist; a name that exists is refused, never replaced.`
  String get bakSendPathNote {
    return Intl.message(
      'Empty: the backup\'s own file name. A sub-folder must exist; a name that exists is refused, never replaced.',
      name: 'bakSendPathNote',
      desc: '',
      args: [],
    );
  }

  /// `config on sys`
  String get bakNeedsConfig {
    return Intl.message(
      'config on sys',
      name: 'bakNeedsConfig',
      desc: '',
      args: [],
    );
  }

  /// `config on sys/links`
  String get bakNeedsConfigLinks {
    return Intl.message(
      'config on sys/links',
      name: 'bakNeedsConfigLinks',
      desc: '',
      args: [],
    );
  }

  /// `About {size} · {rights}`
  String bakAbout(Object size, Object rights) {
    return Intl.message(
      'About $size · $rights',
      name: 'bakAbout',
      desc: '',
      args: [size, rights],
    );
  }

  /// `Back up`
  String get bakDo {
    return Intl.message('Back up', name: 'bakDo', desc: '', args: []);
  }

  /// `Back up {link}`
  String bakDoLink(Object link) {
    return Intl.message(
      'Back up $link',
      name: 'bakDoLink',
      desc: '',
      args: [link],
    );
  }

  /// `Choose a link and a connection`
  String get bakChooseConnection {
    return Intl.message(
      'Choose a link and a connection',
      name: 'bakChooseConnection',
      desc: '',
      args: [],
    );
  }

  /// `Backup of {what} failed`
  String bakFailedTitle(Object what) {
    return Intl.message(
      'Backup of $what failed',
      name: 'bakFailedTitle',
      desc: '',
      args: [what],
    );
  }

  /// `The broker did not make the backup`
  String get bakFailed {
    return Intl.message(
      'The broker did not make the backup',
      name: 'bakFailed',
      desc: '',
      args: [],
    );
  }

  /// `Backing up {what}`
  String bakProgressTitle(Object what) {
    return Intl.message(
      'Backing up $what',
      name: 'bakProgressTitle',
      desc: '',
      args: [what],
    );
  }

  /// `You can close this; the broker finishes it and keeps it under Backups.`
  String get bakProgressSub {
    return Intl.message(
      'You can close this; the broker finishes it and keeps it under Backups.',
      name: 'bakProgressSub',
      desc: '',
      args: [],
    );
  }

  /// `Each store is read at one consistent moment, inside its own read transaction; the broker keeps running and writing.`
  String get bakConsistent {
    return Intl.message(
      'Each store is read at one consistent moment, inside its own read transaction; the broker keeps running and writing.',
      name: 'bakConsistent',
      desc: '',
      args: [],
    );
  }

  /// `Backing up…`
  String get bakWorking {
    return Intl.message('Backing up…', name: 'bakWorking', desc: '', args: []);
  }

  /// `Backup ready`
  String get bakDoneTitle {
    return Intl.message(
      'Backup ready',
      name: 'bakDoneTitle',
      desc: '',
      args: [],
    );
  }

  /// `Kept on the broker until {when} (Backups).`
  String bakDoneSub(Object when) {
    return Intl.message(
      'Kept on the broker until $when (Backups).',
      name: 'bakDoneSub',
      desc: '',
      args: [when],
    );
  }

  /// `Saved {name}`
  String bakSaved(Object name) {
    return Intl.message(
      'Saved $name',
      name: 'bakSaved',
      desc: '',
      args: [name],
    );
  }

  /// `{size} · sections: {n}`
  String bakSavedNote(Object size, Object n) {
    return Intl.message(
      '$size · sections: $n',
      name: 'bakSavedNote',
      desc: '',
      args: [size, n],
    );
  }

  /// `Contents`
  String get bakFactContents {
    return Intl.message(
      'Contents',
      name: 'bakFactContents',
      desc: '',
      args: [],
    );
  }

  /// `Secrets`
  String get bakFactSealed {
    return Intl.message('Secrets', name: 'bakFactSealed', desc: '', args: []);
  }

  /// `Made by`
  String get bakFactBy {
    return Intl.message('Made by', name: 'bakFactBy', desc: '', args: []);
  }

  /// `Sent to`
  String get bakFactSent {
    return Intl.message('Sent to', name: 'bakFactSent', desc: '', args: []);
  }

  /// `sealed with the passphrase`
  String get bakSealedPassphrase {
    return Intl.message(
      'sealed with the passphrase',
      name: 'bakSealedPassphrase',
      desc: '',
      args: [],
    );
  }

  /// `sealed for {site}: opens only on a broker with its keys`
  String bakSealedBroker(Object site) {
    return Intl.message(
      'sealed for $site: opens only on a broker with its keys',
      name: 'bakSealedBroker',
      desc: '',
      args: [site],
    );
  }

  /// `none in it`
  String get bakSealedNone {
    return Intl.message(
      'none in it',
      name: 'bakSealedNone',
      desc: '',
      args: [],
    );
  }

  /// `It holds the site's keys: whoever has the file and the passphrase is an administrator of {site}.`
  String bakKeysWarning(Object site) {
    return Intl.message(
      'It holds the site\'s keys: whoever has the file and the passphrase is an administrator of $site.',
      name: 'bakKeysWarning',
      desc: '',
      args: [site],
    );
  }

  /// `A backup is as sensitive as the broker's data directory: keep it where only administrators reach it.`
  String get bakSensitive {
    return Intl.message(
      'A backup is as sensitive as the broker\'s data directory: keep it where only administrators reach it.',
      name: 'bakSensitive',
      desc: '',
      args: [],
    );
  }

  /// `Downloading: {done} of {size}`
  String bakDownloading(Object done, Object size) {
    return Intl.message(
      'Downloading: $done of $size',
      name: 'bakDownloading',
      desc: '',
      args: [done, size],
    );
  }

  /// `Saved to {path}; SHA-256 checked.`
  String bakSavedTo(Object path) {
    return Intl.message(
      'Saved to $path; SHA-256 checked.',
      name: 'bakSavedTo',
      desc: '',
      args: [path],
    );
  }

  /// `Sending to {to}`
  String bakSending(Object to) {
    return Intl.message(
      'Sending to $to',
      name: 'bakSending',
      desc: '',
      args: [to],
    );
  }

  /// `Not sent: {error}`
  String bakSendFailed(Object error) {
    return Intl.message(
      'Not sent: $error',
      name: 'bakSendFailed',
      desc: '',
      args: [error],
    );
  }

  /// `Download…`
  String get bakDownload {
    return Intl.message('Download…', name: 'bakDownload', desc: '', args: []);
  }

  /// `Cancel the download`
  String get bakCancelDownload {
    return Intl.message(
      'Cancel the download',
      name: 'bakCancelDownload',
      desc: '',
      args: [],
    );
  }

  /// `Send`
  String get bakSend {
    return Intl.message('Send', name: 'bakSend', desc: '', args: []);
  }

  /// `Show in Backups`
  String get bakShow {
    return Intl.message('Show in Backups', name: 'bakShow', desc: '', args: []);
  }

  /// `Choose the folder for {name}`
  String bakChooseFolder(Object name) {
    return Intl.message(
      'Choose the folder for $name',
      name: 'bakChooseFolder',
      desc: '',
      args: [name],
    );
  }

  /// `Give the passphrase of the backup: the keys are restored only with it.`
  String get rstKeysNeedPassphrase {
    return Intl.message(
      'Give the passphrase of the backup: the keys are restored only with it.',
      name: 'rstKeysNeedPassphrase',
      desc: '',
      args: [],
    );
  }

  /// `This session reaches the site through an upstream broker: the broker refuses a replace from above. Add is open.`
  String get rstReplaceUpstream {
    return Intl.message(
      'This session reaches the site through an upstream broker: the broker refuses a replace from above. Add is open.',
      name: 'rstReplaceUpstream',
      desc: '',
      args: [],
    );
  }

  /// `The check found problems that block a replace.`
  String get rstReplaceProblems {
    return Intl.message(
      'The check found problems that block a replace.',
      name: 'rstReplaceProblems',
      desc: '',
      args: [],
    );
  }

  /// `Restore {site} from a backup`
  String rstTitle(Object site) {
    return Intl.message(
      'Restore $site from a backup',
      name: 'rstTitle',
      desc: '',
      args: [site],
    );
  }

  /// `{site} restarts and applies the backup`
  String rstRestarting(Object site) {
    return Intl.message(
      '$site restarts and applies the backup',
      name: 'rstRestarting',
      desc: '',
      args: [site],
    );
  }

  /// `Studio reconnects by itself.`
  String get rstRestartingNote {
    return Intl.message(
      'Studio reconnects by itself.',
      name: 'rstRestartingNote',
      desc: '',
      args: [],
    );
  }

  /// `A backup of what is replaced was made first (pre-restore, in Backups). The broker stops, and its next start applies the staged sections before any store opens.`
  String get rstRestartingMore {
    return Intl.message(
      'A backup of what is replaced was made first (pre-restore, in Backups). The broker stops, and its next start applies the staged sections before any store opens.',
      name: 'rstRestartingMore',
      desc: '',
      args: [],
    );
  }

  /// `Added; nothing was replaced, no restart`
  String get rstAdded {
    return Intl.message(
      'Added; nothing was replaced, no restart',
      name: 'rstAdded',
      desc: '',
      args: [],
    );
  }

  /// `Sections`
  String get rstFactSections {
    return Intl.message(
      'Sections',
      name: 'rstFactSections',
      desc: '',
      args: [],
    );
  }

  /// `Pick a .wyrm-backup file.`
  String get rstPick {
    return Intl.message(
      'Pick a .wyrm-backup file.',
      name: 'rstPick',
      desc: '',
      args: [],
    );
  }

  /// `The file goes to the broker in parts. Nothing changes until you have seen what the broker found in it.`
  String get rstPickNote {
    return Intl.message(
      'The file goes to the broker in parts. Nothing changes until you have seen what the broker found in it.',
      name: 'rstPickNote',
      desc: '',
      args: [],
    );
  }

  /// `Uploading: {done} of {size}`
  String rstUploading(Object done, Object size) {
    return Intl.message(
      'Uploading: $done of $size',
      name: 'rstUploading',
      desc: '',
      args: [done, size],
    );
  }

  /// `The file is on the broker`
  String get rstUploaded {
    return Intl.message(
      'The file is on the broker',
      name: 'rstUploaded',
      desc: '',
      args: [],
    );
  }

  /// `Nothing was changed yet. The check reads its manifest and compares it with this broker.`
  String get rstUploadedNote {
    return Intl.message(
      'Nothing was changed yet. The check reads its manifest and compares it with this broker.',
      name: 'rstUploadedNote',
      desc: '',
      args: [],
    );
  }

  /// `Passphrase of the backup`
  String get rstPassphrase {
    return Intl.message(
      'Passphrase of the backup',
      name: 'rstPassphrase',
      desc: '',
      args: [],
    );
  }

  /// `Only for a backup sealed with one. Studio never stores it.`
  String get rstPassphraseNote {
    return Intl.message(
      'Only for a backup sealed with one. Studio never stores it.',
      name: 'rstPassphraseNote',
      desc: '',
      args: [],
    );
  }

  /// `Sent again with the restore. Studio never stores it.`
  String get rstPassphraseKept {
    return Intl.message(
      'Sent again with the restore. Studio never stores it.',
      name: 'rstPassphraseKept',
      desc: '',
      args: [],
    );
  }

  /// `Choose the file…`
  String get rstChoose {
    return Intl.message(
      'Choose the file…',
      name: 'rstChoose',
      desc: '',
      args: [],
    );
  }

  /// `Check the file`
  String get rstCheck {
    return Intl.message('Check the file', name: 'rstCheck', desc: '', args: []);
  }

  /// `Uploading…`
  String get rstUploadingButton {
    return Intl.message(
      'Uploading…',
      name: 'rstUploadingButton',
      desc: '',
      args: [],
    );
  }

  /// `tick what to bring back`
  String get rstTick {
    return Intl.message(
      'tick what to bring back',
      name: 'rstTick',
      desc: '',
      args: [],
    );
  }

  /// `Checked`
  String get rstChecked {
    return Intl.message('Checked', name: 'rstChecked', desc: '', args: []);
  }

  /// `From {site} · wyrmd {broker}`
  String rstFile(Object site, Object broker) {
    return Intl.message(
      'From $site · wyrmd $broker',
      name: 'rstFile',
      desc: '',
      args: [site, broker],
    );
  }

  /// `Made {when} · sections: {n} · secrets: {sealed}`
  String rstFileNote(Object when, Object n, Object sealed) {
    return Intl.message(
      'Made $when · sections: $n · secrets: $sealed',
      name: 'rstFileNote',
      desc: '',
      args: [when, n, sealed],
    );
  }

  /// `A backup of another site: {site}`
  String rstOtherSite(Object site) {
    return Intl.message(
      'A backup of another site: $site',
      name: 'rstOtherSite',
      desc: '',
      args: [site],
    );
  }

  /// `The broker refuses a backup of another site name. Set site in wyrmd.json5 to the backup's first.`
  String get rstOtherSiteNote {
    return Intl.message(
      'The broker refuses a backup of another site name. Set site in wyrmd.json5 to the backup\'s first.',
      name: 'rstOtherSiteNote',
      desc: '',
      args: [],
    );
  }

  /// `The same keys`
  String get rstKeysSame {
    return Intl.message(
      'The same keys',
      name: 'rstKeysSame',
      desc: '',
      args: [],
    );
  }

  /// `Every key file of the backup is this broker's; tokens and certificates stay valid.`
  String get rstKeysSameNote {
    return Intl.message(
      'Every key file of the backup is this broker\'s; tokens and certificates stay valid.',
      name: 'rstKeysSameNote',
      desc: '',
      args: [],
    );
  }

  /// `This site's CA, other key files`
  String get rstKeysDiffer {
    return Intl.message(
      'This site\'s CA, other key files',
      name: 'rstKeysDiffer',
      desc: '',
      args: [],
    );
  }

  /// `Another CA`
  String get rstKeysOther {
    return Intl.message('Another CA', name: 'rstKeysOther', desc: '', args: []);
  }

  /// `Restoring the keys changes the site's identity: links, operators and peer brokers enrol again.`
  String get rstKeysOtherNote {
    return Intl.message(
      'Restoring the keys changes the site\'s identity: links, operators and peer brokers enrol again.',
      name: 'rstKeysOtherNote',
      desc: '',
      args: [],
    );
  }

  /// `No keys in the file`
  String get rstKeysNone {
    return Intl.message(
      'No keys in the file',
      name: 'rstKeysNone',
      desc: '',
      args: [],
    );
  }

  /// `This broker keeps its own keys.`
  String get rstKeysNoneNote {
    return Intl.message(
      'This broker keeps its own keys.',
      name: 'rstKeysNoneNote',
      desc: '',
      args: [],
    );
  }

  /// `The control plane does not open with this broker's keys`
  String get rstControlOther {
    return Intl.message(
      'The control plane does not open with this broker\'s keys',
      name: 'rstControlOther',
      desc: '',
      args: [],
    );
  }

  /// `It is restored only together with Keys and secrets.`
  String get rstControlOtherNote {
    return Intl.message(
      'It is restored only together with Keys and secrets.',
      name: 'rstControlOtherNote',
      desc: '',
      args: [],
    );
  }

  /// `Store formats differ (backup → here)`
  String get rstSchemas {
    return Intl.message(
      'Store formats differ (backup → here)',
      name: 'rstSchemas',
      desc: '',
      args: [],
    );
  }

  /// `Links: {fresh} new, {exists} exist here`
  String rstLinks(Object fresh, Object exists) {
    return Intl.message(
      'Links: $fresh new, $exists exist here',
      name: 'rstLinks',
      desc: '',
      args: [fresh, exists],
    );
  }

  /// `In the file`
  String get rstInTheFile {
    return Intl.message(
      'In the file',
      name: 'rstInTheFile',
      desc: '',
      args: [],
    );
  }

  /// `A copy for reference; a restore never writes it.`
  String get rstConfigNever {
    return Intl.message(
      'A copy for reference; a restore never writes it.',
      name: 'rstConfigNever',
      desc: '',
      args: [],
    );
  }

  /// `Add takes links and storage only.`
  String get rstNotInAdd {
    return Intl.message(
      'Add takes links and storage only.',
      name: 'rstNotInAdd',
      desc: '',
      args: [],
    );
  }

  /// `How`
  String get rstHow {
    return Intl.message('How', name: 'rstHow', desc: '', args: []);
  }

  /// `Replace what is ticked and restart the broker once (a backup of what it replaces is made first)`
  String get rstReplace {
    return Intl.message(
      'Replace what is ticked and restart the broker once (a backup of what it replaces is made first)',
      name: 'rstReplace',
      desc: '',
      args: [],
    );
  }

  /// `Add only: links and storage nodes that do not exist yet; nothing replaced, no restart`
  String get rstAdd {
    return Intl.message(
      'Add only: links and storage nodes that do not exist yet; nothing replaced, no restart',
      name: 'rstAdd',
      desc: '',
      args: [],
    );
  }

  /// `Replace the site's keys: {files}`
  String rstReplaceKeys(Object files) {
    return Intl.message(
      'Replace the site\'s keys: $files',
      name: 'rstReplaceKeys',
      desc: '',
      args: [files],
    );
  }

  /// `Replace the site's keys with another CA: links, operators and peer brokers enrol again`
  String get rstReplaceKeysOther {
    return Intl.message(
      'Replace the site\'s keys with another CA: links, operators and peer brokers enrol again',
      name: 'rstReplaceKeysOther',
      desc: '',
      args: [],
    );
  }

  /// `Accept the rights and network the packages of the file ask for`
  String get rstAcceptPackages {
    return Intl.message(
      'Accept the rights and network the packages of the file ask for',
      name: 'rstAcceptPackages',
      desc: '',
      args: [],
    );
  }

  /// `Accept the rights and network the links of the file ask for`
  String get rstAcceptLinks {
    return Intl.message(
      'Accept the rights and network the links of the file ask for',
      name: 'rstAcceptLinks',
      desc: '',
      args: [],
    );
  }

  /// `A backup of what it replaces is made first`
  String get rstReplaceNote {
    return Intl.message(
      'A backup of what it replaces is made first',
      name: 'rstReplaceNote',
      desc: '',
      args: [],
    );
  }

  /// `Nothing is replaced`
  String get rstAddNote {
    return Intl.message(
      'Nothing is replaced',
      name: 'rstAddNote',
      desc: '',
      args: [],
    );
  }

  /// `Restore and restart`
  String get rstDoReplace {
    return Intl.message(
      'Restore and restart',
      name: 'rstDoReplace',
      desc: '',
      args: [],
    );
  }

  /// `Add`
  String get rstDoAdd {
    return Intl.message('Add', name: 'rstDoAdd', desc: '', args: []);
  }

  /// `Tick a section this mode takes`
  String get rstNothingTicked {
    return Intl.message(
      'Tick a section this mode takes',
      name: 'rstNothingTicked',
      desc: '',
      args: [],
    );
  }

  /// `Tick Replace the site's keys first`
  String get rstConfirmKeys {
    return Intl.message(
      'Tick Replace the site\'s keys first',
      name: 'rstConfirmKeys',
      desc: '',
      args: [],
    );
  }

  /// `Backups`
  String get bakCard {
    return Intl.message('Backups', name: 'bakCard', desc: '', args: []);
  }

  /// `Made while the broker runs, kept on it for {days, plural, one{{days} day} other{{days} days}}. Download one or send it to a file store.`
  String bakCardNote(num days) {
    return Intl.message(
      'Made while the broker runs, kept on it for ${Intl.plural(days, one: '$days day', other: '$days days')}. Download one or send it to a file store.',
      name: 'bakCardNote',
      desc: '',
      args: [days],
    );
  }

  /// `This broker has no backups from Studio (it runs a wyrmd before ADR 0048). Use the commands below.`
  String get bakCardOld {
    return Intl.message(
      'This broker has no backups from Studio (it runs a wyrmd before ADR 0048). Use the commands below.',
      name: 'bakCardOld',
      desc: '',
      args: [],
    );
  }

  /// `No backup is kept on the broker.`
  String get bakCardEmpty {
    return Intl.message(
      'No backup is kept on the broker.',
      name: 'bakCardEmpty',
      desc: '',
      args: [],
    );
  }

  /// `Restore…`
  String get bakRestore {
    return Intl.message('Restore…', name: 'bakRestore', desc: '', args: []);
  }

  /// `Back up…`
  String get bakBackUp {
    return Intl.message('Back up…', name: 'bakBackUp', desc: '', args: []);
  }

  /// `being made · {percent} %`
  String bakRowRunning(Object percent) {
    return Intl.message(
      'being made · $percent %',
      name: 'bakRowRunning',
      desc: '',
      args: [percent],
    );
  }

  /// `failed`
  String get bakRowFailed {
    return Intl.message('failed', name: 'bakRowFailed', desc: '', args: []);
  }

  /// `sending · {percent} %`
  String bakRowSending(Object percent) {
    return Intl.message(
      'sending · $percent %',
      name: 'bakRowSending',
      desc: '',
      args: [percent],
    );
  }

  /// `broker`
  String get bakKindFull {
    return Intl.message('broker', name: 'bakKindFull', desc: '', args: []);
  }

  /// `link {link}`
  String bakKindLink(Object link) {
    return Intl.message(
      'link $link',
      name: 'bakKindLink',
      desc: '',
      args: [link],
    );
  }

  /// `before an update`
  String get bakKindPreUpdate {
    return Intl.message(
      'before an update',
      name: 'bakKindPreUpdate',
      desc: '',
      args: [],
    );
  }

  /// `before a restore`
  String get bakKindPreRestore {
    return Intl.message(
      'before a restore',
      name: 'bakKindPreRestore',
      desc: '',
      args: [],
    );
  }

  /// `Open`
  String get bakOpen {
    return Intl.message('Open', name: 'bakOpen', desc: '', args: []);
  }

  /// `Remove {name}?`
  String bakRemoveTitle(Object name) {
    return Intl.message(
      'Remove $name?',
      name: 'bakRemoveTitle',
      desc: '',
      args: [name],
    );
  }

  /// `The file is deleted from the broker. A copy you downloaded or sent stays.`
  String get bakRemoveNote {
    return Intl.message(
      'The file is deleted from the broker. A copy you downloaded or sent stays.',
      name: 'bakRemoveNote',
      desc: '',
      args: [],
    );
  }

  /// `When the broker does not start`
  String get bakOffline {
    return Intl.message(
      'When the broker does not start',
      name: 'bakOffline',
      desc: '',
      args: [],
    );
  }

  /// `Back up…`
  String get actBackUp {
    return Intl.message('Back up…', name: 'actBackUp', desc: '', args: []);
  }

  /// `One file with its settings, private data and package; restore it here or on another broker.`
  String get actBackUpNote {
    return Intl.message(
      'One file with its settings, private data and package; restore it here or on another broker.',
      name: 'actBackUpNote',
      desc: '',
      args: [],
    );
  }

  /// `Backup`
  String get groupBackup {
    return Intl.message('Backup', name: 'groupBackup', desc: '', args: []);
  }

  /// `Remove it from the broker`
  String get bakRemoveRow {
    return Intl.message(
      'Remove it from the broker',
      name: 'bakRemoveRow',
      desc: '',
      args: [],
    );
  }

  /// `From a backup`
  String get fromBackup {
    return Intl.message(
      'From a backup',
      name: 'fromBackup',
      desc: '',
      args: [],
    );
  }

  /// `A link backup (.wyrm-link) made by Back up… on a link: its settings, private data and package. It comes back under its own id or a new one.`
  String get fromBackupNote {
    return Intl.message(
      'A link backup (.wyrm-link) made by Back up… on a link: its settings, private data and package. It comes back under its own id or a new one.',
      name: 'fromBackupNote',
      desc: '',
      args: [],
    );
  }

  /// `Choose a .wyrm-link file`
  String get chooseBackupFile {
    return Intl.message(
      'Choose a .wyrm-link file',
      name: 'chooseBackupFile',
      desc: '',
      args: [],
    );
  }

  /// `A link {id} exists on this broker: it is replaced in place (same driver and mode), and a restore point of it is taken first.`
  String backupReplaces(Object id) {
    return Intl.message(
      'A link $id exists on this broker: it is replaced in place (same driver and mode), and a restore point of it is taken first.',
      name: 'backupReplaces',
      desc: '',
      args: [id],
    );
  }

  /// `Passphrase of the backup`
  String get backupPassphrase {
    return Intl.message(
      'Passphrase of the backup',
      name: 'backupPassphrase',
      desc: '',
      args: [],
    );
  }

  /// `Only for a backup sealed with one. One sealed for its site needs none and opens only on a broker with that site's keys. Studio never stores it.`
  String get backupPassphraseNote {
    return Intl.message(
      'Only for a backup sealed with one. One sealed for its site needs none and opens only on a broker with that site\'s keys. Studio never stores it.',
      name: 'backupPassphraseNote',
      desc: '',
      args: [],
    );
  }

  /// `Needed when the link has grants or a network allowlist: without it the broker lists them and installs nothing. Its token, certificate and requester key are new.`
  String get backupRightsNote {
    return Intl.message(
      'Needed when the link has grants or a network allowlist: without it the broker lists them and installs nothing. Its token, certificate and requester key are new.',
      name: 'backupRightsNote',
      desc: '',
      args: [],
    );
  }

  /// `the broker asks if needed`
  String get backupRightsAsk {
    return Intl.message(
      'the broker asks if needed',
      name: 'backupRightsAsk',
      desc: '',
      args: [],
    );
  }

  /// `A link backup is one file with what a link needs to come back. Studio reads its manifest here; the broker checks all of it as a new link.`
  String get whyBringBackup {
    return Intl.message(
      'A link backup is one file with what a link needs to come back. Studio reads its manifest here; the broker checks all of it as a new link.',
      name: 'whyBringBackup',
      desc: '',
      args: [],
    );
  }

  /// `Keep its id to restore it, or give a new one to make a second link. The mode is the one it ran in.`
  String get whyRunBackup {
    return Intl.message(
      'Keep its id to restore it, or give a new one to make a second link. The mode is the one it ran in.',
      name: 'whyRunBackup',
      desc: '',
      args: [],
    );
  }

  /// `Update {site} to wyrmd {version}`
  String bupTitle(Object site, Object version) {
    return Intl.message(
      'Update $site to wyrmd $version',
      name: 'bupTitle',
      desc: '',
      args: [site, version],
    );
  }

  /// `From the release channel of this broker · the broker restarts once`
  String get bupSub {
    return Intl.message(
      'From the release channel of this broker · the broker restarts once',
      name: 'bupSub',
      desc: '',
      args: [],
    );
  }

  /// `Checked before anything changes`
  String get bupChecked {
    return Intl.message(
      'Checked before anything changes',
      name: 'bupChecked',
      desc: '',
      args: [],
    );
  }

  /// `The release is signed`
  String get bupCheckSigned {
    return Intl.message(
      'The release is signed',
      name: 'bupCheckSigned',
      desc: '',
      args: [],
    );
  }

  /// `The Ed25519 signature of the release key and the SHA-256 of the archive.`
  String get bupCheckSignedNote {
    return Intl.message(
      'The Ed25519 signature of the release key and the SHA-256 of the archive.',
      name: 'bupCheckSignedNote',
      desc: '',
      args: [],
    );
  }

  /// `The new binary accepts this configuration`
  String get bupCheckConfig {
    return Intl.message(
      'The new binary accepts this configuration',
      name: 'bupCheckConfig',
      desc: '',
      args: [],
    );
  }

  /// `The new wyrmd runs its check on the configuration of this broker.`
  String get bupCheckConfigNote {
    return Intl.message(
      'The new wyrmd runs its check on the configuration of this broker.',
      name: 'bupCheckConfigNote',
      desc: '',
      args: [],
    );
  }

  /// `Room for it`
  String get bupCheckRoom {
    return Intl.message(
      'Room for it',
      name: 'bupCheckRoom',
      desc: '',
      args: [],
    );
  }

  /// `The binary and the pre-update backup fit the disk.`
  String get bupCheckRoomNote {
    return Intl.message(
      'The binary and the pre-update backup fit the disk.',
      name: 'bupCheckRoomNote',
      desc: '',
      args: [],
    );
  }

  /// `A store format may move`
  String get bupCheckSchema {
    return Intl.message(
      'A store format may move',
      name: 'bupCheckSchema',
      desc: '',
      args: [],
    );
  }

  /// `If the new version writes a newer SCHEMA, {version} cannot read it afterwards: a rollback restores the pre-update backup of the control plane, so changes made after the update are lost on rollback.`
  String bupCheckSchemaNote(Object version) {
    return Intl.message(
      'If the new version writes a newer SCHEMA, $version cannot read it afterwards: a rollback restores the pre-update backup of the control plane, so changes made after the update are lost on rollback.',
      name: 'bupCheckSchemaNote',
      desc: '',
      args: [version],
    );
  }

  /// `A standby is updated first`
  String get bupCheckStandby {
    return Intl.message(
      'A standby is updated first',
      name: 'bupCheckStandby',
      desc: '',
      args: [],
    );
  }

  /// `When a standby follows this broker and the release changes the replication protocol, the broker refuses until the standby runs the new version.`
  String get bupCheckStandbyNote {
    return Intl.message(
      'When a standby follows this broker and the release changes the replication protocol, the broker refuses until the standby runs the new version.',
      name: 'bupCheckStandbyNote',
      desc: '',
      args: [],
    );
  }

  /// `How it goes`
  String get bupHow {
    return Intl.message('How it goes', name: 'bupHow', desc: '', args: []);
  }

  /// `Pre-update backup of the control plane, secrets sealed (kept until the update is confirmed).`
  String get bupStep1 {
    return Intl.message(
      'Pre-update backup of the control plane, secrets sealed (kept until the update is confirmed).',
      name: 'bupStep1',
      desc: '',
      args: [],
    );
  }

  /// `The new binary is staged beside the current one; {version} stays on disk.`
  String bupStep2(Object version) {
    return Intl.message(
      'The new binary is staged beside the current one; $version stays on disk.',
      name: 'bupStep2',
      desc: '',
      args: [version],
    );
  }

  /// `The broker stops cleanly and the service manager starts {version} (about 5–15 s without the broker).`
  String bupStep3(Object version) {
    return Intl.message(
      'The broker stops cleanly and the service manager starts $version (about 5–15 s without the broker).',
      name: 'bupStep3',
      desc: '',
      args: [version],
    );
  }

  /// `{version} runs on trial: it must have the router, the gateway and its links back within 3 min.`
  String bupStep4(Object version) {
    return Intl.message(
      '$version runs on trial: it must have the router, the gateway and its links back within 3 min.',
      name: 'bupStep4',
      desc: '',
      args: [version],
    );
  }

  /// `Then it confirms itself. If it does not, the next start goes back to {version} with the backup of step 1.`
  String bupStep5(Object version) {
    return Intl.message(
      'Then it confirms itself. If it does not, the next start goes back to $version with the backup of step 1.',
      name: 'bupStep5',
      desc: '',
      args: [version],
    );
  }

  /// `Type {site} to confirm`
  String bupType(Object site) {
    return Intl.message(
      'Type $site to confirm',
      name: 'bupType',
      desc: '',
      args: [site],
    );
  }

  /// `Needs config on sys · audited`
  String get bupNeedsConfig {
    return Intl.message(
      'Needs config on sys · audited',
      name: 'bupNeedsConfig',
      desc: '',
      args: [],
    );
  }

  /// `Back up and update`
  String get bupDo {
    return Intl.message(
      'Back up and update',
      name: 'bupDo',
      desc: '',
      args: [],
    );
  }

  /// `Updating {site}`
  String bupUpdating(Object site) {
    return Intl.message(
      'Updating $site',
      name: 'bupUpdating',
      desc: '',
      args: [site],
    );
  }

  /// `restarting`
  String get bupPillRestarting {
    return Intl.message(
      'restarting',
      name: 'bupPillRestarting',
      desc: '',
      args: [],
    );
  }

  /// `This screen reconnects by itself.`
  String get bupUpdatingSub {
    return Intl.message(
      'This screen reconnects by itself.',
      name: 'bupUpdatingSub',
      desc: '',
      args: [],
    );
  }

  /// `{site} is restarting on {version}`
  String bupRestarting(Object site, Object version) {
    return Intl.message(
      '$site is restarting on $version',
      name: 'bupRestarting',
      desc: '',
      args: [site, version],
    );
  }

  /// `The gateway is back; the new version is on trial.`
  String get bupOnTrial {
    return Intl.message(
      'The gateway is back; the new version is on trial.',
      name: 'bupOnTrial',
      desc: '',
      args: [],
    );
  }

  /// `Studio lost the gateway and tries again by itself · {time}`
  String bupLost(Object time) {
    return Intl.message(
      'Studio lost the gateway and tries again by itself · $time',
      name: 'bupLost',
      desc: '',
      args: [time],
    );
  }

  /// `Pre-update backup`
  String get bupDonePreBackup {
    return Intl.message(
      'Pre-update backup',
      name: 'bupDonePreBackup',
      desc: '',
      args: [],
    );
  }

  /// `{version} staged`
  String bupDoneStaged(Object version) {
    return Intl.message(
      '$version staged',
      name: 'bupDoneStaged',
      desc: '',
      args: [version],
    );
  }

  /// `Stopped on {from}, started on {to}`
  String bupDoneRestart(Object from, Object to) {
    return Intl.message(
      'Stopped on $from, started on $to',
      name: 'bupDoneRestart',
      desc: '',
      args: [from, to],
    );
  }

  /// `Router, gateway, links back`
  String get bupDoneBack {
    return Intl.message(
      'Router, gateway, links back',
      name: 'bupDoneBack',
      desc: '',
      args: [],
    );
  }

  /// `Confirmed`
  String get bupDoneConfirmed {
    return Intl.message(
      'Confirmed',
      name: 'bupDoneConfirmed',
      desc: '',
      args: [],
    );
  }

  /// `Links on other machines walk to their next endpoint or wait; devices keep their last outputs. Values recorded by links during the restart are not lost if the link buffers them.`
  String get bupMeanwhile {
    return Intl.message(
      'Links on other machines walk to their next endpoint or wait; devices keep their last outputs. Values recorded by links during the restart are not lost if the link buffers them.',
      name: 'bupMeanwhile',
      desc: '',
      args: [],
    );
  }

  /// `Closing Studio does not stop it.`
  String get bupClosing {
    return Intl.message(
      'Closing Studio does not stop it.',
      name: 'bupClosing',
      desc: '',
      args: [],
    );
  }

  /// `Hide`
  String get bupHide {
    return Intl.message('Hide', name: 'bupHide', desc: '', args: []);
  }

  /// `Reconnecting…`
  String get bupReconnecting {
    return Intl.message(
      'Reconnecting…',
      name: 'bupReconnecting',
      desc: '',
      args: [],
    );
  }

  /// `{site} updated`
  String bupUpdated(Object site) {
    return Intl.message(
      '$site updated',
      name: 'bupUpdated',
      desc: '',
      args: [site],
    );
  }

  /// `{site} runs {version}`
  String bupRuns(Object site, Object version) {
    return Intl.message(
      '$site runs $version',
      name: 'bupRuns',
      desc: '',
      args: [site, version],
    );
  }

  /// `The update is confirmed; {version} and the pre-update backup are kept for a rollback.`
  String bupRunsNote(Object version) {
    return Intl.message(
      'The update is confirmed; $version and the pre-update backup are kept for a rollback.',
      name: 'bupRunsNote',
      desc: '',
      args: [version],
    );
  }

  /// `Version`
  String get bupFactVersion {
    return Intl.message('Version', name: 'bupFactVersion', desc: '', args: []);
  }

  /// `Without the broker`
  String get bupFactDown {
    return Intl.message(
      'Without the broker',
      name: 'bupFactDown',
      desc: '',
      args: [],
    );
  }

  /// `{n} s`
  String bupSeconds(Object n) {
    return Intl.message('$n s', name: 'bupSeconds', desc: '', args: [n]);
  }

  /// `Links back`
  String get bupFactLinks {
    return Intl.message('Links back', name: 'bupFactLinks', desc: '', args: []);
  }

  /// `{back} of {all} in {seconds} s`
  String bupLinksBack(Object back, Object all, Object seconds) {
    return Intl.message(
      '$back of $all in $seconds s',
      name: 'bupLinksBack',
      desc: '',
      args: [back, all, seconds],
    );
  }

  /// `Roll back`
  String get bupFactRollBack {
    return Intl.message(
      'Roll back',
      name: 'bupFactRollBack',
      desc: '',
      args: [],
    );
  }

  /// `possible until {when}`
  String bupRollBackUntil(Object when) {
    return Intl.message(
      'possible until $when',
      name: 'bupRollBackUntil',
      desc: '',
      args: [when],
    );
  }

  /// `Audit`
  String get bupFactAudit {
    return Intl.message('Audit', name: 'bupFactAudit', desc: '', args: []);
  }

  /// `Update rolled back`
  String get bupRolledBack {
    return Intl.message(
      'Update rolled back',
      name: 'bupRolledBack',
      desc: '',
      args: [],
    );
  }

  /// `Back on {version}`
  String bupBackOn(Object version) {
    return Intl.message(
      'Back on $version',
      name: 'bupBackOn',
      desc: '',
      args: [version],
    );
  }

  /// `{tried} did not pass its trial start. The next start went back to {version} and restored the control plane from the pre-update backup.`
  String bupBackOnNote(Object tried, Object version) {
    return Intl.message(
      '$tried did not pass its trial start. The next start went back to $version and restored the control plane from the pre-update backup.',
      name: 'bupBackOnNote',
      desc: '',
      args: [tried, version],
    );
  }

  /// `Tried`
  String get bupFactTried {
    return Intl.message('Tried', name: 'bupFactTried', desc: '', args: []);
  }

  /// `Reason`
  String get bupFactReason {
    return Intl.message('Reason', name: 'bupFactReason', desc: '', args: []);
  }

  /// `Now`
  String get bupFactNow {
    return Intl.message('Now', name: 'bupFactNow', desc: '', args: []);
  }

  /// `Open the log of {version}`
  String bupOpenLog(Object version) {
    return Intl.message(
      'Open the log of $version',
      name: 'bupOpenLog',
      desc: '',
      args: [version],
    );
  }

  /// `container`
  String get bupPillContainer {
    return Intl.message(
      'container',
      name: 'bupPillContainer',
      desc: '',
      args: [],
    );
  }

  /// `This broker does not replace itself (updates.mode: "external": a container or a distribution package). The image is changed where the container is defined, and the data volume carries the state across.`
  String get bupExternal {
    return Intl.message(
      'This broker does not replace itself (updates.mode: "external": a container or a distribution package). The image is changed where the container is defined, and the data volume carries the state across.',
      name: 'bupExternal',
      desc: '',
      args: [],
    );
  }

  /// `Studio still makes the backup for you before you do it.`
  String get bupExternalBackup {
    return Intl.message(
      'Studio still makes the backup for you before you do it.',
      name: 'bupExternalBackup',
      desc: '',
      args: [],
    );
  }

  /// `Make the backup`
  String get bupMakeBackup {
    return Intl.message(
      'Make the backup',
      name: 'bupMakeBackup',
      desc: '',
      args: [],
    );
  }

  /// `Roll back {site} to {version}?`
  String bupRollBackTitle(Object site, Object version) {
    return Intl.message(
      'Roll back $site to $version?',
      name: 'bupRollBackTitle',
      desc: '',
      args: [site, version],
    );
  }

  /// `The broker restarts on the version before and restores the pre-update backup of its control plane. Changes made after the update are lost.`
  String get bupRollBackNote {
    return Intl.message(
      'The broker restarts on the version before and restores the pre-update backup of its control plane. Changes made after the update are lost.',
      name: 'bupRollBackNote',
      desc: '',
      args: [],
    );
  }

  /// `Broker version`
  String get bupCard {
    return Intl.message('Broker version', name: 'bupCard', desc: '', args: []);
  }

  /// `{version} · {latest} is available`
  String bupCardAvailable(Object version, Object latest) {
    return Intl.message(
      '$version · $latest is available',
      name: 'bupCardAvailable',
      desc: '',
      args: [version, latest],
    );
  }

  /// `{version} · up to date`
  String bupCardCurrent(Object version) {
    return Intl.message(
      '$version · up to date',
      name: 'bupCardCurrent',
      desc: '',
      args: [version],
    );
  }

  /// `{version} is on trial`
  String bupCardTrial(Object version) {
    return Intl.message(
      '$version is on trial',
      name: 'bupCardTrial',
      desc: '',
      args: [version],
    );
  }

  /// `{version} · the update was rolled back`
  String bupCardRolledBack(Object version) {
    return Intl.message(
      '$version · the update was rolled back',
      name: 'bupCardRolledBack',
      desc: '',
      args: [version],
    );
  }

  /// `Update…`
  String get bupUpdate {
    return Intl.message('Update…', name: 'bupUpdate', desc: '', args: []);
  }

  /// `Show…`
  String get bupShow {
    return Intl.message('Show…', name: 'bupShow', desc: '', args: []);
  }

  /// `The offline way, for a broker that does not start or a host without Studio: a copy of data_dir made on the host. The steps, ready to copy:`
  String get bakOfflineNote {
    return Intl.message(
      'The offline way, for a broker that does not start or a host without Studio: a copy of data_dir made on the host. The steps, ready to copy:',
      name: 'bakOfflineNote',
      desc: '',
      args: [],
    );
  }

  /// `The backup was applied; the broker runs on it`
  String get rstApplied {
    return Intl.message(
      'The backup was applied; the broker runs on it',
      name: 'rstApplied',
      desc: '',
      args: [],
    );
  }

  /// `The restore was not applied`
  String get rstNotApplied {
    return Intl.message(
      'The restore was not applied',
      name: 'rstNotApplied',
      desc: '',
      args: [],
    );
  }

  /// `The broker put everything back and runs on the state it had. The plan and the reason are kept on the host in data_dir/restore.failed.`
  String get rstNotAppliedNote {
    return Intl.message(
      'The broker put everything back and runs on the state it had. The plan and the reason are kept on the host in data_dir/restore.failed.',
      name: 'rstNotAppliedNote',
      desc: '',
      args: [],
    );
  }

  /// `The broker is back`
  String get rstUnknown {
    return Intl.message(
      'The broker is back',
      name: 'rstUnknown',
      desc: '',
      args: [],
    );
  }

  /// `Its audit shows neither restore_applied nor restore_failed yet. Look at System › Log before you rely on the restore.`
  String get rstUnknownNote {
    return Intl.message(
      'Its audit shows neither restore_applied nor restore_failed yet. Look at System › Log before you rely on the restore.',
      name: 'rstUnknownNote',
      desc: '',
      args: [],
    );
  }

  /// `The broker did not come back for this session`
  String get rstLost {
    return Intl.message(
      'The broker did not come back for this session',
      name: 'rstLost',
      desc: '',
      args: [],
    );
  }

  /// `It may still be starting, or it runs with other keys: after a restore of Keys and secrets this session is no longer the site's. Log in again; if the gateway does not answer, look at the broker on its host.`
  String get rstLostNote {
    return Intl.message(
      'It may still be starting, or it runs with other keys: after a restore of Keys and secrets this session is no longer the site\'s. Log in again; if the gateway does not answer, look at the broker on its host.',
      name: 'rstLostNote',
      desc: '',
      args: [],
    );
  }

  /// `Log in again`
  String get rstLogIn {
    return Intl.message('Log in again', name: 'rstLogIn', desc: '', args: []);
  }

  /// `Versions of {package}`
  String updVersionsOf(Object package) {
    return Intl.message(
      'Versions of $package',
      name: 'updVersionsOf',
      desc: '',
      args: [package],
    );
  }

  /// `This package was not updated on this broker yet.`
  String get updNeverUpdated {
    return Intl.message(
      'This package was not updated on this broker yet.',
      name: 'updNeverUpdated',
      desc: '',
      args: [],
    );
  }

  /// `This broker makes no backups for Studio (a wyrmd before ADR 0048).`
  String get bakNoBackups {
    return Intl.message(
      'This broker makes no backups for Studio (a wyrmd before ADR 0048).',
      name: 'bakNoBackups',
      desc: '',
      args: [],
    );
  }

  /// `{n, plural, =1{Plan · 1 step} other{Plan · {n} steps}}`
  String planSteps(num n) {
    return Intl.plural(
      n,
      one: 'Plan · 1 step',
      other: 'Plan · $n steps',
      name: 'planSteps',
      desc: '',
      args: [n],
    );
  }

  /// `awaiting approval · checked`
  String get planChecked {
    return Intl.message(
      'awaiting approval · checked',
      name: 'planChecked',
      desc: '',
      args: [],
    );
  }

  /// `The lines after “why” and under “the assistant says” come from the model; a warning on the yellow band is the link's own check. Read the key and the arguments of each step: they are what runs.`
  String get planWhyNote {
    return Intl.message(
      'The lines after “why” and under “the assistant says” come from the model; a warning on the yellow band is the link\'s own check. Read the key and the arguments of each step: they are what runs.',
      name: 'planWhyNote',
      desc: '',
      args: [],
    );
  }

  /// `checked against the live tree`
  String get checkNow {
    return Intl.message(
      'checked against the live tree',
      name: 'checkNow',
      desc: '',
      args: [],
    );
  }

  /// `checked when it runs: an earlier step makes this node`
  String get checkAtRun {
    return Intl.message(
      'checked when it runs: an earlier step makes this node',
      name: 'checkAtRun',
      desc: '',
      args: [],
    );
  }

  /// `needs step {n}`
  String planNeedsStep(Object n) {
    return Intl.message(
      'needs step $n',
      name: 'planNeedsStep',
      desc: '',
      args: [n],
    );
  }

  /// `new flow`
  String get proposalNew {
    return Intl.message('new flow', name: 'proposalNew', desc: '', args: []);
  }

  /// `changes version {base}`
  String proposalChanged(Object base) {
    return Intl.message(
      'changes version $base',
      name: 'proposalChanged',
      desc: '',
      args: [base],
    );
  }

  /// `changes version {base}: brings back version {version}`
  String proposalRestores(Object base, Object version) {
    return Intl.message(
      'changes version $base: brings back version $version',
      name: 'proposalRestores',
      desc: '',
      args: [base, version],
    );
  }

  /// `{n, plural, =1{Commands 1 target; you sign for it} other{Commands {n} targets; you sign for each}}`
  String proposalCommands(num n) {
    return Intl.plural(
      n,
      one: 'Commands 1 target; you sign for it',
      other: 'Commands $n targets; you sign for each',
      name: 'proposalCommands',
      desc: '',
      args: [n],
    );
  }

  /// `Commands nothing`
  String get proposalNoCommands {
    return Intl.message(
      'Commands nothing',
      name: 'proposalNoCommands',
      desc: '',
      args: [],
    );
  }

  /// `{n, plural, =1{Reads 1 key} other{Reads {n} keys}}`
  String proposalSources(num n) {
    return Intl.plural(
      n,
      one: 'Reads 1 key',
      other: 'Reads $n keys',
      name: 'proposalSources',
      desc: '',
      args: [n],
    );
  }

  /// `Reads nothing`
  String get proposalNoSources {
    return Intl.message(
      'Reads nothing',
      name: 'proposalNoSources',
      desc: '',
      args: [],
    );
  }

  /// `Open in the flow editor`
  String get proposalOpen {
    return Intl.message(
      'Open in the flow editor',
      name: 'proposalOpen',
      desc: '',
      args: [],
    );
  }

  /// `The editor opens it as a draft, not deployed. Approve deploys the flow as it is proposed here, without changes made in the editor.`
  String get proposalOpenNote {
    return Intl.message(
      'The editor opens it as a draft, not deployed. Approve deploys the flow as it is proposed here, without changes made in the editor.',
      name: 'proposalOpenNote',
      desc: '',
      args: [],
    );
  }

  /// `The flow editor holds changes of {flow} that are not deployed. Deploy or undo them first.`
  String proposalUnsaved(Object flow) {
    return Intl.message(
      'The flow editor holds changes of $flow that are not deployed. Deploy or undo them first.',
      name: 'proposalUnsaved',
      desc: '',
      args: [flow],
    );
  }

  /// `The flow editor cannot draw this definition: {field}`
  String proposalUnreadable(Object field) {
    return Intl.message(
      'The flow editor cannot draw this definition: $field',
      name: 'proposalUnreadable',
      desc: '',
      args: [field],
    );
  }

  /// `{flow} changed since it was proposed`
  String proposalOutdated(Object flow) {
    return Intl.message(
      '$flow changed since it was proposed',
      name: 'proposalOutdated',
      desc: '',
      args: [flow],
    );
  }

  /// `The editor shows the deployed version. Ask the assistant for a new plan.`
  String get proposalOutdatedLine {
    return Intl.message(
      'The editor shows the deployed version. Ask the assistant for a new plan.',
      name: 'proposalOutdatedLine',
      desc: '',
      args: [],
    );
  }

  /// `{s} s`
  String planSleep(Object s) {
    return Intl.message('$s s', name: 'planSleep', desc: '', args: [s]);
  }

  /// `timeout {s} s`
  String planTimeout(Object s) {
    return Intl.message(
      'timeout $s s',
      name: 'planTimeout',
      desc: '',
      args: [s],
    );
  }

  /// `awaiting your answer`
  String get taskAwaitingAnswer {
    return Intl.message(
      'awaiting your answer',
      name: 'taskAwaitingAnswer',
      desc: '',
      args: [],
    );
  }

  /// `The plan waits for approval. Nothing runs before it.`
  String get planWaiting {
    return Intl.message(
      'The plan waits for approval. Nothing runs before it.',
      name: 'planWaiting',
      desc: '',
      args: [],
    );
  }

  /// `by {who}`
  String taskBy(Object who) {
    return Intl.message('by $who', name: 'taskBy', desc: '', args: [who]);
  }

  /// `failed at step {n}`
  String taskFailedAt(Object n) {
    return Intl.message(
      'failed at step $n',
      name: 'taskFailedAt',
      desc: '',
      args: [n],
    );
  }

  /// `nothing changed`
  String get taskNoChanges {
    return Intl.message(
      'nothing changed',
      name: 'taskNoChanges',
      desc: '',
      args: [],
    );
  }

  /// `{n, plural, =1{Approve 1 change and run} other{Approve {n} changes and run}}`
  String approveCount(num n) {
    return Intl.plural(
      n,
      one: 'Approve 1 change and run',
      other: 'Approve $n changes and run',
      name: 'approveCount',
      desc: '',
      args: [n],
    );
  }

  /// `Signs one token per ticked step with your rights ({role}). Unticked steps are left out.`
  String approveSigns(Object role) {
    return Intl.message(
      'Signs one token per ticked step with your rights ($role). Unticked steps are left out.',
      name: 'approveSigns',
      desc: '',
      args: [role],
    );
  }

  /// `Tick at least one step.`
  String get approveNone {
    return Intl.message(
      'Tick at least one step.',
      name: 'approveNone',
      desc: '',
      args: [],
    );
  }

  /// `This task is on site {site}. This gateway signs approvals only for tasks of its own site. Approve it through the gateway of {site}.`
  String approveOtherSite(Object site) {
    return Intl.message(
      'This task is on site $site. This gateway signs approvals only for tasks of its own site. Approve it through the gateway of $site.',
      name: 'approveOtherSite',
      desc: '',
      args: [site],
    );
  }

  /// `The approval was refused; the task still waits. {why}`
  String approveRefused(Object why) {
    return Intl.message(
      'The approval was refused; the task still waits. $why',
      name: 'approveRefused',
      desc: '',
      args: [why],
    );
  }

  /// `the plan or its ticks changed after they were shown. Read the plan again and approve what it says now.`
  String get approveRefusedChanged {
    return Intl.message(
      'the plan or its ticks changed after they were shown. Read the plan again and approve what it says now.',
      name: 'approveRefusedChanged',
      desc: '',
      args: [],
    );
  }

  /// `the arguments of step {step} are masked: its schema is not known. Show them, then approve.`
  String approveRefusedUnseen(int step) {
    return Intl.message(
      'the arguments of step $step are masked: its schema is not known. Show them, then approve.',
      name: 'approveRefusedUnseen',
      desc: '',
      args: [step],
    );
  }

  /// `Untick the step it names and approve the rest. When the plan is done, ask for the steps left out as a follow-up: they are approved then.`
  String get approveRefusedHint {
    return Intl.message(
      'Untick the step it names and approve the rest. When the plan is done, ask for the steps left out as a follow-up: they are approved then.',
      name: 'approveRefusedHint',
      desc: '',
      args: [],
    );
  }

  /// `skipped: needs step {n}`
  String stepSkippedNeeds(Object n) {
    return Intl.message(
      'skipped: needs step $n',
      name: 'stepSkippedNeeds',
      desc: '',
      args: [n],
    );
  }

  /// `left out: it will not run`
  String get stepLeftOut {
    return Intl.message(
      'left out: it will not run',
      name: 'stepLeftOut',
      desc: '',
      args: [],
    );
  }

  /// `Reject the plan?`
  String get rejectPlanTitle {
    return Intl.message(
      'Reject the plan?',
      name: 'rejectPlanTitle',
      desc: '',
      args: [],
    );
  }

  /// `The plan is not run. The reason is kept in the task's record.`
  String get rejectPlanNote {
    return Intl.message(
      'The plan is not run. The reason is kept in the task\'s record.',
      name: 'rejectPlanNote',
      desc: '',
      args: [],
    );
  }

  /// `Reason`
  String get rejectPlanHint {
    return Intl.message('Reason', name: 'rejectPlanHint', desc: '', args: []);
  }

  /// `Ask for the steps left out`
  String get followUpLeftOut {
    return Intl.message(
      'Ask for the steps left out',
      name: 'followUpLeftOut',
      desc: '',
      args: [],
    );
  }

  /// `Do the steps that were left out of the plan of task {task}: {steps}.`
  String followUpAsk(Object task, Object steps) {
    return Intl.message(
      'Do the steps that were left out of the plan of task $task: $steps.',
      name: 'followUpAsk',
      desc: '',
      args: [task, steps],
    );
  }

  /// `The task is done. Steps left out: {steps}. Ask for them as a follow-up; its plan is approved on its own.`
  String doneLeftOutNote(Object steps) {
    return Intl.message(
      'The task is done. Steps left out: $steps. Ask for them as a follow-up; its plan is approved on its own.',
      name: 'doneLeftOutNote',
      desc: '',
      args: [steps],
    );
  }

  /// `Run · step {n} of {of}`
  String runTitle(Object n, Object of) {
    return Intl.message(
      'Run · step $n of $of',
      name: 'runTitle',
      desc: '',
      args: [n, of],
    );
  }

  /// `Run · {of} steps`
  String runTitleEnded(Object of) {
    return Intl.message(
      'Run · $of steps',
      name: 'runTitleEnded',
      desc: '',
      args: [of],
    );
  }

  /// `running…`
  String get runRunning {
    return Intl.message('running…', name: 'runRunning', desc: '', args: []);
  }

  /// `waiting`
  String get runWaiting {
    return Intl.message('waiting', name: 'runWaiting', desc: '', args: []);
  }

  /// `not run`
  String get runNotRun {
    return Intl.message('not run', name: 'runNotRun', desc: '', args: []);
  }

  /// `stops at the first step that fails`
  String get runStopsNote {
    return Intl.message(
      'stops at the first step that fails',
      name: 'runStopsNote',
      desc: '',
      args: [],
    );
  }

  /// `all steps passed`
  String get runPassed {
    return Intl.message(
      'all steps passed',
      name: 'runPassed',
      desc: '',
      args: [],
    );
  }

  /// `all steps passed · {s} s`
  String runPassedIn(Object s) {
    return Intl.message(
      'all steps passed · $s s',
      name: 'runPassedIn',
      desc: '',
      args: [s],
    );
  }

  /// `done · steps left out: {steps}`
  String runPassedLeftOut(Object steps) {
    return Intl.message(
      'done · steps left out: $steps',
      name: 'runPassedLeftOut',
      desc: '',
      args: [steps],
    );
  }

  /// `stopped · steps {steps} changed something and stay done`
  String runStopped(Object steps) {
    return Intl.message(
      'stopped · steps $steps changed something and stay done',
      name: 'runStopped',
      desc: '',
      args: [steps],
    );
  }

  /// `stopped · nothing was changed`
  String get runStoppedFirst {
    return Intl.message(
      'stopped · nothing was changed',
      name: 'runStoppedFirst',
      desc: '',
      args: [],
    );
  }

  /// `Stopped at step {n}`
  String stoppedAt(Object n) {
    return Intl.message(
      'Stopped at step $n',
      name: 'stoppedAt',
      desc: '',
      args: [n],
    );
  }

  /// `{why}\nWhat was done before it stays done; nothing is reversed by itself.`
  String stoppedNote(Object why) {
    return Intl.message(
      '$why\nWhat was done before it stays done; nothing is reversed by itself.',
      name: 'stoppedNote',
      desc: '',
      args: [why],
    );
  }

  /// `Result`
  String get resultTitle {
    return Intl.message('Result', name: 'resultTitle', desc: '', args: []);
  }

  /// `The keys the plan touched, with their values now.`
  String get resultNote {
    return Intl.message(
      'The keys the plan touched, with their values now.',
      name: 'resultNote',
      desc: '',
      args: [],
    );
  }

  /// `—`
  String get resultNoValue {
    return Intl.message('—', name: 'resultNoValue', desc: '', args: []);
  }

  /// `Open {node} in Explorer`
  String openNodeInExplorer(Object node) {
    return Intl.message(
      'Open $node in Explorer',
      name: 'openNodeInExplorer',
      desc: '',
      args: [node],
    );
  }

  /// `Save as a plan`
  String get saveAsPlan {
    return Intl.message(
      'Save as a plan',
      name: 'saveAsPlan',
      desc: '',
      args: [],
    );
  }

  /// `Save the plan of {task}`
  String savePlanTitle(Object task) {
    return Intl.message(
      'Save the plan of $task',
      name: 'savePlanTitle',
      desc: '',
      args: [task],
    );
  }

  /// `Saved {path}. Run it with wyrm-agent run.`
  String planSaved(Object path) {
    return Intl.message(
      'Saved $path. Run it with wyrm-agent run.',
      name: 'planSaved',
      desc: '',
      args: [path],
    );
  }

  /// `Show steps`
  String get showSteps {
    return Intl.message('Show steps', name: 'showSteps', desc: '', args: []);
  }

  /// `Hide steps`
  String get hideSteps {
    return Intl.message('Hide steps', name: 'hideSteps', desc: '', args: []);
  }

  /// `The assistant asks`
  String get choicesTitle {
    return Intl.message(
      'The assistant asks',
      name: 'choicesTitle',
      desc: '',
      args: [],
    );
  }

  /// `Write the plan`
  String get choicesConfirm {
    return Intl.message(
      'Write the plan',
      name: 'choicesConfirm',
      desc: '',
      args: [],
    );
  }

  /// `Or answer in your own words below.`
  String get choicesNote {
    return Intl.message(
      'Or answer in your own words below.',
      name: 'choicesNote',
      desc: '',
      args: [],
    );
  }

  /// `Pick an option, or answer in your own words below.`
  String get choicesPickOne {
    return Intl.message(
      'Pick an option, or answer in your own words below.',
      name: 'choicesPickOne',
      desc: '',
      args: [],
    );
  }

  /// `from the card: {answer}`
  String choicesFromCard(Object answer) {
    return Intl.message(
      'from the card: $answer',
      name: 'choicesFromCard',
      desc: '',
      args: [answer],
    );
  }

  /// `in your own words: {answer}`
  String choicesOwnWords(Object answer) {
    return Intl.message(
      'in your own words: $answer',
      name: 'choicesOwnWords',
      desc: '',
      args: [answer],
    );
  }

  /// `no answer`
  String get choicesNoAnswer {
    return Intl.message(
      'no answer',
      name: 'choicesNoAnswer',
      desc: '',
      args: [],
    );
  }

  /// `Answer in your own words (Cmd+Enter)`
  String get answerHint {
    return Intl.message(
      'Answer in your own words (Cmd+Enter)',
      name: 'answerHint',
      desc: '',
      args: [],
    );
  }

  /// `Answer`
  String get answerButton {
    return Intl.message('Answer', name: 'answerButton', desc: '', args: []);
  }

  /// `The assistant waits for your answer. Nothing is planned before it. A restart of the broker ends a task that waits.`
  String get answerWaitingNote {
    return Intl.message(
      'The assistant waits for your answer. Nothing is planned before it. A restart of the broker ends a task that waits.',
      name: 'answerWaitingNote',
      desc: '',
      args: [],
    );
  }

  /// `awaiting approval · {now} checked now, {atRun} when it runs`
  String planCheckedPartly(Object now, Object atRun) {
    return Intl.message(
      'awaiting approval · $now checked now, $atRun when it runs',
      name: 'planCheckedPartly',
      desc: '',
      args: [now, atRun],
    );
  }

  /// `A secret argument is not shown. The approval is still for the value the plan holds.`
  String get planSecretNote {
    return Intl.message(
      'A secret argument is not shown. The approval is still for the value the plan holds.',
      name: 'planSecretNote',
      desc: '',
      args: [],
    );
  }

  /// `runs with the agent's key: this mode needs no person for it, and it cannot be left out`
  String get stepByAgent {
    return Intl.message(
      'runs with the agent\'s key: this mode needs no person for it, and it cannot be left out',
      name: 'stepByAgent',
      desc: '',
      args: [],
    );
  }

  /// `{n, plural, =1{1 step without a tick changes something and runs with the agent's own key; it cannot be left out. Reject the plan to stop it.} other{{n} steps without a tick change something and run with the agent's own key; they cannot be left out. Reject the plan to stop them.}}`
  String approveByAgent(num n) {
    return Intl.plural(
      n,
      one: '1 step without a tick changes something and runs with the agent\'s own key; it cannot be left out. Reject the plan to stop it.',
      other:
          '$n steps without a tick change something and run with the agent\'s own key; they cannot be left out. Reject the plan to stop them.',
      name: 'approveByAgent',
      desc: '',
      args: [n],
    );
  }

  /// `stopped · step {n} changed something and stays done`
  String runStoppedOne(Object n) {
    return Intl.message(
      'stopped · step $n changed something and stays done',
      name: 'runStoppedOne',
      desc: '',
      args: [n],
    );
  }

  /// `Secret arguments are not in the file: {steps}. Add them before you run it.`
  String planSavedSecrets(Object steps) {
    return Intl.message(
      'Secret arguments are not in the file: $steps. Add them before you run it.',
      name: 'planSavedSecrets',
      desc: '',
      args: [steps],
    );
  }

  /// `Gateways on this network`
  String get discoverPanel {
    return Intl.message(
      'Gateways on this network',
      name: 'discoverPanel',
      desc: '',
      args: [],
    );
  }

  /// `Looking on {where}…`
  String discoverLooking(Object where) {
    return Intl.message(
      'Looking on $where…',
      name: 'discoverLooking',
      desc: '',
      args: [where],
    );
  }

  /// `{n, plural, =1{1 gateway on {where} · announced by DNS-SD} other{{n} gateways on {where} · announced by DNS-SD}}`
  String discoverFound(int n, String where) {
    return Intl.plural(
      n,
      one: '1 gateway on $where · announced by DNS-SD',
      other: '$n gateways on $where · announced by DNS-SD',
      name: 'discoverFound',
      desc: '',
      args: [n, where],
    );
  }

  /// `{n, plural, =1{1 gateway on {range} · found by a range probe} other{{n} gateways on {range} · found by a range probe}}`
  String discoverProbed(int n, String range) {
    return Intl.plural(
      n,
      one: '1 gateway on $range · found by a range probe',
      other: '$n gateways on $range · found by a range probe',
      name: 'discoverProbed',
      desc: '',
      args: [n, range],
    );
  }

  /// `Probing {range} on port {port}…`
  String discoverProbing(Object range, Object port) {
    return Intl.message(
      'Probing $range on port $port…',
      name: 'discoverProbing',
      desc: '',
      args: [range, port],
    );
  }

  /// `this network`
  String get thisNetwork {
    return Intl.message(
      'this network',
      name: 'thisNetwork',
      desc: '',
      args: [],
    );
  }

  /// `Look again`
  String get lookAgain {
    return Intl.message('Look again', name: 'lookAgain', desc: '', args: []);
  }

  /// `Nothing found`
  String get discoverNothing {
    return Intl.message(
      'Nothing found',
      name: 'discoverNothing',
      desc: '',
      args: [],
    );
  }

  /// `No gateway answered on {where} in 8 s`
  String discoverNoneTitle(Object where) {
    return Intl.message(
      'No gateway answered on $where in 8 s',
      name: 'discoverNoneTitle',
      desc: '',
      args: [where],
    );
  }

  /// `Multicast does not cross this network: guest Wi-Fi, a VPN, or a VLAN without an mDNS reflector.`
  String get whyMulticast {
    return Intl.message(
      'Multicast does not cross this network: guest Wi-Fi, a VPN, or a VLAN without an mDNS reflector.',
      name: 'whyMulticast',
      desc: '',
      args: [],
    );
  }

  /// `Studio may not be allowed to see the local network. macOS: System Settings › Privacy & Security › Local Network.`
  String get whyPermissionMac {
    return Intl.message(
      'Studio may not be allowed to see the local network. macOS: System Settings › Privacy & Security › Local Network.',
      name: 'whyPermissionMac',
      desc: '',
      args: [],
    );
  }

  /// `Studio may not be allowed to see the local network. iOS: Settings › Privacy & Security › Local Network.`
  String get whyPermissionIos {
    return Intl.message(
      'Studio may not be allowed to see the local network. iOS: Settings › Privacy & Security › Local Network.',
      name: 'whyPermissionIos',
      desc: '',
      args: [],
    );
  }

  /// `Studio may not be allowed to see the local network.`
  String get whyPermission {
    return Intl.message(
      'Studio may not be allowed to see the local network.',
      name: 'whyPermission',
      desc: '',
      args: [],
    );
  }

  /// `Open settings`
  String get openSettings {
    return Intl.message(
      'Open settings',
      name: 'openSettings',
      desc: '',
      args: [],
    );
  }

  /// `The broker may have gateway.announce off (hardened sites), or its gateway listens on loopback only.`
  String get whyAnnounce {
    return Intl.message(
      'The broker may have gateway.announce off (hardened sites), or its gateway listens on loopback only.',
      name: 'whyAnnounce',
      desc: '',
      args: [],
    );
  }

  /// `You can always type the address, or open a link or a code from the broker’s System page.`
  String get whyType {
    return Intl.message(
      'You can always type the address, or open a link or a code from the broker’s System page.',
      name: 'whyType',
      desc: '',
      args: [],
    );
  }

  /// `Probe a range instead`
  String get probeRangeTitle {
    return Intl.message(
      'Probe a range instead',
      name: 'probeRangeTitle',
      desc: '',
      args: [],
    );
  }

  /// `Range`
  String get probeRangeField {
    return Intl.message('Range', name: 'probeRangeField', desc: '', args: []);
  }

  /// `Port`
  String get probePortField {
    return Intl.message('Port', name: 'probePortField', desc: '', args: []);
  }

  /// `Probe`
  String get probeButton {
    return Intl.message('Probe', name: 'probeButton', desc: '', args: []);
  }

  /// `One HTTPS request per address to /api/info, 16 at a time, at most 1024 addresses. Ask before probing a network that is not yours.`
  String get probeNote {
    return Intl.message(
      'One HTTPS request per address to /api/info, 16 at a time, at most 1024 addresses. Ask before probing a network that is not yours.',
      name: 'probeNote',
      desc: '',
      args: [],
    );
  }

  /// `Write an IPv4 range, as 10.0.7.0/24.`
  String get rangeBadText {
    return Intl.message(
      'Write an IPv4 range, as 10.0.7.0/24.',
      name: 'rangeBadText',
      desc: '',
      args: [],
    );
  }

  /// `Each part of an address is 0 to 255.`
  String get rangeBadPart {
    return Intl.message(
      'Each part of an address is 0 to 255.',
      name: 'rangeBadPart',
      desc: '',
      args: [],
    );
  }

  /// `The prefix is 0 to 32.`
  String get rangeBadPrefix {
    return Intl.message(
      'The prefix is 0 to 32.',
      name: 'rangeBadPrefix',
      desc: '',
      args: [],
    );
  }

  /// `At most 1024 addresses: a /22 or smaller.`
  String get rangeTooBig {
    return Intl.message(
      'At most 1024 addresses: a /22 or smaller.',
      name: 'rangeTooBig',
      desc: '',
      args: [],
    );
  }

  /// `The port is 1 to 65535.`
  String get portBad {
    return Intl.message(
      'The port is 1 to 65535.',
      name: 'portBad',
      desc: '',
      args: [],
    );
  }

  /// `used before`
  String get tagUsedBefore {
    return Intl.message(
      'used before',
      name: 'tagUsedBefore',
      desc: '',
      args: [],
    );
  }

  /// `active + standby`
  String get tagActiveStandby {
    return Intl.message(
      'active + standby',
      name: 'tagActiveStandby',
      desc: '',
      args: [],
    );
  }

  /// `downstream of {up}`
  String tagDownstreamOf(Object up) {
    return Intl.message(
      'downstream of $up',
      name: 'tagDownstreamOf',
      desc: '',
      args: [up],
    );
  }

  /// `new`
  String get tagNew {
    return Intl.message('new', name: 'tagNew', desc: '', args: []);
  }

  /// `plain http`
  String get tagPlainHttp {
    return Intl.message('plain http', name: 'tagPlainHttp', desc: '', args: []);
  }

  /// `{main} · standby {standby}`
  String hostsWithStandby(Object main, Object standby) {
    return Intl.message(
      '$main · standby $standby',
      name: 'hostsWithStandby',
      desc: '',
      args: [main, standby],
    );
  }

  /// `wyrmd {version}`
  String noteWyrmd(Object version) {
    return Intl.message(
      'wyrmd $version',
      name: 'noteWyrmd',
      desc: '',
      args: [version],
    );
  }

  /// `certificate of the {site} CA, pinned`
  String notePinned(Object site) {
    return Intl.message(
      'certificate of the $site CA, pinned',
      name: 'notePinned',
      desc: '',
      args: [site],
    );
  }

  /// `certificate trusted by this computer`
  String get noteTrusted {
    return Intl.message(
      'certificate trusted by this computer',
      name: 'noteTrusted',
      desc: '',
      args: [],
    );
  }

  /// `signed by the {site} CA (known)`
  String noteKnownAs(Object site) {
    return Intl.message(
      'signed by the $site CA (known)',
      name: 'noteKnownAs',
      desc: '',
      args: [site],
    );
  }

  /// `its own CA · check the code before you trust it`
  String get noteNew {
    return Intl.message(
      'its own CA · check the code before you trust it',
      name: 'noteNew',
      desc: '',
      args: [],
    );
  }

  /// `plain http on this computer`
  String get notePlain {
    return Intl.message(
      'plain http on this computer',
      name: 'notePlain',
      desc: '',
      args: [],
    );
  }

  /// `Not offered: plain http off this computer is refused (insecure_plaintext).`
  String get problemPlainHttp {
    return Intl.message(
      'Not offered: plain http off this computer is refused (insecure_plaintext).',
      name: 'problemPlainHttp',
      desc: '',
      args: [],
    );
  }

  /// `Not offered: this wyrmd is older than Studio needs (no /api/info).`
  String get problemNoInfo {
    return Intl.message(
      'Not offered: this wyrmd is older than Studio needs (no /api/info).',
      name: 'problemNoInfo',
      desc: '',
      args: [],
    );
  }

  /// `Not offered: this gateway needs Studio {version} or newer.`
  String problemStudioTooOld(Object version) {
    return Intl.message(
      'Not offered: this gateway needs Studio $version or newer.',
      name: 'problemStudioTooOld',
      desc: '',
      args: [version],
    );
  }

  /// `Not offered: the CA code it announced is not the code of its CA.`
  String get problemCodeMismatch {
    return Intl.message(
      'Not offered: the CA code it announced is not the code of its CA.',
      name: 'problemCodeMismatch',
      desc: '',
      args: [],
    );
  }

  /// `Not offered: its certificate names neither this address nor a host name. Type its address.`
  String get problemNoName {
    return Intl.message(
      'Not offered: its certificate names neither this address nor a host name. Type its address.',
      name: 'problemNoName',
      desc: '',
      args: [],
    );
  }

  /// `Not offered: /api/info did not answer ({reason}).`
  String problemNoAnswer(Object reason) {
    return Intl.message(
      'Not offered: /api/info did not answer ($reason).',
      name: 'problemNoAnswer',
      desc: '',
      args: [reason],
    );
  }

  /// `Not offered: this computer does not trust its certificate, and it sends no CA to check.`
  String get problemNoCa {
    return Intl.message(
      'Not offered: this computer does not trust its certificate, and it sends no CA to check.',
      name: 'problemNoCa',
      desc: '',
      args: [],
    );
  }

  /// `now`
  String get seenNow {
    return Intl.message('now', name: 'seenNow', desc: '', args: []);
  }

  /// `{s} s`
  String seenAgo(Object s) {
    return Intl.message('$s s', name: 'seenAgo', desc: '', args: [s]);
  }

  /// `First time on {site} · check its certificate`
  String trustTitle(Object site) {
    return Intl.message(
      'First time on $site · check its certificate',
      name: 'trustTitle',
      desc: '',
      args: [site],
    );
  }

  /// `{site}’s gateway uses its own CA, which this computer does not know. Compare the code with the one on the broker before you trust it; anyone on this network can announce a name.`
  String trustWhy(Object site) {
    return Intl.message(
      '$site’s gateway uses its own CA, which this computer does not know. Compare the code with the one on the broker before you trust it; anyone on this network can announce a name.',
      name: 'trustWhy',
      desc: '',
      args: [site],
    );
  }

  /// `On the broker: System › Gateway › Certificate code, or {command} on its host.`
  String trustWhere(Object command) {
    return Intl.message(
      'On the broker: System › Gateway › Certificate code, or $command on its host.',
      name: 'trustWhere',
      desc: '',
      args: [command],
    );
  }

  /// `It matches · trust {site}`
  String trustMatches(Object site) {
    return Intl.message(
      'It matches · trust $site',
      name: 'trustMatches',
      desc: '',
      args: [site],
    );
  }

  /// `CA code`
  String get trustCode {
    return Intl.message('CA code', name: 'trustCode', desc: '', args: []);
  }

  /// `The gateway now sends another CA than the one shown. Nothing was trusted.`
  String get trustRefusedChanged {
    return Intl.message(
      'The gateway now sends another CA than the one shown. Nothing was trusted.',
      name: 'trustRefusedChanged',
      desc: '',
      args: [],
    );
  }

  /// `The code the gateway claims is not the code of its CA. Nothing was trusted.`
  String get trustRefusedMismatch {
    return Intl.message(
      'The code the gateway claims is not the code of its CA. Nothing was trusted.',
      name: 'trustRefusedMismatch',
      desc: '',
      args: [],
    );
  }

  /// `The gateway’s certificate is not signed by this CA, or does not name {host}. Nothing was trusted.`
  String trustRefusedChain(Object host) {
    return Intl.message(
      'The gateway’s certificate is not signed by this CA, or does not name $host. Nothing was trusted.',
      name: 'trustRefusedChain',
      desc: '',
      args: [host],
    );
  }

  /// `The gateway did not answer again. Nothing was trusted.`
  String get trustRefusedNoAnswer {
    return Intl.message(
      'The gateway did not answer again. Nothing was trusted.',
      name: 'trustRefusedNoAnswer',
      desc: '',
      args: [],
    );
  }

  /// `TLS · {site} CA, not trusted yet`
  String tlsNotTrusted(Object site) {
    return Intl.message(
      'TLS · $site CA, not trusted yet',
      name: 'tlsNotTrusted',
      desc: '',
      args: [site],
    );
  }

  /// `TLS · {site} CA, pinned on this computer`
  String tlsPinned(Object site) {
    return Intl.message(
      'TLS · $site CA, pinned on this computer',
      name: 'tlsPinned',
      desc: '',
      args: [site],
    );
  }

  /// `Logged in to {site} as {user} · {role}`
  String unlockOfferChecked(Object site, Object user, Object role) {
    return Intl.message(
      'Logged in to $site as $user · $role',
      name: 'unlockOfferChecked',
      desc: '',
      args: [site, user, role],
    );
  }

  /// `Unlock with {name} next time?`
  String unlockOfferTitle(Object name) {
    return Intl.message(
      'Unlock with $name next time?',
      name: 'unlockOfferTitle',
      desc: '',
      args: [name],
    );
  }

  /// `Instead of the password, {name} opens a key that proves to {site} it is you on {device}.`
  String unlockOfferText(Object name, Object site, Object device) {
    return Intl.message(
      'Instead of the password, $name opens a key that proves to $site it is you on $device.',
      name: 'unlockOfferText',
      desc: '',
      args: [name, site, device],
    );
  }

  /// `One key for {user} on {site}, made inside {store}. It never leaves it; Studio never keeps your password.`
  String unlockFactStore(Object user, Object site, Object store) {
    return Intl.message(
      'One key for $user on $site, made inside $store. It never leaves it; Studio never keeps your password.',
      name: 'unlockFactStore',
      desc: '',
      args: [user, site, store],
    );
  }

  /// `Works with {site} and its standby {standby}. Other gateways ask for their own.`
  String unlockFactStandby(Object site, Object standby) {
    return Intl.message(
      'Works with $site and its standby $standby. Other gateways ask for their own.',
      name: 'unlockFactStandby',
      desc: '',
      args: [site, standby],
    );
  }

  /// `Works with {site}. Other gateways ask for their own.`
  String unlockFactSite(Object site) {
    return Intl.message(
      'Works with $site. Other gateways ask for their own.',
      name: 'unlockFactSite',
      desc: '',
      args: [site],
    );
  }

  /// `It ends when the fingerprints here change, when your password changes, or when an administrator removes this device.`
  String get unlockFactEndsFingers {
    return Intl.message(
      'It ends when the fingerprints here change, when your password changes, or when an administrator removes this device.',
      name: 'unlockFactEndsFingers',
      desc: '',
      args: [],
    );
  }

  /// `It ends when the faces here change, when your password changes, or when an administrator removes this device.`
  String get unlockFactEndsFaces {
    return Intl.message(
      'It ends when the faces here change, when your password changes, or when an administrator removes this device.',
      name: 'unlockFactEndsFaces',
      desc: '',
      args: [],
    );
  }

  /// `{site} asks for the password {days, plural, one{once a day} other{once every {days} days}}.`
  String unlockFactPassword(Object site, num days) {
    return Intl.message(
      '$site asks for the password ${Intl.plural(days, one: 'once a day', other: 'once every $days days')}.',
      name: 'unlockFactPassword',
      desc: '',
      args: [site, days],
    );
  }

  /// `Use {name}`
  String unlockUse(Object name) {
    return Intl.message('Use $name', name: 'unlockUse', desc: '', args: [name]);
  }

  /// `Not now`
  String get unlockNotNow {
    return Intl.message('Not now', name: 'unlockNotNow', desc: '', args: []);
  }

  /// `Don’t ask on this computer`
  String get unlockDontAsk {
    return Intl.message(
      'Don’t ask on this computer',
      name: 'unlockDontAsk',
      desc: '',
      args: [],
    );
  }

  /// `{site} allows it: biometric devices on, up to {max} per user (gateway.devices). You can turn it off in the account menu › Security.`
  String unlockPolicyLine(Object site, Object max) {
    return Intl.message(
      '$site allows it: biometric devices on, up to $max per user (gateway.devices). You can turn it off in the account menu › Security.',
      name: 'unlockPolicyLine',
      desc: '',
      args: [site, max],
    );
  }

  /// `This computer has no biometric unlock`
  String get unlockNoBioTitle {
    return Intl.message(
      'This computer has no biometric unlock',
      name: 'unlockNoBioTitle',
      desc: '',
      args: [],
    );
  }

  /// `Studio can only bind a key to Touch ID, Face ID, Windows Hello or an Android fingerprint. Here it will ask for the password each time.`
  String get unlockNoBioText {
    return Intl.message(
      'Studio can only bind a key to Touch ID, Face ID, Windows Hello or an Android fingerprint. Here it will ask for the password each time.',
      name: 'unlockNoBioText',
      desc: '',
      args: [],
    );
  }

  /// `Studio remembers the gateway and the user, never the password.`
  String get unlockNoBioFactRemember {
    return Intl.message(
      'Studio remembers the gateway and the user, never the password.',
      name: 'unlockNoBioFactRemember',
      desc: '',
      args: [],
    );
  }

  /// `On a computer with a fingerprint reader, use macOS or Windows to unlock with it.`
  String get unlockNoBioFactOther {
    return Intl.message(
      'On a computer with a fingerprint reader, use macOS or Windows to unlock with it.',
      name: 'unlockNoBioFactOther',
      desc: '',
      args: [],
    );
  }

  /// `Open Studio`
  String get unlockOpenStudio {
    return Intl.message(
      'Open Studio',
      name: 'unlockOpenStudio',
      desc: '',
      args: [],
    );
  }

  /// `Welcome back`
  String get unlockWelcomeBack {
    return Intl.message(
      'Welcome back',
      name: 'unlockWelcomeBack',
      desc: '',
      args: [],
    );
  }

  /// `Unlock to open the tree of {site}.`
  String unlockToOpen(Object site) {
    return Intl.message(
      'Unlock to open the tree of $site.',
      name: 'unlockToOpen',
      desc: '',
      args: [site],
    );
  }

  /// `to {site}’s gateway.`
  String unlockLogInTo(Object site) {
    return Intl.message(
      'to $site’s gateway.',
      name: 'unlockLogInTo',
      desc: '',
      args: [site],
    );
  }

  /// `· {role} on {site}`
  String unlockRoleOn(Object role, Object site) {
    return Intl.message(
      '· $role on $site',
      name: 'unlockRoleOn',
      desc: '',
      args: [role, site],
    );
  }

  /// `{host} + standby`
  String unlockPlusStandby(Object host) {
    return Intl.message(
      '$host + standby',
      name: 'unlockPlusStandby',
      desc: '',
      args: [host],
    );
  }

  /// `{name} · {when}`
  String unlockLastUsed(Object name, Object when) {
    return Intl.message(
      '$name · $when',
      name: 'unlockLastUsed',
      desc: '',
      args: [name, when],
    );
  }

  /// `password`
  String get unlockLastPassword {
    return Intl.message(
      'password',
      name: 'unlockLastPassword',
      desc: '',
      args: [],
    );
  }

  /// `Unlock with {name}`
  String unlockWith(Object name) {
    return Intl.message(
      'Unlock with $name',
      name: 'unlockWith',
      desc: '',
      args: [name],
    );
  }

  /// `Or press Enter`
  String get unlockOrEnter {
    return Intl.message(
      'Or press Enter',
      name: 'unlockOrEnter',
      desc: '',
      args: [],
    );
  }

  /// `Checking the key with {site}…`
  String unlockChecking(Object site) {
    return Intl.message(
      'Checking the key with $site…',
      name: 'unlockChecking',
      desc: '',
      args: [site],
    );
  }

  /// `Use the password`
  String get unlockUsePassword {
    return Intl.message(
      'Use the password',
      name: 'unlockUsePassword',
      desc: '',
      args: [],
    );
  }

  /// `Log in another way`
  String get unlockAnother {
    return Intl.message(
      'Log in another way',
      name: 'unlockAnother',
      desc: '',
      args: [],
    );
  }

  /// `Key in {store} · added {date}`
  String unlockKeyIn(Object store, Object date) {
    return Intl.message(
      'Key in $store · added $date',
      name: 'unlockKeyIn',
      desc: '',
      args: [store, date],
    );
  }

  /// `Password for {user}`
  String unlockPasswordFor(Object user) {
    return Intl.message(
      'Password for $user',
      name: 'unlockPasswordFor',
      desc: '',
      args: [user],
    );
  }

  /// `Turn {name} on again after I log in`
  String unlockReEnable(Object name) {
    return Intl.message(
      'Turn $name on again after I log in',
      name: 'unlockReEnable',
      desc: '',
      args: [name],
    );
  }

  /// `{name} did not match 3 times`
  String unlockLockoutTitle(Object name) {
    return Intl.message(
      '$name did not match 3 times',
      name: 'unlockLockoutTitle',
      desc: '',
      args: [name],
    );
  }

  /// `{name} did not open the key`
  String unlockCancelTitle(Object name) {
    return Intl.message(
      '$name did not open the key',
      name: 'unlockCancelTitle',
      desc: '',
      args: [name],
    );
  }

  /// `Log in with the password. {name} stays on for the next time.`
  String unlockFallbackText(Object name) {
    return Intl.message(
      'Log in with the password. $name stays on for the next time.',
      name: 'unlockFallbackText',
      desc: '',
      args: [name],
    );
  }

  /// `{name} was turned off for this account`
  String unlockChangedTitle(Object name) {
    return Intl.message(
      '$name was turned off for this account',
      name: 'unlockChangedTitle',
      desc: '',
      args: [name],
    );
  }

  /// `The fingerprints on {device} changed, so the key Studio kept no longer opens. Someone with the new finger cannot sign in as you.`
  String unlockChangedFingers(Object device) {
    return Intl.message(
      'The fingerprints on $device changed, so the key Studio kept no longer opens. Someone with the new finger cannot sign in as you.',
      name: 'unlockChangedFingers',
      desc: '',
      args: [device],
    );
  }

  /// `The faces on {device} changed, so the key Studio kept no longer opens. Someone with the new face cannot sign in as you.`
  String unlockChangedFaces(Object device) {
    return Intl.message(
      'The faces on $device changed, so the key Studio kept no longer opens. Someone with the new face cannot sign in as you.',
      name: 'unlockChangedFaces',
      desc: '',
      args: [device],
    );
  }

  /// `Removed by an administrator`
  String get unlockRemovedTitle {
    return Intl.message(
      'Removed by an administrator',
      name: 'unlockRemovedTitle',
      desc: '',
      args: [],
    );
  }

  /// `An administrator removed {device} from your devices. Log in with the password; you can turn {name} on again after.`
  String unlockRemovedText(Object device, Object name) {
    return Intl.message(
      'An administrator removed $device from your devices. Log in with the password; you can turn $name on again after.',
      name: 'unlockRemovedText',
      desc: '',
      args: [device, name],
    );
  }

  /// `{site} asks for the password {days, plural, one{every day} other{every {days} days}}`
  String unlockDueTitle(Object site, num days) {
    return Intl.message(
      '$site asks for the password ${Intl.plural(days, one: 'every day', other: 'every $days days')}',
      name: 'unlockDueTitle',
      desc: '',
      args: [site, days],
    );
  }

  /// `It was {days, plural, one{{days} day} other{{days} days}} since the last password here. {name} works again after this login.`
  String unlockDueText(num days, Object name) {
    return Intl.message(
      'It was ${Intl.plural(days, one: '$days day', other: '$days days')} since the last password here. $name works again after this login.',
      name: 'unlockDueText',
      desc: '',
      args: [days, name],
    );
  }

  /// `Your password changed`
  String get unlockPasswordChangedTitle {
    return Intl.message(
      'Your password changed',
      name: 'unlockPasswordChangedTitle',
      desc: '',
      args: [],
    );
  }

  /// `A new password signs out every device. Log in with the new one.`
  String get unlockPasswordChangedText {
    return Intl.message(
      'A new password signs out every device. Log in with the new one.',
      name: 'unlockPasswordChangedText',
      desc: '',
      args: [],
    );
  }

  /// `{site} no longer allows unlocking with biometrics`
  String unlockOffTitle(Object site) {
    return Intl.message(
      '$site no longer allows unlocking with biometrics',
      name: 'unlockOffTitle',
      desc: '',
      args: [site],
    );
  }

  /// `An administrator turned devices off on this gateway. Studio removed its key; log in with the password.`
  String get unlockOffText {
    return Intl.message(
      'An administrator turned devices off on this gateway. Studio removed its key; log in with the password.',
      name: 'unlockOffText',
      desc: '',
      args: [],
    );
  }

  /// `{site} does not know this key`
  String unlockUnknownTitle(Object site) {
    return Intl.message(
      '$site does not know this key',
      name: 'unlockUnknownTitle',
      desc: '',
      args: [site],
    );
  }

  /// `The gateway has no record of {device} any more. Log in with the password; you can turn {name} on again after.`
  String unlockUnknownText(Object device, Object name) {
    return Intl.message(
      'The gateway has no record of $device any more. Log in with the password; you can turn $name on again after.',
      name: 'unlockUnknownText',
      desc: '',
      args: [device, name],
    );
  }

  /// `No biometric unlock on this computer`
  String get unlockNoneTitle {
    return Intl.message(
      'No biometric unlock on this computer',
      name: 'unlockNoneTitle',
      desc: '',
      args: [],
    );
  }

  /// `Linux has no system prompt Studio can bind a key to, so this computer always asks for the password.`
  String get unlockNoneLinux {
    return Intl.message(
      'Linux has no system prompt Studio can bind a key to, so this computer always asks for the password.',
      name: 'unlockNoneLinux',
      desc: '',
      args: [],
    );
  }

  /// `Studio found no Touch ID or Windows Hello set up here, so this computer asks for the password.`
  String get unlockNoneOther {
    return Intl.message(
      'Studio found no Touch ID or Windows Hello set up here, so this computer asks for the password.',
      name: 'unlockNoneOther',
      desc: '',
      args: [],
    );
  }

  /// `sign in to {site} as {user}`
  String unlockPrompt(Object site, Object user) {
    return Intl.message(
      'sign in to $site as $user',
      name: 'unlockPrompt',
      desc: '',
      args: [site, user],
    );
  }

  /// `turn on unlocking {site} as {user}`
  String unlockEnablePrompt(Object site, Object user) {
    return Intl.message(
      'turn on unlocking $site as $user',
      name: 'unlockEnablePrompt',
      desc: '',
      args: [site, user],
    );
  }

  /// `confirm changes on {site}`
  String unlockConfirmPrompt(Object site) {
    return Intl.message(
      'confirm changes on $site',
      name: 'unlockConfirmPrompt',
      desc: '',
      args: [site],
    );
  }

  /// `{name} could not be turned on`
  String unlockOffToast(Object name) {
    return Intl.message(
      '$name could not be turned on',
      name: 'unlockOffToast',
      desc: '',
      args: [name],
    );
  }

  /// `this Mac’s Secure Enclave`
  String get unlockStoreMac {
    return Intl.message(
      'this Mac’s Secure Enclave',
      name: 'unlockStoreMac',
      desc: '',
      args: [],
    );
  }

  /// `this PC’s TPM`
  String get unlockStoreWindows {
    return Intl.message(
      'this PC’s TPM',
      name: 'unlockStoreWindows',
      desc: '',
      args: [],
    );
  }

  /// `this iPhone’s Secure Enclave`
  String get unlockStoreIos {
    return Intl.message(
      'this iPhone’s Secure Enclave',
      name: 'unlockStoreIos',
      desc: '',
      args: [],
    );
  }

  /// `this phone’s hardware keystore`
  String get unlockStoreAndroid {
    return Intl.message(
      'this phone’s hardware keystore',
      name: 'unlockStoreAndroid',
      desc: '',
      args: [],
    );
  }

  /// `this Mac`
  String get unlockDeviceMac {
    return Intl.message(
      'this Mac',
      name: 'unlockDeviceMac',
      desc: '',
      args: [],
    );
  }

  /// `this PC`
  String get unlockDevicePc {
    return Intl.message('this PC', name: 'unlockDevicePc', desc: '', args: []);
  }

  /// `this iPhone`
  String get unlockDeviceIphone {
    return Intl.message(
      'this iPhone',
      name: 'unlockDeviceIphone',
      desc: '',
      args: [],
    );
  }

  /// `this phone`
  String get unlockDevicePhone {
    return Intl.message(
      'this phone',
      name: 'unlockDevicePhone',
      desc: '',
      args: [],
    );
  }

  /// `this computer`
  String get unlockDeviceComputer {
    return Intl.message(
      'this computer',
      name: 'unlockDeviceComputer',
      desc: '',
      args: [],
    );
  }

  /// `fingerprint`
  String get unlockNameFingerprint {
    return Intl.message(
      'fingerprint',
      name: 'unlockNameFingerprint',
      desc: '',
      args: [],
    );
  }

  /// `face unlock`
  String get unlockNameFace {
    return Intl.message(
      'face unlock',
      name: 'unlockNameFace',
      desc: '',
      args: [],
    );
  }

  /// `iris`
  String get unlockNameIris {
    return Intl.message('iris', name: 'unlockNameIris', desc: '', args: []);
  }

  /// `biometrics`
  String get unlockNameBiometric {
    return Intl.message(
      'biometrics',
      name: 'unlockNameBiometric',
      desc: '',
      args: [],
    );
  }

  /// `Studio is locked`
  String get lockTitle {
    return Intl.message(
      'Studio is locked',
      name: 'lockTitle',
      desc: '',
      args: [],
    );
  }

  /// `{user} on {site} · locked after {min} min without use. Values and the tree stay hidden; links, flows and the session keep running.`
  String lockText(Object user, Object site, Object min) {
    return Intl.message(
      '$user on $site · locked after $min min without use. Values and the tree stay hidden; links, flows and the session keep running.',
      name: 'lockText',
      desc: '',
      args: [user, site, min],
    );
  }

  /// `{n, plural, =1{1 change is waiting in Review and apply; it is kept.} other{{n} changes are waiting in Review and apply; they are kept.}}`
  String lockKept(num n) {
    return Intl.plural(
      n,
      one: '1 change is waiting in Review and apply; it is kept.',
      other: '$n changes are waiting in Review and apply; they are kept.',
      name: 'lockKept',
      desc: '',
      args: [n],
    );
  }

  /// `Unlock`
  String get lockUnlock {
    return Intl.message('Unlock', name: 'lockUnlock', desc: '', args: []);
  }

  /// `The password is wrong.`
  String get lockWrongPassword {
    return Intl.message(
      'The password is wrong.',
      name: 'lockWrongPassword',
      desc: '',
      args: [],
    );
  }

  /// `rev {rev}`
  String changeRev(int rev) {
    return Intl.message('rev $rev', name: 'changeRev', desc: '', args: [rev]);
  }

  /// `rev {rev}: {detail}`
  String changeRevOf(int rev, String detail) {
    return Intl.message(
      'rev $rev: $detail',
      name: 'changeRevOf',
      desc: '',
      args: [rev, detail],
    );
  }

  /// `{field} · {names}`
  String changeFieldOf(String field, String names) {
    return Intl.message(
      '$field · $names',
      name: 'changeFieldOf',
      desc: '',
      args: [field, names],
    );
  }

  /// `on`
  String get changeOn {
    return Intl.message('on', name: 'changeOn', desc: '', args: []);
  }

  /// `off`
  String get changeOff {
    return Intl.message('off', name: 'changeOff', desc: '', args: []);
  }

  /// `{count} top-level keys`
  String changeKeys(int count) {
    return Intl.message(
      '$count top-level keys',
      name: 'changeKeys',
      desc: '',
      args: [count],
    );
  }

  /// `set {name}`
  String stepUpSet(String name) {
    return Intl.message('set $name', name: 'stepUpSet', desc: '', args: [name]);
  }

  /// `{op} {field} = {to}`
  String stepUpChange(String op, String field, String to) {
    return Intl.message(
      '$op $field = $to',
      name: 'stepUpChange',
      desc: '',
      args: [op, field, to],
    );
  }

  /// `add user {name}`
  String stepUpAddUser(String name) {
    return Intl.message(
      'add user $name',
      name: 'stepUpAddUser',
      desc: '',
      args: [name],
    );
  }

  /// `remove user {name}`
  String stepUpRemoveUser(String name) {
    return Intl.message(
      'remove user $name',
      name: 'stepUpRemoveUser',
      desc: '',
      args: [name],
    );
  }

  /// `set roles of {name}`
  String stepUpSetRoles(String name) {
    return Intl.message(
      'set roles of $name',
      name: 'stepUpSetRoles',
      desc: '',
      args: [name],
    );
  }

  /// `set password of {name}`
  String stepUpSetPassword(String name) {
    return Intl.message(
      'set password of $name',
      name: 'stepUpSetPassword',
      desc: '',
      args: [name],
    );
  }

  /// `disable user {name}`
  String stepUpDisableUser(String name) {
    return Intl.message(
      'disable user $name',
      name: 'stepUpDisableUser',
      desc: '',
      args: [name],
    );
  }

  /// `register viewer server {name}`
  String stepUpAddViewer(String name) {
    return Intl.message(
      'register viewer server $name',
      name: 'stepUpAddViewer',
      desc: '',
      args: [name],
    );
  }

  /// `enable viewer server {name}`
  String stepUpEnableViewer(String name) {
    return Intl.message(
      'enable viewer server $name',
      name: 'stepUpEnableViewer',
      desc: '',
      args: [name],
    );
  }

  /// `disable viewer server {name}`
  String stepUpDisableViewer(String name) {
    return Intl.message(
      'disable viewer server $name',
      name: 'stepUpDisableViewer',
      desc: '',
      args: [name],
    );
  }

  /// `remove viewer server {name}`
  String stepUpRemoveViewer(String name) {
    return Intl.message(
      'remove viewer server $name',
      name: 'stepUpRemoveViewer',
      desc: '',
      args: [name],
    );
  }

  /// `enable user {name}`
  String stepUpEnableUser(String name) {
    return Intl.message(
      'enable user $name',
      name: 'stepUpEnableUser',
      desc: '',
      args: [name],
    );
  }

  /// `remove device`
  String get stepUpRemoveDevice {
    return Intl.message(
      'remove device',
      name: 'stepUpRemoveDevice',
      desc: '',
      args: [],
    );
  }

  /// `Confirm it is you`
  String get stepUpTitle {
    return Intl.message(
      'Confirm it is you',
      name: 'stepUpTitle',
      desc: '',
      args: [],
    );
  }

  /// `{n, plural, =1{Apply 1 change on {site}.} other{Apply {n} changes on {site}.}} {site} asks for a fresh confirmation before config changes.`
  String stepUpLead(num n, Object site) {
    return Intl.message(
      '${Intl.plural(n, one: 'Apply 1 change on $site.', other: 'Apply $n changes on $site.')} $site asks for a fresh confirmation before config changes.',
      name: 'stepUpLead',
      desc: '',
      args: [n, site],
    );
  }

  /// `{name} signs this one request: {site} gets a proof bound to these changes, and stays confirmed on {device} for 5 minutes.`
  String stepUpDevice(Object name, Object site, Object device) {
    return Intl.message(
      '$name signs this one request: $site gets a proof bound to these changes, and stays confirmed on $device for 5 minutes.',
      name: 'stepUpDevice',
      desc: '',
      args: [name, site, device],
    );
  }

  /// `Enter your password: {site} stays confirmed for 5 minutes.`
  String stepUpPasswordOnly(Object site) {
    return Intl.message(
      'Enter your password: $site stays confirmed for 5 minutes.',
      name: 'stepUpPasswordOnly',
      desc: '',
      args: [site],
    );
  }

  /// `Waiting for {name}…`
  String stepUpWaiting(Object name) {
    return Intl.message(
      'Waiting for $name…',
      name: 'stepUpWaiting',
      desc: '',
      args: [name],
    );
  }

  /// `Confirm with {name}`
  String stepUpConfirmWith(Object name) {
    return Intl.message(
      'Confirm with $name',
      name: 'stepUpConfirmWith',
      desc: '',
      args: [name],
    );
  }

  /// `Confirm`
  String get stepUpConfirm {
    return Intl.message('Confirm', name: 'stepUpConfirm', desc: '', args: []);
  }

  /// `{name} did not confirm. Try again or use the password.`
  String stepUpStopped(Object name) {
    return Intl.message(
      '$name did not confirm. Try again or use the password.',
      name: 'stepUpStopped',
      desc: '',
      args: [name],
    );
  }

  /// `{site} did not take the confirmation: {reason}`
  String stepUpRefused(Object site, Object reason) {
    return Intl.message(
      '$site did not take the confirmation: $reason',
      name: 'stepUpRefused',
      desc: '',
      args: [site, reason],
    );
  }

  /// `{site} did not take the confirmation: the key no longer opens`
  String stepUpKeyGone(Object site) {
    return Intl.message(
      '$site did not take the confirmation: the key no longer opens',
      name: 'stepUpKeyGone',
      desc: '',
      args: [site],
    );
  }

  /// `this device was removed`
  String get refusalDeviceRemoved {
    return Intl.message(
      'this device was removed',
      name: 'refusalDeviceRemoved',
      desc: '',
      args: [],
    );
  }

  /// `the password changed`
  String get refusalPasswordChanged {
    return Intl.message(
      'the password changed',
      name: 'refusalPasswordChanged',
      desc: '',
      args: [],
    );
  }

  /// `the password is due again`
  String get refusalPasswordDue {
    return Intl.message(
      'the password is due again',
      name: 'refusalPasswordDue',
      desc: '',
      args: [],
    );
  }

  /// `unlocking with a device is off on this gateway`
  String get refusalDevicesOff {
    return Intl.message(
      'unlocking with a device is off on this gateway',
      name: 'refusalDevicesOff',
      desc: '',
      args: [],
    );
  }

  /// `it asks for a confirmation first`
  String get refusalConfirmRequired {
    return Intl.message(
      'it asks for a confirmation first',
      name: 'refusalConfirmRequired',
      desc: '',
      args: [],
    );
  }

  /// `it asks for the password first`
  String get refusalPasswordRequired {
    return Intl.message(
      'it asks for the password first',
      name: 'refusalPasswordRequired',
      desc: '',
      args: [],
    );
  }

  /// `this user has too many devices`
  String get refusalTooManyDevices {
    return Intl.message(
      'this user has too many devices',
      name: 'refusalTooManyDevices',
      desc: '',
      args: [],
    );
  }

  /// `the password is wrong`
  String get refusalBadPassword {
    return Intl.message(
      'the password is wrong',
      name: 'refusalBadPassword',
      desc: '',
      args: [],
    );
  }

  /// `The gateway refused: {reason}.`
  String lockRefused(Object reason) {
    return Intl.message(
      'The gateway refused: $reason.',
      name: 'lockRefused',
      desc: '',
      args: [reason],
    );
  }

  /// `Security`
  String get securityMenu {
    return Intl.message('Security', name: 'securityMenu', desc: '', args: []);
  }

  /// `Security`
  String get securityTitle {
    return Intl.message('Security', name: 'securityTitle', desc: '', args: []);
  }

  /// `On {device}`
  String securityOn(Object device) {
    return Intl.message(
      'On $device',
      name: 'securityOn',
      desc: '',
      args: [device],
    );
  }

  /// `A key in {store}, added {date}. Off removes the key here and {device} from your devices.`
  String securityUnlockDesc(Object store, Object date, Object device) {
    return Intl.message(
      'A key in $store, added $date. Off removes the key here and $device from your devices.',
      name: 'securityUnlockDesc',
      desc: '',
      args: [store, date, device],
    );
  }

  /// `Off: Studio asks for the password here. On makes a key in {store}.`
  String securityUnlockOffDesc(Object store) {
    return Intl.message(
      'Off: Studio asks for the password here. On makes a key in $store.',
      name: 'securityUnlockOffDesc',
      desc: '',
      args: [store],
    );
  }

  /// `No biometric unlock on this computer: it asks for the password.`
  String get securityNoBio {
    return Intl.message(
      'No biometric unlock on this computer: it asks for the password.',
      name: 'securityNoBio',
      desc: '',
      args: [],
    );
  }

  /// `Lock Studio after`
  String get securityLockAfter {
    return Intl.message(
      'Lock Studio after',
      name: 'securityLockAfter',
      desc: '',
      args: [],
    );
  }

  /// `Hides the tree and values; the session and Review and apply are kept. {site} allows at most {max} min.`
  String securityLockDesc(Object site, Object max) {
    return Intl.message(
      'Hides the tree and values; the session and Review and apply are kept. $site allows at most $max min.',
      name: 'securityLockDesc',
      desc: '',
      args: [site, max],
    );
  }

  /// `Off`
  String get securityLockOff {
    return Intl.message('Off', name: 'securityLockOff', desc: '', args: []);
  }

  /// `{n} min`
  String securityMinutes(Object n) {
    return Intl.message('$n min', name: 'securityMinutes', desc: '', args: [n]);
  }

  /// `Confirm before config changes`
  String get securityConfirm {
    return Intl.message(
      'Confirm before config changes',
      name: 'securityConfirm',
      desc: '',
      args: [],
    );
  }

  /// `Set by {site} (gateway.devices.step_up: config); you cannot turn it off here.`
  String securityConfirmForced(Object site) {
    return Intl.message(
      'Set by $site (gateway.devices.step_up: config); you cannot turn it off here.',
      name: 'securityConfirmForced',
      desc: '',
      args: [site],
    );
  }

  /// `{site} does not ask for it (gateway.devices.step_up: none); only the gateway can turn it on.`
  String securityConfirmNone(Object site) {
    return Intl.message(
      '$site does not ask for it (gateway.devices.step_up: none); only the gateway can turn it on.',
      name: 'securityConfirmNone',
      desc: '',
      args: [site],
    );
  }

  /// `Your devices on {site}`
  String securityDevicesOn(Object site) {
    return Intl.message(
      'Your devices on $site',
      name: 'securityDevicesOn',
      desc: '',
      args: [site],
    );
  }

  /// `this device`
  String get securityThisDevice {
    return Intl.message(
      'this device',
      name: 'securityThisDevice',
      desc: '',
      args: [],
    );
  }

  /// `{n, plural, =0{password due today} =1{password due in 1 day} other{password due in {n} days}}`
  String securityDue(num n) {
    return Intl.plural(
      n,
      zero: 'password due today',
      one: 'password due in 1 day',
      other: 'password due in $n days',
      name: 'securityDue',
      desc: '',
      args: [n],
    );
  }

  /// `removed by {admin}`
  String securityRemovedBy(Object admin) {
    return Intl.message(
      'removed by $admin',
      name: 'securityRemovedBy',
      desc: '',
      args: [admin],
    );
  }

  /// `signed out`
  String get securitySignedOut {
    return Intl.message(
      'signed out',
      name: 'securitySignedOut',
      desc: '',
      args: [],
    );
  }

  /// `used now`
  String get securityUsedNow {
    return Intl.message(
      'used now',
      name: 'securityUsedNow',
      desc: '',
      args: [],
    );
  }

  /// `added {date}`
  String securityAdded(Object date) {
    return Intl.message(
      'added $date',
      name: 'securityAdded',
      desc: '',
      args: [date],
    );
  }

  /// `removed · signs in with the password only`
  String get securityRemoved {
    return Intl.message(
      'removed · signs in with the password only',
      name: 'securityRemoved',
      desc: '',
      args: [],
    );
  }

  /// `Turn off`
  String get securityTurnOff {
    return Intl.message(
      'Turn off',
      name: 'securityTurnOff',
      desc: '',
      args: [],
    );
  }

  /// `Remove`
  String get securityRemove {
    return Intl.message('Remove', name: 'securityRemove', desc: '', args: []);
  }

  /// `Forget`
  String get securityForget {
    return Intl.message('Forget', name: 'securityForget', desc: '', args: []);
  }

  /// `{site}’s policy: devices {state} · up to {max} · {again}{confirm}. An administrator sees and removes devices in Access › Users.`
  String securityPolicy(
    Object site,
    Object state,
    Object max,
    Object again,
    Object confirm,
  ) {
    return Intl.message(
      '$site’s policy: devices $state · up to $max · $again$confirm. An administrator sees and removes devices in Access › Users.',
      name: 'securityPolicy',
      desc: '',
      args: [site, state, max, again, confirm],
    );
  }

  /// `on`
  String get securityPolicyOn {
    return Intl.message('on', name: 'securityPolicyOn', desc: '', args: []);
  }

  /// `off`
  String get securityPolicyOff {
    return Intl.message('off', name: 'securityPolicyOff', desc: '', args: []);
  }

  /// ` · confirm config changes`
  String get securityPolicyConfirm {
    return Intl.message(
      ' · confirm config changes',
      name: 'securityPolicyConfirm',
      desc: '',
      args: [],
    );
  }

  /// `Sign out everywhere`
  String get securitySignOutAll {
    return Intl.message(
      'Sign out everywhere',
      name: 'securitySignOutAll',
      desc: '',
      args: [],
    );
  }

  /// `Every session and every device of {user} ends, this one too.`
  String securitySignOutAllNote(Object user) {
    return Intl.message(
      'Every session and every device of $user ends, this one too.',
      name: 'securitySignOutAllNote',
      desc: '',
      args: [user],
    );
  }

  /// `No devices yet.`
  String get securityNoDevices {
    return Intl.message(
      'No devices yet.',
      name: 'securityNoDevices',
      desc: '',
      args: [],
    );
  }

  /// `{site} asks for your password before a new key.`
  String securityPasswordNeeded(Object site) {
    return Intl.message(
      '$site asks for your password before a new key.',
      name: 'securityPasswordNeeded',
      desc: '',
      args: [site],
    );
  }

  /// `Turn on`
  String get securityTurnOn {
    return Intl.message('Turn on', name: 'securityTurnOn', desc: '', args: []);
  }

  /// `Devices`
  String get colDevices {
    return Intl.message('Devices', name: 'colDevices', desc: '', args: []);
  }

  /// `Devices`
  String get groupDevices {
    return Intl.message('Devices', name: 'groupDevices', desc: '', args: []);
  }

  /// `{method} · {when}`
  String deviceLine(Object method, Object when) {
    return Intl.message(
      '$method · $when',
      name: 'deviceLine',
      desc: '',
      args: [method, when],
    );
  }

  /// `Remove {name}?`
  String deviceRemoveTitle(Object name) {
    return Intl.message(
      'Remove $name?',
      name: 'deviceRemoveTitle',
      desc: '',
      args: [name],
    );
  }

  /// `{user} can no longer unlock with it; it signs in with the password only. The record stays as removed by you until it is forgotten.`
  String deviceRemoveText(Object user) {
    return Intl.message(
      '$user can no longer unlock with it; it signs in with the password only. The record stays as removed by you until it is forgotten.',
      name: 'deviceRemoveText',
      desc: '',
      args: [user],
    );
  }

  /// `Forget {name}?`
  String deviceForgetTitle(Object name) {
    return Intl.message(
      'Forget $name?',
      name: 'deviceForgetTitle',
      desc: '',
      args: [name],
    );
  }

  /// `The record goes from the gateway.`
  String get deviceForgetText {
    return Intl.message(
      'The record goes from the gateway.',
      name: 'deviceForgetText',
      desc: '',
      args: [],
    );
  }

  /// `No devices.`
  String get devicesNone {
    return Intl.message('No devices.', name: 'devicesNone', desc: '', args: []);
  }

  /// `Jan,Feb,Mar,Apr,May,Jun,Jul,Aug,Sep,Oct,Nov,Dec`
  String get monthsShort {
    return Intl.message(
      'Jan,Feb,Mar,Apr,May,Jun,Jul,Aug,Sep,Oct,Nov,Dec',
      name: 'monthsShort',
      desc: '',
      args: [],
    );
  }

  /// `now`
  String get unlockAgoNow {
    return Intl.message('now', name: 'unlockAgoNow', desc: '', args: []);
  }

  /// `Answer, or ask something else…`
  String get hintPlanning {
    return Intl.message(
      'Answer, or ask something else…',
      name: 'hintPlanning',
      desc: '',
      args: [],
    );
  }

  /// `Ask to change the plan, e.g. “skip step 4”…`
  String get hintAwaiting {
    return Intl.message(
      'Ask to change the plan, e.g. “skip step 4”…',
      name: 'hintAwaiting',
      desc: '',
      args: [],
    );
  }

  /// `You can write while it runs…`
  String get hintRunning {
    return Intl.message(
      'You can write while it runs…',
      name: 'hintRunning',
      desc: '',
      args: [],
    );
  }

  /// `What next?`
  String get hintDone {
    return Intl.message('What next?', name: 'hintDone', desc: '', args: []);
  }

  /// `Tell it what you know about {node}…`
  String hintFailed(Object node) {
    return Intl.message(
      'Tell it what you know about $node…',
      name: 'hintFailed',
      desc: '',
      args: [node],
    );
  }

  /// `+ from Explorer`
  String get addFromExplorer {
    return Intl.message(
      '+ from Explorer',
      name: 'addFromExplorer',
      desc: '',
      args: [],
    );
  }

  /// `Open a site first; its nodes can then be added here as @ chips.`
  String get addFromExplorerNone {
    return Intl.message(
      'Open a site first; its nodes can then be added here as @ chips.',
      name: 'addFromExplorerNone',
      desc: '',
      args: [],
    );
  }

  /// `the assistant says`
  String get modelSays {
    return Intl.message(
      'the assistant says',
      name: 'modelSays',
      desc: '',
      args: [],
    );
  }

  /// `what the assistant read about it`
  String get modelReviewed {
    return Intl.message(
      'what the assistant read about it',
      name: 'modelReviewed',
      desc: '',
      args: [],
    );
  }

  /// `replaces this plan`
  String get fixReplaces {
    return Intl.message(
      'replaces this plan',
      name: 'fixReplaces',
      desc: '',
      args: [],
    );
  }

  /// `{n, plural, =0{nothing · its guess} =1{1 change · its guess} other{{n} changes · its guess}}`
  String changesGuess(num n) {
    return Intl.plural(
      n,
      zero: 'nothing · its guess',
      one: '1 change · its guess',
      other: '$n changes · its guess',
      name: 'changesGuess',
      desc: '',
      args: [n],
    );
  }

  /// `Ways out`
  String get waysOut {
    return Intl.message('Ways out', name: 'waysOut', desc: '', args: []);
  }

  /// `The assistant reads why it stopped…`
  String get reviewingNote {
    return Intl.message(
      'The assistant reads why it stopped…',
      name: 'reviewingNote',
      desc: '',
      args: [],
    );
  }

  /// `A pick is a new ask. Its plan is checked and waits for your approval, step by step.`
  String get waysNote {
    return Intl.message(
      'A pick is a new ask. Its plan is checked and waits for your approval, step by step.',
      name: 'waysNote',
      desc: '',
      args: [],
    );
  }

  /// `With require_approval “{mode}”, the plan of a pick runs its write steps without a person. The tag is the assistant's guess, not a check. Read a tile before you pick it.`
  String waysCaution(Object mode) {
    return Intl.message(
      'With require_approval “$mode”, the plan of a pick runs its write steps without a person. The tag is the assistant\'s guess, not a check. Read a tile before you pick it.',
      name: 'waysCaution',
      desc: '',
      args: [mode],
    );
  }

  /// `{n, plural, =0{Make a plan} =1{Make a plan for 1 unit} other{Make a plan for {n} units}}`
  String moreButton(num n) {
    return Intl.plural(
      n,
      zero: 'Make a plan',
      one: 'Make a plan for 1 unit',
      other: 'Make a plan for $n units',
      name: 'moreButton',
      desc: '',
      args: [n],
    );
  }

  /// `Tick the nodes the plan is for.`
  String get moreNone {
    return Intl.message(
      'Tick the nodes the plan is for.',
      name: 'moreNone',
      desc: '',
      args: [],
    );
  }

  /// `The rows are the assistant's. Its plan for them waits for your approval.`
  String get moreNote {
    return Intl.message(
      'The rows are the assistant\'s. Its plan for them waits for your approval.',
      name: 'moreNote',
      desc: '',
      args: [],
    );
  }

  /// `replaced`
  String get replacedTitle {
    return Intl.message('replaced', name: 'replacedTitle', desc: '', args: []);
  }

  /// `This plan was replaced by tasks/{id} and cannot be approved. Approve the plan of that task instead.`
  String replacedNote(Object id) {
    return Intl.message(
      'This plan was replaced by tasks/$id and cannot be approved. Approve the plan of that task instead.',
      name: 'replacedNote',
      desc: '',
      args: [id],
    );
  }

  /// `Open tasks/{id}`
  String openReplacement(Object id) {
    return Intl.message(
      'Open tasks/$id',
      name: 'openReplacement',
      desc: '',
      args: [id],
    );
  }

  /// `replaced by {id}`
  String taskReplaced(Object id) {
    return Intl.message(
      'replaced by $id',
      name: 'taskReplaced',
      desc: '',
      args: [id],
    );
  }

  /// `only the asker of this task, or config on the agent link, can follow it up`
  String get followNeeds {
    return Intl.message(
      'only the asker of this task, or config on the agent link, can follow it up',
      name: 'followNeeds',
      desc: '',
      args: [],
    );
  }

  /// `The schema of this step is not known yet (an earlier step makes its node): its arguments are masked, and none goes into a saved plan.`
  String get argsMasked {
    return Intl.message(
      'The schema of this step is not known yet (an earlier step makes its node): its arguments are masked, and none goes into a saved plan.',
      name: 'argsMasked',
      desc: '',
      args: [],
    );
  }

  /// `Show arguments`
  String get showArgs {
    return Intl.message('Show arguments', name: 'showArgs', desc: '', args: []);
  }

  /// `Hide arguments`
  String get hideArgs {
    return Intl.message('Hide arguments', name: 'hideArgs', desc: '', args: []);
  }

  /// `Stopped at step {n} · {code}`
  String stoppedAtCode(Object n, Object code) {
    return Intl.message(
      'Stopped at step $n · $code',
      name: 'stoppedAtCode',
      desc: '',
      args: [n, code],
    );
  }

  /// `replaces this plan; with require_approval “{mode}” the new plan's write steps run without a person`
  String fixReplacesNoPerson(Object mode) {
    return Intl.message(
      'replaces this plan; with require_approval “$mode” the new plan\'s write steps run without a person',
      name: 'fixReplacesNoPerson',
      desc: '',
      args: [mode],
    );
  }

  /// `Who approves`
  String get mayDoModes {
    return Intl.message('Who approves', name: 'mayDoModes', desc: '', args: []);
  }

  /// `Every step`
  String get modeWrite {
    return Intl.message('Every step', name: 'modeWrite', desc: '', args: []);
  }

  /// `A person approves each set and invoke. Recommended.`
  String get modeWriteDetail {
    return Intl.message(
      'A person approves each set and invoke. Recommended.',
      name: 'modeWriteDetail',
      desc: '',
      args: [],
    );
  }

  /// `Only config steps`
  String get modeConfig {
    return Intl.message(
      'Only config steps',
      name: 'modeConfig',
      desc: '',
      args: [],
    );
  }

  /// `Write steps run at once with the agent's own key; config steps wait for a person.`
  String get modeConfigDetail {
    return Intl.message(
      'Write steps run at once with the agent\'s own key; config steps wait for a person.',
      name: 'modeConfigDetail',
      desc: '',
      args: [],
    );
  }

  /// `Never — write steps run at once; config steps still wait for a person`
  String get modeNever {
    return Intl.message(
      'Never — write steps run at once; config steps still wait for a person',
      name: 'modeNever',
      desc: '',
      args: [],
    );
  }

  /// `The agent runs config steps only with a person's token, as in “Only config steps”. Text in the tree can steer the plan.`
  String get modeNeverDetail {
    return Intl.message(
      'The agent runs config steps only with a person\'s token, as in “Only config steps”. Text in the tree can steer the plan.',
      name: 'modeNeverDetail',
      desc: '',
      args: [],
    );
  }

  /// `Where it may propose changes`
  String get prefixesLabel {
    return Intl.message(
      'Where it may propose changes',
      name: 'prefixesLabel',
      desc: '',
      args: [],
    );
  }

  /// `allowed_prefixes · outside them a step is refused at the check.`
  String get prefixesNote {
    return Intl.message(
      'allowed_prefixes · outside them a step is refused at the check.',
      name: 'prefixesNote',
      desc: '',
      args: [],
    );
  }

  /// `+ prefix`
  String get addPrefix {
    return Intl.message('+ prefix', name: 'addPrefix', desc: '', args: []);
  }

  /// `Today`
  String get factToday {
    return Intl.message('Today', name: 'factToday', desc: '', args: []);
  }

  /// `{used} of {budget} tokens`
  String todayUsed(Object used, Object budget) {
    return Intl.message(
      '$used of $budget tokens',
      name: 'todayUsed',
      desc: '',
      args: [used, budget],
    );
  }

  /// `set · never shown`
  String get apiKeySet {
    return Intl.message(
      'set · never shown',
      name: 'apiKeySet',
      desc: '',
      args: [],
    );
  }

  /// `not set`
  String get apiKeyNotSet {
    return Intl.message('not set', name: 'apiKeyNotSet', desc: '', args: []);
  }

  /// `not known: needs config on sys/links/{id}`
  String apiKeyUnknown(Object id) {
    return Intl.message(
      'not known: needs config on sys/links/$id',
      name: 'apiKeyUnknown',
      desc: '',
      args: [id],
    );
  }

  /// `Sent to`
  String get factSentTo {
    return Intl.message('Sent to', name: 'factSentTo', desc: '', args: []);
  }

  /// `These are params of the agent link (needs config). A pick is staged and runs when you apply it in Review. Changing where the key is sent deletes the key; enter it again after.`
  String get mayDoEditNote {
    return Intl.message(
      'These are params of the agent link (needs config). A pick is staged and runs when you apply it in Review. Changing where the key is sent deletes the key; enter it again after.',
      name: 'mayDoEditNote',
      desc: '',
      args: [],
    );
  }

  /// `A change of the agent's params is staged. It runs when you apply it in Review.`
  String get paramsStaged {
    return Intl.message(
      'A change of the agent\'s params is staged. It runs when you apply it in Review.',
      name: 'paramsStaged',
      desc: '',
      args: [],
    );
  }

  /// `Add a prefix`
  String get addPrefixTitle {
    return Intl.message(
      'Add a prefix',
      name: 'addPrefixTitle',
      desc: '',
      args: [],
    );
  }

  /// `A key prefix the agent may propose changes under, written in full: {example}.`
  String addPrefixNote(Object example) {
    return Intl.message(
      'A key prefix the agent may propose changes under, written in full: $example.',
      name: 'addPrefixNote',
      desc: '',
      args: [example],
    );
  }

  /// `wy/…`
  String get addPrefixHint {
    return Intl.message('wy/…', name: 'addPrefixHint', desc: '', args: []);
  }

  /// `Stage`
  String get addPrefixButton {
    return Intl.message('Stage', name: 'addPrefixButton', desc: '', args: []);
  }

  /// `Assistant`
  String get drawerTitle {
    return Intl.message('Assistant', name: 'drawerTitle', desc: '', args: []);
  }

  /// `Open full`
  String get openFull {
    return Intl.message('Open full', name: 'openFull', desc: '', args: []);
  }

  /// `Close (Cmd+J)`
  String get closeDrawer {
    return Intl.message(
      'Close (Cmd+J)',
      name: 'closeDrawer',
      desc: '',
      args: [],
    );
  }

  /// `Trend {point}`
  String trendPoint(Object point) {
    return Intl.message(
      'Trend $point',
      name: 'trendPoint',
      desc: '',
      args: [point],
    );
  }

  /// `A message to copy`
  String get draftTitle {
    return Intl.message(
      'A message to copy',
      name: 'draftTitle',
      desc: '',
      args: [],
    );
  }

  /// `The plan still waits for your approval: nothing is sent to anyone. Copy the text and send it yourself.`
  String get draftNote {
    return Intl.message(
      'The plan still waits for your approval: nothing is sent to anyone. Copy the text and send it yourself.',
      name: 'draftNote',
      desc: '',
      args: [],
    );
  }

  /// `Copy`
  String get copyText {
    return Intl.message('Copy', name: 'copyText', desc: '', args: []);
  }

  /// `Copied.`
  String get draftCopied {
    return Intl.message('Copied.', name: 'draftCopied', desc: '', args: []);
  }

  /// `Ask about what you see… (Cmd+Enter)`
  String get drawerHint {
    return Intl.message(
      'Ask about what you see… (Cmd+Enter)',
      name: 'drawerHint',
      desc: '',
      args: [],
    );
  }

  /// `Sending asks for a new plan: this plan is replaced and can no longer be approved.`
  String get composerReplaces {
    return Intl.message(
      'Sending asks for a new plan: this plan is replaced and can no longer be approved.',
      name: 'composerReplaces',
      desc: '',
      args: [],
    );
  }

  /// `Show the arguments of step {n} first: its schema is not known, so they are masked.`
  String approveReveal(Object n) {
    return Intl.message(
      'Show the arguments of step $n first: its schema is not known, so they are masked.',
      name: 'approveReveal',
      desc: '',
      args: [n],
    );
  }

  /// `a draft to copy · sends nothing`
  String get draftTileNote {
    return Intl.message(
      'a draft to copy · sends nothing',
      name: 'draftTileNote',
      desc: '',
      args: [],
    );
  }

  /// `The assistant suggests`
  String get drawerSuggests {
    return Intl.message(
      'The assistant suggests',
      name: 'drawerSuggests',
      desc: '',
      args: [],
    );
  }

  /// `a new ask that follows this task`
  String get followUpTileNote {
    return Intl.message(
      'a new ask that follows this task',
      name: 'followUpTileNote',
      desc: '',
      args: [],
    );
  }

  /// `What I found · read only`
  String get foundTitle {
    return Intl.message(
      'What I found · read only',
      name: 'foundTitle',
      desc: '',
      args: [],
    );
  }

  /// `The words are the assistant's. Each mark is the node's live value now, read with your rights.`
  String get foundNote {
    return Intl.message(
      'The words are the assistant\'s. Each mark is the node\'s live value now, read with your rights.',
      name: 'foundNote',
      desc: '',
      args: [],
    );
  }

  /// `good now`
  String get foundGood {
    return Intl.message('good now', name: 'foundGood', desc: '', args: []);
  }

  /// `bad now`
  String get foundBad {
    return Intl.message('bad now', name: 'foundBad', desc: '', args: []);
  }

  /// `no value read`
  String get foundNoValue {
    return Intl.message(
      'no value read',
      name: 'foundNoValue',
      desc: '',
      args: [],
    );
  }

  /// `{point} · last {range}`
  String timelineLabel(String point, String range) {
    return Intl.message(
      '$point · last $range',
      name: 'timelineLabel',
      desc: '',
      args: [point, range],
    );
  }

  /// `From sys/audit`
  String get timelineAudit {
    return Intl.message(
      'From sys/audit',
      name: 'timelineAudit',
      desc: '',
      args: [],
    );
  }

  /// `No changes of this point in the last 500 records of sys/audit.`
  String get timelineAuditNone {
    return Intl.message(
      'No changes of this point in the last 500 records of sys/audit.',
      name: 'timelineAuditNone',
      desc: '',
      args: [],
    );
  }

  /// `{who} · {op} {key}`
  String timelineAuditLine(String who, String op, String key) {
    return Intl.message(
      '$who · $op $key',
      name: 'timelineAuditLine',
      desc: '',
      args: [who, op, key],
    );
  }

  /// `Add a node of {site} as @ chip: filter, or type its key`
  String pickKeyHint(String site) {
    return Intl.message(
      'Add a node of $site as @ chip: filter, or type its key',
      name: 'pickKeyHint',
      desc: '',
      args: [site],
    );
  }

  /// `Attach {key}`
  String pickKeyTyped(String key) {
    return Intl.message(
      'Attach $key',
      name: 'pickKeyTyped',
      desc: '',
      args: [key],
    );
  }

  /// `selected in Explorer`
  String get pickKeySelected {
    return Intl.message(
      'selected in Explorer',
      name: 'pickKeySelected',
      desc: '',
      args: [],
    );
  }

  /// `{n} keys are attached, the most one ask takes. Remove one first.`
  String pickKeyFull(String n) {
    return Intl.message(
      '$n keys are attached, the most one ask takes. Remove one first.',
      name: 'pickKeyFull',
      desc: '',
      args: [n],
    );
  }

  /// `uncertain now`
  String get foundUncertain {
    return Intl.message(
      'uncertain now',
      name: 'foundUncertain',
      desc: '',
      args: [],
    );
  }

  /// `{n} not noted: your rights had expired. They last 5 min after your last call on this task; the turn after a run does not renew them.`
  String foundRefusedExpired(String n) {
    return Intl.message(
      '$n not noted: your rights had expired. They last 5 min after your last call on this task; the turn after a run does not renew them.',
      name: 'foundRefusedExpired',
      desc: '',
      args: [n],
    );
  }

  /// `{n} not noted: your rights were not known (the agent restarted, or the ask carried none).`
  String foundRefusedUnknown(String n) {
    return Intl.message(
      '$n not noted: your rights were not known (the agent restarted, or the ask carried none).',
      name: 'foundRefusedUnknown',
      desc: '',
      args: [n],
    );
  }

  /// `{n} not noted: outside what you or the agent may read.`
  String foundRefusedOutside(String n) {
    return Intl.message(
      '$n not noted: outside what you or the agent may read.',
      name: 'foundRefusedOutside',
      desc: '',
      args: [n],
    );
  }

  /// `{n} not noted: a task holds at most 12.`
  String foundRefusedLimit(String n) {
    return Intl.message(
      '$n not noted: a task holds at most 12.',
      name: 'foundRefusedLimit',
      desc: '',
      args: [n],
    );
  }

  /// `{n} not noted: not a node key.`
  String foundRefusedInvalid(String n) {
    return Intl.message(
      '$n not noted: not a node key.',
      name: 'foundRefusedInvalid',
      desc: '',
      args: [n],
    );
  }

  /// `{key} is outside what the agent may read`
  String pickKeyOutside(String key) {
    return Intl.message(
      '$key is outside what the agent may read',
      name: 'pickKeyOutside',
      desc: '',
      args: [key],
    );
  }

  /// `good`
  String get qualityGood {
    return Intl.message('good', name: 'qualityGood', desc: '', args: []);
  }

  /// `uncertain`
  String get qualityUncertain {
    return Intl.message(
      'uncertain',
      name: 'qualityUncertain',
      desc: '',
      args: [],
    );
  }

  /// `bad`
  String get qualityBad {
    return Intl.message('bad', name: 'qualityBad', desc: '', args: []);
  }

  /// `WASM`
  String get modeWasm {
    return Intl.message('WASM', name: 'modeWasm', desc: '', args: []);
  }

  /// `draft`
  String get treeDraft {
    return Intl.message('draft', name: 'treeDraft', desc: '', args: []);
  }

  /// `HR`
  String get areaHolding {
    return Intl.message('HR', name: 'areaHolding', desc: '', args: []);
  }

  /// `IR`
  String get areaInput {
    return Intl.message('IR', name: 'areaInput', desc: '', args: []);
  }

  /// `Coil`
  String get areaCoil {
    return Intl.message('Coil', name: 'areaCoil', desc: '', args: []);
  }

  /// `DI`
  String get areaDiscrete {
    return Intl.message('DI', name: 'areaDiscrete', desc: '', args: []);
  }

  /// `{site} takes no config changes from {upstream}: turn on allow_config of upstream {upstream} on {site} (sys/upstream), or install through the gateway of {site}`
  String upstreamConfigOff(String site, String upstream) {
    return Intl.message(
      '$site takes no config changes from $upstream: turn on allow_config of upstream $upstream on $site (sys/upstream), or install through the gateway of $site',
      name: 'upstreamConfigOff',
      desc: '',
      args: [site, upstream],
    );
  }

  /// `needs {level} on {path}`
  String needsLevelOn(String level, String path) {
    return Intl.message(
      'needs $level on $path',
      name: 'needsLevelOn',
      desc: '',
      args: [level, path],
    );
  }

  /// `RW`
  String get pointRw {
    return Intl.message('RW', name: 'pointRw', desc: '', args: []);
  }

  /// `R`
  String get pointR {
    return Intl.message('R', name: 'pointR', desc: '', args: []);
  }

  /// `1 h`
  String get historyRange1h {
    return Intl.message('1 h', name: 'historyRange1h', desc: '', args: []);
  }

  /// `24 h`
  String get historyRange24h {
    return Intl.message('24 h', name: 'historyRange24h', desc: '', args: []);
  }

  /// `7 d`
  String get historyRange7d {
    return Intl.message('7 d', name: 'historyRange7d', desc: '', args: []);
  }

  /// `v{version}`
  String factVersionOf(int version) {
    return Intl.message(
      'v$version',
      name: 'factVersionOf',
      desc: '',
      args: [version],
    );
  }

  /// `none`
  String get levelNone {
    return Intl.message('none', name: 'levelNone', desc: '', args: []);
  }

  /// `list`
  String get levelList {
    return Intl.message('list', name: 'levelList', desc: '', args: []);
  }

  /// `read`
  String get levelRead {
    return Intl.message('read', name: 'levelRead', desc: '', args: []);
  }

  /// `write`
  String get levelWrite {
    return Intl.message('write', name: 'levelWrite', desc: '', args: []);
  }

  /// `config`
  String get levelConfig {
    return Intl.message('config', name: 'levelConfig', desc: '', args: []);
  }

  /// `error`
  String get flowProblemUnknown {
    return Intl.message(
      'error',
      name: 'flowProblemUnknown',
      desc: '',
      args: [],
    );
  }

  /// `Not known`
  String get modeUnknown {
    return Intl.message('Not known', name: 'modeUnknown', desc: '', args: []);
  }

  /// `The agent's settings could not be read, so who approves is not known.`
  String get modeUnknownDetail {
    return Intl.message(
      'The agent\'s settings could not be read, so who approves is not known.',
      name: 'modeUnknownDetail',
      desc: '',
      args: [],
    );
  }

  /// `Who approves is not known (the agent's settings could not be read): the plan of a pick may run its write steps without a person. The tag is the assistant's guess, not a check. Read a tile before you pick it.`
  String get modeUnknownCaution {
    return Intl.message(
      'Who approves is not known (the agent\'s settings could not be read): the plan of a pick may run its write steps without a person. The tag is the assistant\'s guess, not a check. Read a tile before you pick it.',
      name: 'modeUnknownCaution',
      desc: '',
      args: [],
    );
  }

  /// `replaces this plan; who approves is not known, so the new plan's write steps may run without a person`
  String get fixReplacesModeUnknown {
    return Intl.message(
      'replaces this plan; who approves is not known, so the new plan\'s write steps may run without a person',
      name: 'fixReplacesModeUnknown',
      desc: '',
      args: [],
    );
  }

  /// `30 d`
  String get historyRange30d {
    return Intl.message('30 d', name: 'historyRange30d', desc: '', args: []);
  }

  /// `A password cannot be empty or only spaces.`
  String get passwordBlank {
    return Intl.message(
      'A password cannot be empty or only spaces.',
      name: 'passwordBlank',
      desc: '',
      args: [],
    );
  }

  /// `You may not run it: this needs write on the flow, and the rights of what the block and the blocks after it act on.`
  String get errRunDenied {
    return Intl.message(
      'You may not run it: this needs write on the flow, and the rights of what the block and the blocks after it act on.',
      name: 'errRunDenied',
      desc: '',
      args: [],
    );
  }

  /// `The flow is not running.`
  String get errRunNotRunning {
    return Intl.message(
      'The flow is not running.',
      name: 'errRunNotRunning',
      desc: '',
      args: [],
    );
  }

  /// `This broker has no trigger action (it needs ADR 0040).`
  String get errRunNoTrigger {
    return Intl.message(
      'This broker has no trigger action (it needs ADR 0040).',
      name: 'errRunNoTrigger',
      desc: '',
      args: [],
    );
  }

  /// `This block cannot be run by hand.`
  String get errRunNotByHand {
    return Intl.message(
      'This block cannot be run by hand.',
      name: 'errRunNotByHand',
      desc: '',
      args: [],
    );
  }

  /// `Its meta names no level it can be set at, so nothing was staged.`
  String get errNotSettable {
    return Intl.message(
      'Its meta names no level it can be set at, so nothing was staged.',
      name: 'errNotSettable',
      desc: '',
      args: [],
    );
  }

  /// `Studio is not connected to a gateway.`
  String get errNotConnected {
    return Intl.message(
      'Studio is not connected to a gateway.',
      name: 'errNotConnected',
      desc: '',
      args: [],
    );
  }

  /// `There is no assistant link on this site.`
  String get errNoAssistant {
    return Intl.message(
      'There is no assistant link on this site.',
      name: 'errNoAssistant',
      desc: '',
      args: [],
    );
  }

  /// `The assistant started no task. Check that its API key is set.`
  String get errAssistantNoTask {
    return Intl.message(
      'The assistant started no task. Check that its API key is set.',
      name: 'errAssistantNoTask',
      desc: '',
      args: [],
    );
  }

  /// `The parameters of the agent link could not be read, so nothing was staged.`
  String get errAgentParamsUnread {
    return Intl.message(
      'The parameters of the agent link could not be read, so nothing was staged.',
      name: 'errAgentParamsUnread',
      desc: '',
      args: [],
    );
  }

  /// `The record of task {task} is not one Studio reads.`
  String errTaskRecordInvalid(String task) {
    return Intl.message(
      'The record of task $task is not one Studio reads.',
      name: 'errTaskRecordInvalid',
      desc: '',
      args: [task],
    );
  }

  /// `The library block {name} is not one Studio reads.`
  String errLibraryBlockInvalid(String name) {
    return Intl.message(
      'The library block $name is not one Studio reads.',
      name: 'errLibraryBlockInvalid',
      desc: '',
      args: [name],
    );
  }

  /// `The definition of flow {flow} is not one Studio reads.`
  String errFlowDefInvalid(String flow) {
    return Intl.message(
      'The definition of flow $flow is not one Studio reads.',
      name: 'errFlowDefInvalid',
      desc: '',
      args: [flow],
    );
  }

  /// `{what} The field {field} does not read.`
  String errUnreadableField(String what, String field) {
    return Intl.message(
      '$what The field $field does not read.',
      name: 'errUnreadableField',
      desc: '',
      args: [what, field],
    );
  }

  /// `This node has no edit action.`
  String get errNoEditAction {
    return Intl.message(
      'This node has no edit action.',
      name: 'errNoEditAction',
      desc: '',
      args: [],
    );
  }

  /// `The port is 1 to 65535.`
  String get errPortOutOfRange {
    return Intl.message(
      'The port is 1 to 65535.',
      name: 'errPortOutOfRange',
      desc: '',
      args: [],
    );
  }

  /// `No device key on {platform}.`
  String errNoDeviceKey(String platform) {
    return Intl.message(
      'No device key on $platform.',
      name: 'errNoDeviceKey',
      desc: '',
      args: [platform],
    );
  }

  /// `The file ended at {offset} of {size} bytes.`
  String errFileEndedEarly(int offset, int size) {
    return Intl.message(
      'The file ended at $offset of $size bytes.',
      name: 'errFileEndedEarly',
      desc: '',
      args: [offset, size],
    );
  }

  /// `The broker sent an empty part before the end.`
  String get errEmptyPart {
    return Intl.message(
      'The broker sent an empty part before the end.',
      name: 'errEmptyPart',
      desc: '',
      args: [],
    );
  }

  /// `The prompt was cancelled.`
  String get errSignCancelled {
    return Intl.message(
      'The prompt was cancelled.',
      name: 'errSignCancelled',
      desc: '',
      args: [],
    );
  }

  /// `The system locked the key after too many tries.`
  String get errSignLockedOut {
    return Intl.message(
      'The system locked the key after too many tries.',
      name: 'errSignLockedOut',
      desc: '',
      args: [],
    );
  }

  /// `The key no longer opens.`
  String get errSignKeyGone {
    return Intl.message(
      'The key no longer opens.',
      name: 'errSignKeyGone',
      desc: '',
      args: [],
    );
  }

  /// `Biometrics are not available on this computer.`
  String get errSignUnavailable {
    return Intl.message(
      'Biometrics are not available on this computer.',
      name: 'errSignUnavailable',
      desc: '',
      args: [],
    );
  }

  /// `The system could not use the device key. The log of Studio says why.`
  String get errSignFailed {
    return Intl.message(
      'The system could not use the device key. The log of Studio says why.',
      name: 'errSignFailed',
      desc: '',
      args: [],
    );
  }

  /// `The gateway did not say what it serves. Nothing was sent. Try again.`
  String get errGatewaySilent {
    return Intl.message(
      'The gateway did not say what it serves. Nothing was sent. Try again.',
      name: 'errGatewaySilent',
      desc: '',
      args: [],
    );
  }

  /// `The gateway does not vouch for a viewer server at {name}. It refuses its own names and addresses, and names of no computer. Remove this name, or use another one that leads to this computer.`
  String errViewerNameRefused(String name) {
    return Intl.message(
      'The gateway does not vouch for a viewer server at $name. It refuses its own names and addresses, and names of no computer. Remove this name, or use another one that leads to this computer.',
      name: 'errViewerNameRefused',
      desc: '',
      args: [name],
    );
  }

  /// `The gateway already has 32 viewer servers. Remove one that is not used.`
  String get errViewerTooMany {
    return Intl.message(
      'The gateway already has 32 viewer servers. Remove one that is not used.',
      name: 'errViewerTooMany',
      desc: '',
      args: [],
    );
  }

  /// `This view reads nothing from the site, so no session can be made for it alone. Copy the link and log in on the page.`
  String get errViewReadsNothing {
    return Intl.message(
      'This view reads nothing from the site, so no session can be made for it alone. Copy the link and log in on the page.',
      name: 'errViewReadsNothing',
      desc: '',
      args: [],
    );
  }

  /// `This view reads {count} keys. A session for one view takes at most {most}. Copy the link and log in on the page.`
  String errViewTooManyKeys(int count, int most) {
    return Intl.message(
      'This view reads $count keys. A session for one view takes at most $most. Copy the link and log in on the page.',
      name: 'errViewTooManyKeys',
      desc: '',
      args: [count, most],
    );
  }

  /// `This view reads {key}. A session for one view cannot reach it. Copy the link and log in on the page.`
  String errViewKeyTooWide(String key) {
    return Intl.message(
      'This view reads $key. A session for one view cannot reach it. Copy the link and log in on the page.',
      name: 'errViewKeyTooWide',
      desc: '',
      args: [key],
    );
  }

  /// `Register this Studio as a viewer server`
  String get errDeedRegisterViewer {
    return Intl.message(
      'Register this Studio as a viewer server',
      name: 'errDeedRegisterViewer',
      desc: '',
      args: [],
    );
  }

  /// `Change the record of this viewer server`
  String get errDeedChangeViewer {
    return Intl.message(
      'Change the record of this viewer server',
      name: 'errDeedChangeViewer',
      desc: '',
      args: [],
    );
  }

  /// `Open the view in a browser`
  String get errDeedOpenInBrowser {
    return Intl.message(
      'Open the view in a browser',
      name: 'errDeedOpenInBrowser',
      desc: '',
      args: [],
    );
  }

  /// `No link runs the package {name}.`
  String errPackageHasNoLink(String name) {
    return Intl.message(
      'No link runs the package $name.',
      name: 'errPackageHasNoLink',
      desc: '',
      args: [name],
    );
  }

  /// `certificate is not trusted`
  String get answerUntrusted {
    return Intl.message(
      'certificate is not trusted',
      name: 'answerUntrusted',
      desc: '',
      args: [],
    );
  }

  /// `connection refused after {after}`
  String answerRefusedAfter(String after) {
    return Intl.message(
      'connection refused after $after',
      name: 'answerRefusedAfter',
      desc: '',
      args: [after],
    );
  }

  /// `Cloudflare Access asks for a service token`
  String get answerAccess {
    return Intl.message(
      'Cloudflare Access asks for a service token',
      name: 'answerAccess',
      desc: '',
      args: [],
    );
  }

  /// `Cloudflare Access refused the service token`
  String get answerAccessRefused {
    return Intl.message(
      'Cloudflare Access refused the service token',
      name: 'answerAccessRefused',
      desc: '',
      args: [],
    );
  }

  /// `Cloudflare Access is in front of {host}`
  String accessTokenTitle(String host) {
    return Intl.message(
      'Cloudflare Access is in front of $host',
      name: 'accessTokenTitle',
      desc: '',
      args: [host],
    );
  }

  /// `Studio passes it with a service token. Make one in Cloudflare Zero Trust and add it to a Service Auth policy of this application.`
  String get accessTokenWhy {
    return Intl.message(
      'Studio passes it with a service token. Make one in Cloudflare Zero Trust and add it to a Service Auth policy of this application.',
      name: 'accessTokenWhy',
      desc: '',
      args: [],
    );
  }

  /// `Client ID`
  String get accessTokenId {
    return Intl.message('Client ID', name: 'accessTokenId', desc: '', args: []);
  }

  /// `Client secret`
  String get accessTokenSecret {
    return Intl.message(
      'Client secret',
      name: 'accessTokenSecret',
      desc: '',
      args: [],
    );
  }

  /// `Access refused the kept token: it is expired or wrong, or the application has no Service Auth policy with it.`
  String get accessTokenRefused {
    return Intl.message(
      'Access refused the kept token: it is expired or wrong, or the application has no Service Auth policy with it.',
      name: 'accessTokenRefused',
      desc: '',
      args: [],
    );
  }

  /// `This is not a client ID and a client secret. Copy both from Cloudflare.`
  String get accessTokenInvalid {
    return Intl.message(
      'This is not a client ID and a client secret. Copy both from Cloudflare.',
      name: 'accessTokenInvalid',
      desc: '',
      args: [],
    );
  }

  /// `Kept in a file only you can read on this computer, and sent to {host} alone.`
  String accessTokenKept(String host) {
    return Intl.message(
      'Kept in a file only you can read on this computer, and sent to $host alone.',
      name: 'accessTokenKept',
      desc: '',
      args: [host],
    );
  }

  /// `Keep and try again`
  String get accessTokenKeep {
    return Intl.message(
      'Keep and try again',
      name: 'accessTokenKeep',
      desc: '',
      args: [],
    );
  }

  /// `Forget the token`
  String get accessTokenForget {
    return Intl.message(
      'Forget the token',
      name: 'accessTokenForget',
      desc: '',
      args: [],
    );
  }

  /// `no network route`
  String get answerNoRoute {
    return Intl.message(
      'no network route',
      name: 'answerNoRoute',
      desc: '',
      args: [],
    );
  }

  /// `{ms} ms`
  String answerMs(int ms) {
    return Intl.message('$ms ms', name: 'answerMs', desc: '', args: [ms]);
  }

  /// `{s} s`
  String answerSeconds(int s) {
    return Intl.message('$s s', name: 'answerSeconds', desc: '', args: [s]);
  }

  /// `failed ({type})`
  String answerFailed(String type) {
    return Intl.message(
      'failed ($type)',
      name: 'answerFailed',
      desc: '',
      args: [type],
    );
  }

  /// `timed out`
  String get answerTimedOut {
    return Intl.message(
      'timed out',
      name: 'answerTimedOut',
      desc: '',
      args: [],
    );
  }

  /// `not a WYRM gateway`
  String get answerNotGateway {
    return Intl.message(
      'not a WYRM gateway',
      name: 'answerNotGateway',
      desc: '',
      args: [],
    );
  }

  /// `not a WYRM gateway: the field {path} does not read`
  String answerWrongShape(String path) {
    return Intl.message(
      'not a WYRM gateway: the field $path does not read',
      name: 'answerWrongShape',
      desc: '',
      args: [path],
    );
  }

  /// `HTTP {code}`
  String answerHttp(int code) {
    return Intl.message(
      'HTTP $code',
      name: 'answerHttp',
      desc: '',
      args: [code],
    );
  }

  /// `assistant`
  String get errThingAssistant {
    return Intl.message(
      'assistant',
      name: 'errThingAssistant',
      desc: '',
      args: [],
    );
  }

  /// `profile`
  String get errThingProfile {
    return Intl.message('profile', name: 'errThingProfile', desc: '', args: []);
  }

  /// `device {id}`
  String errThingDevice(String id) {
    return Intl.message(
      'device $id',
      name: 'errThingDevice',
      desc: '',
      args: [id],
    );
  }

  /// `{label}: {value}`
  String errCopyLine(String label, String value) {
    return Intl.message(
      '$label: $value',
      name: 'errCopyLine',
      desc: '',
      args: [label, value],
    );
  }

  /// `Message`
  String get errRowMessage {
    return Intl.message('Message', name: 'errRowMessage', desc: '', args: []);
  }

  /// `step {n}: {names}`
  String planSavedStep(int n, String names) {
    return Intl.message(
      'step $n: $names',
      name: 'planSavedStep',
      desc: '',
      args: [n, names],
    );
  }

  /// `macOS`
  String get osMac {
    return Intl.message('macOS', name: 'osMac', desc: '', args: []);
  }

  /// `Windows`
  String get osWindows {
    return Intl.message('Windows', name: 'osWindows', desc: '', args: []);
  }

  /// `iOS`
  String get osIos {
    return Intl.message('iOS', name: 'osIos', desc: '', args: []);
  }

  /// `Android`
  String get osAndroid {
    return Intl.message('Android', name: 'osAndroid', desc: '', args: []);
  }

  /// `Linux`
  String get osLinux {
    return Intl.message('Linux', name: 'osLinux', desc: '', args: []);
  }

  /// `web`
  String get osWeb {
    return Intl.message('web', name: 'osWeb', desc: '', args: []);
  }

  /// `unknown`
  String get osUnknown {
    return Intl.message('unknown', name: 'osUnknown', desc: '', args: []);
  }

  /// `Modbus`
  String get linkTitleModbus {
    return Intl.message('Modbus', name: 'linkTitleModbus', desc: '', args: []);
  }

  /// `TCP, RTU over TCP, serial RTU · master and slave`
  String get linkSummaryModbus {
    return Intl.message(
      'TCP, RTU over TCP, serial RTU · master and slave',
      name: 'linkSummaryModbus',
      desc: '',
      args: [],
    );
  }

  /// `OPC UA client`
  String get linkTitleOpcua {
    return Intl.message(
      'OPC UA client',
      name: 'linkTitleOpcua',
      desc: '',
      args: [],
    );
  }

  /// `Nodes of OPC UA servers as points`
  String get linkSummaryOpcua {
    return Intl.message(
      'Nodes of OPC UA servers as points',
      name: 'linkSummaryOpcua',
      desc: '',
      args: [],
    );
  }

  /// `BACnet/IP`
  String get linkTitleBacnet {
    return Intl.message(
      'BACnet/IP',
      name: 'linkTitleBacnet',
      desc: '',
      args: [],
    );
  }

  /// `Who-Is/I-Am, RPM, BBMD, routed devices`
  String get linkSummaryBacnet {
    return Intl.message(
      'Who-Is/I-Am, RPM, BBMD, routed devices',
      name: 'linkSummaryBacnet',
      desc: '',
      args: [],
    );
  }

  /// `Siemens S7`
  String get linkTitleS7 {
    return Intl.message('Siemens S7', name: 'linkTitleS7', desc: '', args: []);
  }

  /// `S7-300/400/1200/1500 over ISO-on-TCP`
  String get linkSummaryS7 {
    return Intl.message(
      'S7-300/400/1200/1500 over ISO-on-TCP',
      name: 'linkSummaryS7',
      desc: '',
      args: [],
    );
  }

  /// `SNMP`
  String get linkTitleSnmp {
    return Intl.message('SNMP', name: 'linkTitleSnmp', desc: '', args: []);
  }

  /// `v2c and v3 agents`
  String get linkSummarySnmp {
    return Intl.message(
      'v2c and v3 agents',
      name: 'linkSummarySnmp',
      desc: '',
      args: [],
    );
  }

  /// `MQTT`
  String get linkTitleMqtt {
    return Intl.message('MQTT', name: 'linkTitleMqtt', desc: '', args: []);
  }

  /// `Topics as points`
  String get linkSummaryMqtt {
    return Intl.message(
      'Topics as points',
      name: 'linkSummaryMqtt',
      desc: '',
      args: [],
    );
  }

  /// `HTTP / REST`
  String get linkTitleHttp {
    return Intl.message(
      'HTTP / REST',
      name: 'linkTitleHttp',
      desc: '',
      args: [],
    );
  }

  /// `JSON APIs polled on a schedule`
  String get linkSummaryHttp {
    return Intl.message(
      'JSON APIs polled on a schedule',
      name: 'linkSummaryHttp',
      desc: '',
      args: [],
    );
  }

  /// `Prometheus`
  String get linkTitlePrometheus {
    return Intl.message(
      'Prometheus',
      name: 'linkTitlePrometheus',
      desc: '',
      args: [],
    );
  }

  /// `Scrapes exporters into points`
  String get linkSummaryPrometheus {
    return Intl.message(
      'Scrapes exporters into points',
      name: 'linkSummaryPrometheus',
      desc: '',
      args: [],
    );
  }

  /// `DLMS/COSEM`
  String get linkTitleDlms {
    return Intl.message(
      'DLMS/COSEM',
      name: 'linkTitleDlms',
      desc: '',
      args: [],
    );
  }

  /// `Electricity meters`
  String get linkSummaryDlms {
    return Intl.message(
      'Electricity meters',
      name: 'linkSummaryDlms',
      desc: '',
      args: [],
    );
  }

  /// `Mock`
  String get linkTitleMock {
    return Intl.message('Mock', name: 'linkTitleMock', desc: '', args: []);
  }

  /// `Generated points for tests and benchmarks`
  String get linkSummaryMock {
    return Intl.message(
      'Generated points for tests and benchmarks',
      name: 'linkSummaryMock',
      desc: '',
      args: [],
    );
  }

  /// `Mock device`
  String get linkTitleMockdev {
    return Intl.message(
      'Mock device',
      name: 'linkTitleMockdev',
      desc: '',
      args: [],
    );
  }

  /// `A simulated device on the driver framework`
  String get linkSummaryMockdev {
    return Intl.message(
      'A simulated device on the driver framework',
      name: 'linkSummaryMockdev',
      desc: '',
      args: [],
    );
  }

  /// `S3 and compatibles`
  String get linkTitleS3 {
    return Intl.message(
      'S3 and compatibles',
      name: 'linkTitleS3',
      desc: '',
      args: [],
    );
  }

  /// `A bucket as a tree of folders and files`
  String get linkSummaryS3 {
    return Intl.message(
      'A bucket as a tree of folders and files',
      name: 'linkSummaryS3',
      desc: '',
      args: [],
    );
  }

  /// `Google Drive`
  String get linkTitleGdrive {
    return Intl.message(
      'Google Drive',
      name: 'linkTitleGdrive',
      desc: '',
      args: [],
    );
  }

  /// `A folder or a shared drive`
  String get linkSummaryGdrive {
    return Intl.message(
      'A folder or a shared drive',
      name: 'linkSummaryGdrive',
      desc: '',
      args: [],
    );
  }

  /// `WebDAV`
  String get linkTitleWebdav {
    return Intl.message('WebDAV', name: 'linkTitleWebdav', desc: '', args: []);
  }

  /// `Nextcloud, ownCloud and other WebDAV servers`
  String get linkSummaryWebdav {
    return Intl.message(
      'Nextcloud, ownCloud and other WebDAV servers',
      name: 'linkSummaryWebdav',
      desc: '',
      args: [],
    );
  }

  /// `Local folder`
  String get linkTitleLocalfs {
    return Intl.message(
      'Local folder',
      name: 'linkTitleLocalfs',
      desc: '',
      args: [],
    );
  }

  /// `A directory of the host, USB/SD or a mount`
  String get linkSummaryLocalfs {
    return Intl.message(
      'A directory of the host, USB/SD or a mount',
      name: 'linkSummaryLocalfs',
      desc: '',
      args: [],
    );
  }

  /// `Assistant agent`
  String get linkTitleAgent {
    return Intl.message(
      'Assistant agent',
      name: 'linkTitleAgent',
      desc: '',
      args: [],
    );
  }

  /// `Plans changes for a person to approve`
  String get linkSummaryAgent {
    return Intl.message(
      'Plans changes for a person to approve',
      name: 'linkSummaryAgent',
      desc: '',
      args: [],
    );
  }

  /// `PostgreSQL / TimescaleDB`
  String get linkTitlePostgres {
    return Intl.message(
      'PostgreSQL / TimescaleDB',
      name: 'linkTitlePostgres',
      desc: '',
      args: [],
    );
  }

  /// `Sends the historian’s journal to a database`
  String get linkSummaryPostgres {
    return Intl.message(
      'Sends the historian’s journal to a database',
      name: 'linkSummaryPostgres',
      desc: '',
      args: [],
    );
  }

  /// `InfluxDB 2.x / 3.x`
  String get linkTitleInfluxdb {
    return Intl.message(
      'InfluxDB 2.x / 3.x',
      name: 'linkTitleInfluxdb',
      desc: '',
      args: [],
    );
  }

  /// `Line protocol, tags site and key`
  String get linkSummaryInfluxdb {
    return Intl.message(
      'Line protocol, tags site and key',
      name: 'linkSummaryInfluxdb',
      desc: '',
      args: [],
    );
  }

  /// `MongoDB`
  String get linkTitleMongodb {
    return Intl.message(
      'MongoDB',
      name: 'linkTitleMongodb',
      desc: '',
      args: [],
    );
  }

  /// `History rows as documents`
  String get linkSummaryMongodb {
    return Intl.message(
      'History rows as documents',
      name: 'linkSummaryMongodb',
      desc: '',
      args: [],
    );
  }

  /// `MySQL / MariaDB`
  String get linkTitleMysql {
    return Intl.message(
      'MySQL / MariaDB',
      name: 'linkTitleMysql',
      desc: '',
      args: [],
    );
  }

  /// `History rows as an upsert per batch`
  String get linkSummaryMysql {
    return Intl.message(
      'History rows as an upsert per batch',
      name: 'linkSummaryMysql',
      desc: '',
      args: [],
    );
  }

  /// `DynamoDB`
  String get linkTitleDynamodb {
    return Intl.message(
      'DynamoDB',
      name: 'linkTitleDynamodb',
      desc: '',
      args: [],
    );
  }

  /// `History rows with a TTL`
  String get linkSummaryDynamodb {
    return Intl.message(
      'History rows with a TTL',
      name: 'linkSummaryDynamodb',
      desc: '',
      args: [],
    );
  }

  /// `Scheduler`
  String get linkTitleScheduler {
    return Intl.message(
      'Scheduler',
      name: 'linkTitleScheduler',
      desc: '',
      args: [],
    );
  }

  /// `Weekly schedules and special days`
  String get linkSummaryScheduler {
    return Intl.message(
      'Weekly schedules and special days',
      name: 'linkSummaryScheduler',
      desc: '',
      args: [],
    );
  }

  /// `Alarms`
  String get linkTitleAlarm {
    return Intl.message('Alarms', name: 'linkTitleAlarm', desc: '', args: []);
  }

  /// `Alarm classes, records and acknowledgement`
  String get linkSummaryAlarm {
    return Intl.message(
      'Alarm classes, records and acknowledgement',
      name: 'linkSummaryAlarm',
      desc: '',
      args: [],
    );
  }

  /// `DQL queries`
  String get linkTitleDql {
    return Intl.message(
      'DQL queries',
      name: 'linkTitleDql',
      desc: '',
      args: [],
    );
  }

  /// `Tables from the tree, as DSA queries`
  String get linkSummaryDql {
    return Intl.message(
      'Tables from the tree, as DSA queries',
      name: 'linkSummaryDql',
      desc: '',
      args: [],
    );
  }

  /// `MQTT (UNS)`
  String get linkTitleUplinkMqtt {
    return Intl.message(
      'MQTT (UNS)',
      name: 'linkTitleUplinkMqtt',
      desc: '',
      args: [],
    );
  }

  /// `Live values to an MQTT broker as a Unified Namespace`
  String get linkSummaryUplinkMqtt {
    return Intl.message(
      'Live values to an MQTT broker as a Unified Namespace',
      name: 'linkSummaryUplinkMqtt',
      desc: '',
      args: [],
    );
  }

  /// `Sparkplug B`
  String get linkTitleUplinkSparkplug {
    return Intl.message(
      'Sparkplug B',
      name: 'linkTitleUplinkSparkplug',
      desc: '',
      args: [],
    );
  }

  /// `Live values to a Sparkplug B host: births, data and rebirth`
  String get linkSummaryUplinkSparkplug {
    return Intl.message(
      'Live values to a Sparkplug B host: births, data and rebirth',
      name: 'linkSummaryUplinkSparkplug',
      desc: '',
      args: [],
    );
  }

  /// `ThingsBoard`
  String get linkTitleUplinkThingsboard {
    return Intl.message(
      'ThingsBoard',
      name: 'linkTitleUplinkThingsboard',
      desc: '',
      args: [],
    );
  }

  /// `Live values to ThingsBoard through its gateway API`
  String get linkSummaryUplinkThingsboard {
    return Intl.message(
      'Live values to ThingsBoard through its gateway API',
      name: 'linkSummaryUplinkThingsboard',
      desc: '',
      args: [],
    );
  }

  /// `Azure IoT Hub`
  String get linkTitleUplinkAzure {
    return Intl.message(
      'Azure IoT Hub',
      name: 'linkTitleUplinkAzure',
      desc: '',
      args: [],
    );
  }

  /// `Live values to Azure IoT Hub as a device`
  String get linkSummaryUplinkAzure {
    return Intl.message(
      'Live values to Azure IoT Hub as a device',
      name: 'linkSummaryUplinkAzure',
      desc: '',
      args: [],
    );
  }

  /// `AWS IoT Core`
  String get linkTitleUplinkAws {
    return Intl.message(
      'AWS IoT Core',
      name: 'linkTitleUplinkAws',
      desc: '',
      args: [],
    );
  }

  /// `Live values to AWS IoT Core over HTTPS`
  String get linkSummaryUplinkAws {
    return Intl.message(
      'Live values to AWS IoT Core over HTTPS',
      name: 'linkSummaryUplinkAws',
      desc: '',
      args: [],
    );
  }

  /// `Home Assistant`
  String get linkTitleUplinkHomeassistant {
    return Intl.message(
      'Home Assistant',
      name: 'linkTitleUplinkHomeassistant',
      desc: '',
      args: [],
    );
  }

  /// `Live values to Home Assistant; commands back if asked`
  String get linkSummaryUplinkHomeassistant {
    return Intl.message(
      'Live values to Home Assistant; commands back if asked',
      name: 'linkSummaryUplinkHomeassistant',
      desc: '',
      args: [],
    );
  }

  /// `Equipment`
  String get linkCategoryEquipment {
    return Intl.message(
      'Equipment',
      name: 'linkCategoryEquipment',
      desc: '',
      args: [],
    );
  }

  /// `Platforms`
  String get linkCategoryPlatforms {
    return Intl.message(
      'Platforms',
      name: 'linkCategoryPlatforms',
      desc: '',
      args: [],
    );
  }

  /// `Apps`
  String get linkCategoryApps {
    return Intl.message('Apps', name: 'linkCategoryApps', desc: '', args: []);
  }

  /// `File stores`
  String get linkCategoryFileStores {
    return Intl.message(
      'File stores',
      name: 'linkCategoryFileStores',
      desc: '',
      args: [],
    );
  }

  /// `History sync`
  String get linkCategoryHistorySync {
    return Intl.message(
      'History sync',
      name: 'linkCategoryHistorySync',
      desc: '',
      args: [],
    );
  }

  /// `Messaging`
  String get linkCategoryMessaging {
    return Intl.message(
      'Messaging',
      name: 'linkCategoryMessaging',
      desc: '',
      args: [],
    );
  }

  /// `Test`
  String get linkCategoryTest {
    return Intl.message('Test', name: 'linkCategoryTest', desc: '', args: []);
  }

  /// `Packages`
  String get linkCategoryPackages {
    return Intl.message(
      'Packages',
      name: 'linkCategoryPackages',
      desc: '',
      args: [],
    );
  }

  /// `Devices`
  String get linkGroupDevices {
    return Intl.message(
      'Devices',
      name: 'linkGroupDevices',
      desc: '',
      args: [],
    );
  }

  /// `Outputs`
  String get linkGroupOutputs {
    return Intl.message(
      'Outputs',
      name: 'linkGroupOutputs',
      desc: '',
      args: [],
    );
  }

  /// `Site services`
  String get linkGroupSiteServices {
    return Intl.message(
      'Site services',
      name: 'linkGroupSiteServices',
      desc: '',
      args: [],
    );
  }

  /// `two-way`
  String get linkTwoWay {
    return Intl.message('two-way', name: 'linkTwoWay', desc: '', args: []);
  }

  /// `Add output`
  String get addOutput {
    return Intl.message('Add output', name: 'addOutput', desc: '', args: []);
  }

  /// `Output`
  String get outputEyebrow {
    return Intl.message('Output', name: 'outputEyebrow', desc: '', args: []);
  }

  /// `sent {time}`
  String outputSentAt(String time) {
    return Intl.message(
      'sent $time',
      name: 'outputSentAt',
      desc: '',
      args: [time],
    );
  }

  /// `nothing sent yet`
  String get outputNothingSent {
    return Intl.message(
      'nothing sent yet',
      name: 'outputNothingSent',
      desc: '',
      args: [],
    );
  }

  /// `{count} waiting`
  String outputWaiting(int count) {
    return Intl.message(
      '$count waiting',
      name: 'outputWaiting',
      desc: '',
      args: [count],
    );
  }

  /// `Category`
  String get factCategory {
    return Intl.message('Category', name: 'factCategory', desc: '', args: []);
  }

  /// `Link`
  String get factLink {
    return Intl.message('Link', name: 'factLink', desc: '', args: []);
  }

  /// `Last sent`
  String get factLastSent {
    return Intl.message('Last sent', name: 'factLastSent', desc: '', args: []);
  }

  /// `Waiting to be sent`
  String get factBacklog {
    return Intl.message(
      'Waiting to be sent',
      name: 'factBacklog',
      desc: '',
      args: [],
    );
  }

  /// `Error`
  String get factError {
    return Intl.message('Error', name: 'factError', desc: '', args: []);
  }

  /// `output`
  String get legendOutput {
    return Intl.message('output', name: 'legendOutput', desc: '', args: []);
  }

  /// `Sends this site's data out: a platform, a database, a file store or a chat.`
  String get addOutputNote {
    return Intl.message(
      'Sends this site\'s data out: a platform, a database, a file store or a chat.',
      name: 'addOutputNote',
      desc: '',
      args: [],
    );
  }

  /// `Its settings and counters are in its own tree.`
  String get outputNote {
    return Intl.message(
      'Its settings and counters are in its own tree.',
      name: 'outputNote',
      desc: '',
      args: [],
    );
  }

  /// `Access`
  String get factAccess {
    return Intl.message('Access', name: 'factAccess', desc: '', args: []);
  }

  /// `none`
  String get outputNoAccess {
    return Intl.message('none', name: 'outputNoAccess', desc: '', args: []);
  }

  /// `{level} on {path}`
  String outputAccessOn(String level, String path) {
    return Intl.message(
      '$level on $path',
      name: 'outputAccessOn',
      desc: '',
      args: [level, path],
    );
  }

  /// `Upstreams`
  String get outputUpstreams {
    return Intl.message(
      'Upstreams',
      name: 'outputUpstreams',
      desc: '',
      args: [],
    );
  }

  /// `Upstreams · {count}`
  String outputUpstreamsCount(int count) {
    return Intl.message(
      'Upstreams · $count',
      name: 'outputUpstreamsCount',
      desc: '',
      args: [count],
    );
  }

  /// `No upstream yet. Add one to start sending.`
  String get outputNoUpstreams {
    return Intl.message(
      'No upstream yet. Add one to start sending.',
      name: 'outputNoUpstreams',
      desc: '',
      args: [],
    );
  }

  /// `One more place this link sends to.`
  String get outputAddUpstreamNote {
    return Intl.message(
      'One more place this link sends to.',
      name: 'outputAddUpstreamNote',
      desc: '',
      args: [],
    );
  }

  /// `The nodes whose values it may read. It reads nothing without a grant.`
  String get outputGrantNote {
    return Intl.message(
      'The nodes whose values it may read. It reads nothing without a grant.',
      name: 'outputGrantNote',
      desc: '',
      args: [],
    );
  }

  /// `This link reads nothing yet. Grant it Read on the nodes whose values go up.`
  String get outputReadsNothing {
    return Intl.message(
      'This link reads nothing yet. Grant it Read on the nodes whose values go up.',
      name: 'outputReadsNothing',
      desc: '',
      args: [],
    );
  }

  /// `Commands from Home Assistant also need Write on the points they may set.`
  String get outputCommandsNeedWrite {
    return Intl.message(
      'Commands from Home Assistant also need Write on the points they may set.',
      name: 'outputCommandsNeedWrite',
      desc: '',
      args: [],
    );
  }

  /// `Run “{action}” on {name}?`
  String outputRunConfirm(String action, String name) {
    return Intl.message(
      'Run “$action” on $name?',
      name: 'outputRunConfirm',
      desc: '',
      args: [action, name],
    );
  }

  /// `Done. The link said nothing more.`
  String get outputNoAnswer {
    return Intl.message(
      'Done. The link said nothing more.',
      name: 'outputNoAnswer',
      desc: '',
      args: [],
    );
  }

  /// `A node under wy/{site}/downstream, dataflows or storage. Write {site} as it is: the broker puts its own name in.`
  String grantPathAbout(String site) {
    return Intl.message(
      'A node under wy/$site/downstream, dataflows or storage. Write $site as it is: the broker puts its own name in.',
      name: 'grantPathAbout',
      desc: '',
      args: [site],
    );
  }

  /// `{name} reads nothing yet. Grant it Read on the nodes whose values go up.`
  String installReadsNothing(String name) {
    return Intl.message(
      '$name reads nothing yet. Grant it Read on the nodes whose values go up.',
      name: 'installReadsNothing',
      desc: '',
      args: [name],
    );
  }

  /// `{title} (process)`
  String catalogProcessForm(String title) {
    return Intl.message(
      '$title (process)',
      name: 'catalogProcessForm',
      desc: '',
      args: [title],
    );
  }

  /// `Edit`
  String get changeOpEdit {
    return Intl.message('Edit', name: 'changeOpEdit', desc: '', args: []);
  }

  /// `Add`
  String get changeOpAdd {
    return Intl.message('Add', name: 'changeOpAdd', desc: '', args: []);
  }

  /// `Remove`
  String get changeOpRemove {
    return Intl.message('Remove', name: 'changeOpRemove', desc: '', args: []);
  }

  /// `Input`
  String get fieldWordInput {
    return Intl.message('Input', name: 'fieldWordInput', desc: '', args: []);
  }

  /// `Output`
  String get fieldWordOutput {
    return Intl.message('Output', name: 'fieldWordOutput', desc: '', args: []);
  }

  /// `Trigger`
  String get fieldWordTrigger {
    return Intl.message(
      'Trigger',
      name: 'fieldWordTrigger',
      desc: '',
      args: [],
    );
  }

  /// `Input out of range`
  String get fieldWordInputOutOfRange {
    return Intl.message(
      'Input out of range',
      name: 'fieldWordInputOutOfRange',
      desc: '',
      args: [],
    );
  }

  /// `Factor`
  String get fieldWordFactor {
    return Intl.message('Factor', name: 'fieldWordFactor', desc: '', args: []);
  }

  /// `Offset`
  String get fieldWordOffset {
    return Intl.message('Offset', name: 'fieldWordOffset', desc: '', args: []);
  }

  /// `Absolute change`
  String get fieldWordAbsoluteChange {
    return Intl.message(
      'Absolute change',
      name: 'fieldWordAbsoluteChange',
      desc: '',
      args: [],
    );
  }

  /// `Percent change`
  String get fieldWordPercentChange {
    return Intl.message(
      'Percent change',
      name: 'fieldWordPercentChange',
      desc: '',
      args: [],
    );
  }

  /// `Function`
  String get fieldWordFunction {
    return Intl.message(
      'Function',
      name: 'fieldWordFunction',
      desc: '',
      args: [],
    );
  }

  /// `Operation`
  String get fieldWordOperation {
    return Intl.message(
      'Operation',
      name: 'fieldWordOperation',
      desc: '',
      args: [],
    );
  }

  /// `Expression`
  String get fieldWordExpression {
    return Intl.message(
      'Expression',
      name: 'fieldWordExpression',
      desc: '',
      args: [],
    );
  }

  /// `Message`
  String get fieldWordMessage {
    return Intl.message(
      'Message',
      name: 'fieldWordMessage',
      desc: '',
      args: [],
    );
  }

  /// `Delay (ms)`
  String get fieldWordDelayMs {
    return Intl.message(
      'Delay (ms)',
      name: 'fieldWordDelayMs',
      desc: '',
      args: [],
    );
  }

  /// `Point`
  String get fieldWordPoint {
    return Intl.message('Point', name: 'fieldWordPoint', desc: '', args: []);
  }

  /// `Value name`
  String get fieldWordValueName {
    return Intl.message(
      'Value name',
      name: 'fieldWordValueName',
      desc: '',
      args: [],
    );
  }

  /// `Meta`
  String get fieldWordMeta {
    return Intl.message('Meta', name: 'fieldWordMeta', desc: '', args: []);
  }

  /// `Allow bad quality`
  String get fieldWordAllowBadQuality {
    return Intl.message(
      'Allow bad quality',
      name: 'fieldWordAllowBadQuality',
      desc: '',
      args: [],
    );
  }

  /// `Max samples`
  String get fieldWordMaxSamples {
    return Intl.message(
      'Max samples',
      name: 'fieldWordMaxSamples',
      desc: '',
      args: [],
    );
  }

  /// `Memory (MB)`
  String get fieldWordMemoryMb {
    return Intl.message(
      'Memory (MB)',
      name: 'fieldWordMemoryMb',
      desc: '',
      args: [],
    );
  }

  /// `Every`
  String get fieldWordEvery {
    return Intl.message('Every', name: 'fieldWordEvery', desc: '', args: []);
  }

  /// `Auto run`
  String get fieldWordAutoRun {
    return Intl.message(
      'Auto run',
      name: 'fieldWordAutoRun',
      desc: '',
      args: [],
    );
  }

  /// `Run on start`
  String get fieldWordRunOnStart {
    return Intl.message(
      'Run on start',
      name: 'fieldWordRunOnStart',
      desc: '',
      args: [],
    );
  }

  /// `Scope`
  String get fieldWordScope {
    return Intl.message('Scope', name: 'fieldWordScope', desc: '', args: []);
  }

  /// `Reset mode`
  String get fieldWordResetMode {
    return Intl.message(
      'Reset mode',
      name: 'fieldWordResetMode',
      desc: '',
      args: [],
    );
  }

  /// `Node`
  String get fieldWordNode {
    return Intl.message('Node', name: 'fieldWordNode', desc: '', args: []);
  }

  /// `Write on`
  String get fieldWordWriteOn {
    return Intl.message(
      'Write on',
      name: 'fieldWordWriteOn',
      desc: '',
      args: [],
    );
  }

  /// `Run on`
  String get fieldWordRunOn {
    return Intl.message('Run on', name: 'fieldWordRunOn', desc: '', args: []);
  }

  /// `Interval (s)`
  String get fieldWordIntervalS {
    return Intl.message(
      'Interval (s)',
      name: 'fieldWordIntervalS',
      desc: '',
      args: [],
    );
  }

  /// `Period (ms)`
  String get fieldWordPeriodMs {
    return Intl.message(
      'Period (ms)',
      name: 'fieldWordPeriodMs',
      desc: '',
      args: [],
    );
  }

  /// `Quiet time (ms)`
  String get fieldWordQuietTimeMs {
    return Intl.message(
      'Quiet time (ms)',
      name: 'fieldWordQuietTimeMs',
      desc: '',
      args: [],
    );
  }

  /// `Delimiter`
  String get fieldWordDelimiter {
    return Intl.message(
      'Delimiter',
      name: 'fieldWordDelimiter',
      desc: '',
      args: [],
    );
  }

  /// `Alive`
  String get fieldWordAlive {
    return Intl.message('Alive', name: 'fieldWordAlive', desc: '', args: []);
  }

  /// `Result`
  String get fieldWordResult {
    return Intl.message('Result', name: 'fieldWordResult', desc: '', args: []);
  }

  /// `Average`
  String get fieldWordAverage {
    return Intl.message(
      'Average',
      name: 'fieldWordAverage',
      desc: '',
      args: [],
    );
  }

  /// `Count`
  String get fieldWordCount {
    return Intl.message('Count', name: 'fieldWordCount', desc: '', args: []);
  }

  /// `Value`
  String get fieldWordValue {
    return Intl.message('Value', name: 'fieldWordValue', desc: '', args: []);
  }

  /// `Run when`
  String get fieldWordRunWhen {
    return Intl.message(
      'Run when',
      name: 'fieldWordRunWhen',
      desc: '',
      args: [],
    );
  }

  /// `Case`
  String get fieldWordCaseOf {
    return Intl.message('Case', name: 'fieldWordCaseOf', desc: '', args: []);
  }

  /// `Then`
  String get fieldWordThen {
    return Intl.message('Then', name: 'fieldWordThen', desc: '', args: []);
  }

  /// `{word} {n}`
  String fieldNumbered(String word, int n) {
    return Intl.message(
      '$word $n',
      name: 'fieldNumbered',
      desc: '',
      args: [word, n],
    );
  }

  /// `k × in + b`
  String get formLinear {
    return Intl.message('k × in + b', name: 'formLinear', desc: '', args: []);
  }

  /// `Range`
  String get formRange {
    return Intl.message('Range', name: 'formRange', desc: '', args: []);
  }

  /// `name the flow`
  String get problemUnnamed {
    return Intl.message(
      'name the flow',
      name: 'problemUnnamed',
      desc: '',
      args: [],
    );
  }

  /// `invalid`
  String get problemInvalid {
    return Intl.message('invalid', name: 'problemInvalid', desc: '', args: []);
  }

  /// `The broker answered in a form this Studio does not read, so nothing was changed here. The field is in the log.`
  String get errUnreadableAnswer {
    return Intl.message(
      'The broker answered in a form this Studio does not read, so nothing was changed here. The field is in the log.',
      name: 'errUnreadableAnswer',
      desc: '',
      args: [],
    );
  }

  /// `Writing the file`
  String get bakStepWriting {
    return Intl.message(
      'Writing the file',
      name: 'bakStepWriting',
      desc: '',
      args: [],
    );
  }

  /// `new`
  String get rstLinkNew {
    return Intl.message('new', name: 'rstLinkNew', desc: '', args: []);
  }

  /// `exists here`
  String get rstLinkExists {
    return Intl.message(
      'exists here',
      name: 'rstLinkExists',
      desc: '',
      args: [],
    );
  }

  /// `state not read`
  String get flowStateUnread {
    return Intl.message(
      'state not read',
      name: 'flowStateUnread',
      desc: '',
      args: [],
    );
  }

  /// `The broker answered these entries in a form this Studio does not read, so they are not shown. The rest is. The fields are in the log.`
  String get errUnreadableRows {
    return Intl.message(
      'The broker answered these entries in a form this Studio does not read, so they are not shown. The rest is. The fields are in the log.',
      name: 'errUnreadableRows',
      desc: '',
      args: [],
    );
  }

  /// `None`
  String get logTypeNone {
    return Intl.message('None', name: 'logTypeNone', desc: '', args: []);
  }

  /// `Interval`
  String get logTypeInterval {
    return Intl.message(
      'Interval',
      name: 'logTypeInterval',
      desc: '',
      args: [],
    );
  }

  /// `All Data`
  String get logTypeAllData {
    return Intl.message('All Data', name: 'logTypeAllData', desc: '', args: []);
  }

  /// `Point Change`
  String get logTypePointChange {
    return Intl.message(
      'Point Change',
      name: 'logTypePointChange',
      desc: '',
      args: [],
    );
  }

  /// `{file} is not JSON`
  String chkNotJson(String file) {
    return Intl.message(
      '$file is not JSON',
      name: 'chkNotJson',
      desc: '',
      args: [file],
    );
  }

  /// `{file} is not a JSON object`
  String chkNotObject(String file) {
    return Intl.message(
      '$file is not a JSON object',
      name: 'chkNotObject',
      desc: '',
      args: [file],
    );
  }

  /// `{field} is missing`
  String chkMissing(String field) {
    return Intl.message(
      '$field is missing',
      name: 'chkMissing',
      desc: '',
      args: [field],
    );
  }

  /// `{field} is not of the form it has in a manifest`
  String chkWrongForm(String field) {
    return Intl.message(
      '$field is not of the form it has in a manifest',
      name: 'chkWrongForm',
      desc: '',
      args: [field],
    );
  }

  /// `{field}: {found} is a name this Studio does not know`
  String chkUnknownName(String field, String found) {
    return Intl.message(
      '$field: $found is a name this Studio does not know',
      name: 'chkUnknownName',
      desc: '',
      args: [field, found],
    );
  }

  /// `{id} · {mode} · {driver} · from {site} (wyrmd {broker}, {created})`
  String chkLinkFrom(
    String id,
    String mode,
    String driver,
    String site,
    String broker,
    String created,
  ) {
    return Intl.message(
      '$id · $mode · $driver · from $site (wyrmd $broker, $created)',
      name: 'chkLinkFrom',
      desc: '',
      args: [id, mode, driver, site, broker, created],
    );
  }

  /// `{name} (a way this Studio does not know)`
  String logTypeOther(String name) {
    return Intl.message(
      '$name (a way this Studio does not know)',
      name: 'logTypeOther',
      desc: '',
      args: [name],
    );
  }

  /// `The broker described its backups in a form this Studio does not read, so none is offered here. The field is in the log; see Problems.`
  String get bakNotRead {
    return Intl.message(
      'The broker described its backups in a form this Studio does not read, so none is offered here. The field is in the log; see Problems.',
      name: 'bakNotRead',
      desc: '',
      args: [],
    );
  }

  /// `not read: in a form this Studio does not know`
  String get bakRowNotRead {
    return Intl.message(
      'not read: in a form this Studio does not know',
      name: 'bakRowNotRead',
      desc: '',
      args: [],
    );
  }

  /// `not read by this Studio`
  String get waitNotRead {
    return Intl.message(
      'not read by this Studio',
      name: 'waitNotRead',
      desc: '',
      args: [],
    );
  }

  /// `not read`
  String get whyNotRead {
    return Intl.message('not read', name: 'whyNotRead', desc: '', args: []);
  }

  /// `Answered in a form this Studio does not read; decide on the broker. See Problems.`
  String get waitNotReadNote {
    return Intl.message(
      'Answered in a form this Studio does not read; decide on the broker. See Problems.',
      name: 'waitNotReadNote',
      desc: '',
      args: [],
    );
  }

  /// `This file is not in a form Studio reads, so nothing was sent. The field at fault is in the log.`
  String get errFileNotRead {
    return Intl.message(
      'This file is not in a form Studio reads, so nothing was sent. The field at fault is in the log.',
      name: 'errFileNotRead',
      desc: '',
      args: [],
    );
  }

  /// `Size`
  String get chkSize {
    return Intl.message('Size', name: 'chkSize', desc: '', args: []);
  }

  /// `Archive`
  String get chkArchive {
    return Intl.message('Archive', name: 'chkArchive', desc: '', args: []);
  }

  /// `Size and files`
  String get chkSizeAndFiles {
    return Intl.message(
      'Size and files',
      name: 'chkSizeAndFiles',
      desc: '',
      args: [],
    );
  }

  /// `Paths`
  String get chkPaths {
    return Intl.message('Paths', name: 'chkPaths', desc: '', args: []);
  }

  /// `Manifest`
  String get chkManifest {
    return Intl.message('Manifest', name: 'chkManifest', desc: '', args: []);
  }

  /// `Protocol`
  String get chkProtocol {
    return Intl.message('Protocol', name: 'chkProtocol', desc: '', args: []);
  }

  /// `Name and version`
  String get chkNameVersion {
    return Intl.message(
      'Name and version',
      name: 'chkNameVersion',
      desc: '',
      args: [],
    );
  }

  /// `Binaries`
  String get chkBinaries {
    return Intl.message('Binaries', name: 'chkBinaries', desc: '', args: []);
  }

  /// `This host`
  String get chkThisHost {
    return Intl.message('This host', name: 'chkThisHost', desc: '', args: []);
  }

  /// `Component`
  String get chkComponent {
    return Intl.message('Component', name: 'chkComponent', desc: '', args: []);
  }

  /// `World`
  String get chkWorld {
    return Intl.message('World', name: 'chkWorld', desc: '', args: []);
  }

  /// `Rights asked`
  String get chkRightsAsked {
    return Intl.message(
      'Rights asked',
      name: 'chkRightsAsked',
      desc: '',
      args: [],
    );
  }

  /// `Kind`
  String get chkKind {
    return Intl.message('Kind', name: 'chkKind', desc: '', args: []);
  }

  /// `Link`
  String get chkLink {
    return Intl.message('Link', name: 'chkLink', desc: '', args: []);
  }

  /// `Package`
  String get chkPackage {
    return Intl.message('Package', name: 'chkPackage', desc: '', args: []);
  }

  /// `Secrets`
  String get chkSecrets {
    return Intl.message('Secrets', name: 'chkSecrets', desc: '', args: []);
  }

  /// `Sections`
  String get chkSections {
    return Intl.message('Sections', name: 'chkSections', desc: '', args: []);
  }

  /// `Definition, grants, package files`
  String get chkLinkParts {
    return Intl.message(
      'Definition, grants, package files',
      name: 'chkLinkParts',
      desc: '',
      args: [],
    );
  }

  /// `Archive, manifest, link`
  String get chkBackupParts {
    return Intl.message(
      'Archive, manifest, link',
      name: 'chkBackupParts',
      desc: '',
      args: [],
    );
  }

  /// `Download`
  String get chkDownload {
    return Intl.message('Download', name: 'chkDownload', desc: '', args: []);
  }

  /// `Archive, manifest, binaries`
  String get chkRemoteParts {
    return Intl.message(
      'Archive, manifest, binaries',
      name: 'chkRemoteParts',
      desc: '',
      args: [],
    );
  }

  /// `(none)`
  String get chkNone {
    return Intl.message('(none)', name: 'chkNone', desc: '', args: []);
  }

  /// `{mib} MiB zipped; at most {limit} MiB`
  String chkTooLargeZipped(int mib, int limit) {
    return Intl.message(
      '$mib MiB zipped; at most $limit MiB',
      name: 'chkTooLargeZipped',
      desc: '',
      args: [mib, limit],
    );
  }

  /// `{mib} MiB; at most {limit} MiB`
  String chkTooLarge(int mib, int limit) {
    return Intl.message(
      '$mib MiB; at most $limit MiB',
      name: 'chkTooLarge',
      desc: '',
      args: [mib, limit],
    );
  }

  /// `not a zip`
  String get chkNotZip {
    return Intl.message('not a zip', name: 'chkNotZip', desc: '', args: []);
  }

  /// `{files} files, {mib} MiB unpacked; at most {maxFiles} and {maxMib} MiB`
  String chkTooManyFiles(int files, int mib, int maxFiles, int maxMib) {
    return Intl.message(
      '$files files, $mib MiB unpacked; at most $maxFiles and $maxMib MiB',
      name: 'chkTooManyFiles',
      desc: '',
      args: [files, mib, maxFiles, maxMib],
    );
  }

  /// `{kib} KiB, {files} files`
  String chkKibAndFiles(int kib, int files) {
    return Intl.message(
      '$kib KiB, $files files',
      name: 'chkKibAndFiles',
      desc: '',
      args: [kib, files],
    );
  }

  /// `{kib} KiB`
  String chkKib(int kib) {
    return Intl.message('$kib KiB', name: 'chkKib', desc: '', args: [kib]);
  }

  /// `{n} entries`
  String chkEntries(int n) {
    return Intl.message('$n entries', name: 'chkEntries', desc: '', args: [n]);
  }

  /// `not relative: {path}`
  String chkPathNotRelative(String path) {
    return Intl.message(
      'not relative: $path',
      name: 'chkPathNotRelative',
      desc: '',
      args: [path],
    );
  }

  /// `symbolic link: {name}`
  String chkSymbolicLink(String name) {
    return Intl.message(
      'symbolic link: $name',
      name: 'chkSymbolicLink',
      desc: '',
      args: [name],
    );
  }

  /// `relative, no links`
  String get chkPathsOk {
    return Intl.message(
      'relative, no links',
      name: 'chkPathsOk',
      desc: '',
      args: [],
    );
  }

  /// `no {file} at the root of the archive`
  String chkNoManifest(String file) {
    return Intl.message(
      'no $file at the root of the archive',
      name: 'chkNoManifest',
      desc: '',
      args: [file],
    );
  }

  /// `unknown fields: {fields}`
  String chkUnknownFields(String fields) {
    return Intl.message(
      'unknown fields: $fields',
      name: 'chkUnknownFields',
      desc: '',
      args: [fields],
    );
  }

  /// `missing or wrong: {fields}`
  String chkMissingFields(String fields) {
    return Intl.message(
      'missing or wrong: $fields',
      name: 'chkMissingFields',
      desc: '',
      args: [fields],
    );
  }

  /// `wyrm_link {n}`
  String chkProtocolOk(int n) {
    return Intl.message(
      'wyrm_link $n',
      name: 'chkProtocolOk',
      desc: '',
      args: [n],
    );
  }

  /// `wyrm_link {found}; the brokers speak {speak}`
  String chkProtocolOther(String found, int speak) {
    return Intl.message(
      'wyrm_link $found; the brokers speak $speak',
      name: 'chkProtocolOther',
      desc: '',
      args: [found, speak],
    );
  }

  /// `{name} {version}: name a key segment, version 1–32 of A–Z a–z 0–9 . _ - +`
  String chkNameVersionBad(String name, String version) {
    return Intl.message(
      '$name $version: name a key segment, version 1–32 of A–Z a–z 0–9 . _ - +',
      name: 'chkNameVersionBad',
      desc: '',
      args: [name, version],
    );
  }

  /// `entry file missing for {hosts}`
  String chkEntryMissing(String hosts) {
    return Intl.message(
      'entry file missing for $hosts',
      name: 'chkEntryMissing',
      desc: '',
      args: [hosts],
    );
  }

  /// `a process package needs entries per host`
  String get chkNeedsEntries {
    return Intl.message(
      'a process package needs entries per host',
      name: 'chkNeedsEntries',
      desc: '',
      args: [],
    );
  }

  /// `no entry for {host}`
  String chkNoEntryFor(String host) {
    return Intl.message(
      'no entry for $host',
      name: 'chkNoEntryFor',
      desc: '',
      args: [host],
    );
  }

  /// `entry {entry} not in the zip`
  String chkComponentMissing(String entry) {
    return Intl.message(
      'entry $entry not in the zip',
      name: 'chkComponentMissing',
      desc: '',
      args: [entry],
    );
  }

  /// `WebAssembly`
  String get chkWasm {
    return Intl.message('WebAssembly', name: 'chkWasm', desc: '', args: []);
  }

  /// `not WebAssembly`
  String get chkNotWasm {
    return Intl.message(
      'not WebAssembly',
      name: 'chkNotWasm',
      desc: '',
      args: [],
    );
  }

  /// `{entry} is not WebAssembly`
  String chkNotWasmFile(String entry) {
    return Intl.message(
      '$entry is not WebAssembly',
      name: 'chkNotWasmFile',
      desc: '',
      args: [entry],
    );
  }

  /// `read from the component by the broker`
  String get chkWorldByBroker {
    return Intl.message(
      'read from the component by the broker',
      name: 'chkWorldByBroker',
      desc: '',
      args: [],
    );
  }

  /// `a backup of kind {kind}: Add a link takes a link backup (.wyrm-link); a broker backup is restored in System`
  String chkOtherKind(String kind) {
    return Intl.message(
      'a backup of kind $kind: Add a link takes a link backup (.wyrm-link); a broker backup is restored in System',
      name: 'chkOtherKind',
      desc: '',
      args: [kind],
    );
  }

  /// `{name} {version}, in the file`
  String chkPackageInFile(String name, String version) {
    return Intl.message(
      '$name $version, in the file',
      name: 'chkPackageInFile',
      desc: '',
      args: [name, version],
    );
  }

  /// `{name} {version} is not in the file: the broker must have it installed`
  String chkPackageNotInFile(String name, String version) {
    return Intl.message(
      '$name $version is not in the file: the broker must have it installed',
      name: 'chkPackageNotInFile',
      desc: '',
      args: [name, version],
    );
  }

  /// `sealed with a passphrase`
  String get chkSealedPassphrase {
    return Intl.message(
      'sealed with a passphrase',
      name: 'chkSealedPassphrase',
      desc: '',
      args: [],
    );
  }

  /// `sealed for {site}: the file opens only on a broker with the keys of that site`
  String chkSealedForSite(String site) {
    return Intl.message(
      'sealed for $site: the file opens only on a broker with the keys of that site',
      name: 'chkSealedForSite',
      desc: '',
      args: [site],
    );
  }

  /// `none in the file`
  String get chkNoSecrets {
    return Intl.message(
      'none in the file',
      name: 'chkNoSecrets',
      desc: '',
      args: [],
    );
  }

  /// `checked by the broker as a new link`
  String get chkAsNewLink {
    return Intl.message(
      'checked by the broker as a new link',
      name: 'chkAsNewLink',
      desc: '',
      args: [],
    );
  }

  /// `{mib} MiB: not read by Studio; checked by the broker after the upload. Give the link its name on the next step`
  String chkNotReadHere(int mib) {
    return Intl.message(
      '$mib MiB: not read by Studio; checked by the broker after the upload. Give the link its name on the next step',
      name: 'chkNotReadHere',
      desc: '',
      args: [mib],
    );
  }

  /// `{what} is fetched by the broker`
  String chkFetched(String what) {
    return Intl.message(
      '$what is fetched by the broker',
      name: 'chkFetched',
      desc: '',
      args: [what],
    );
  }

  /// `it is fetched by the broker`
  String get chkFetchedIt {
    return Intl.message(
      'it is fetched by the broker',
      name: 'chkFetchedIt',
      desc: '',
      args: [],
    );
  }

  /// `checked by the broker after the download`
  String get chkAfterDownload {
    return Intl.message(
      'checked by the broker after the download',
      name: 'chkAfterDownload',
      desc: '',
      args: [],
    );
  }

  /// `The broker shows no SHA-256 of this backup, so what arrives cannot be checked. Nothing was saved.`
  String get errBackupNoDigest {
    return Intl.message(
      'The broker shows no SHA-256 of this backup, so what arrives cannot be checked. Nothing was saved.',
      name: 'errBackupNoDigest',
      desc: '',
      args: [],
    );
  }

  /// `The file that arrived is not the backup: its SHA-256 is not the one the broker shows. Nothing was saved. Both are in the log.`
  String get errBackupDigestMismatch {
    return Intl.message(
      'The file that arrived is not the backup: its SHA-256 is not the one the broker shows. Nothing was saved. Both are in the log.',
      name: 'errBackupDigestMismatch',
      desc: '',
      args: [],
    );
  }

  /// `{name} waits in quarantine, not read by this Studio`
  String sysAttnNotRead(String name) {
    return Intl.message(
      '$name waits in quarantine, not read by this Studio',
      name: 'sysAttnNotRead',
      desc: '',
      args: [name],
    );
  }

  /// `{file} nests deeper than a manifest may`
  String chkTooDeep(String file) {
    return Intl.message(
      '$file nests deeper than a manifest may',
      name: 'chkTooDeep',
      desc: '',
      args: [file],
    );
  }

  /// `{file} nests deeper than a profile may`
  String chkTooDeepProfile(String file) {
    return Intl.message(
      '$file nests deeper than a profile may',
      name: 'chkTooDeepProfile',
      desc: '',
      args: [file],
    );
  }

  /// `{field} is not of the form it has in a profile`
  String chkWrongFormProfile(String field) {
    return Intl.message(
      '$field is not of the form it has in a profile',
      name: 'chkWrongFormProfile',
      desc: '',
      args: [field],
    );
  }

  /// `The file could not be checked, so the install does not go on. Bring another file.`
  String get errCheckNotRun {
    return Intl.message(
      'The file could not be checked, so the install does not go on. Bring another file.',
      name: 'errCheckNotRun',
      desc: '',
      args: [],
    );
  }

  /// `{file} is not JSON (at character {at})`
  String chkNotJsonAt(String file, int at) {
    return Intl.message(
      '$file is not JSON (at character $at)',
      name: 'chkNotJsonAt',
      desc: '',
      args: [file, at],
    );
  }

  /// `{field} is not a field this file has`
  String chkUnknownField(String field) {
    return Intl.message(
      '$field is not a field this file has',
      name: 'chkUnknownField',
      desc: '',
      args: [field],
    );
  }

  /// `{why}. Nothing was sent.`
  String errFileNotReadBecause(String why) {
    return Intl.message(
      '$why. Nothing was sent.',
      name: 'errFileNotReadBecause',
      desc: '',
      args: [why],
    );
  }

  /// `This step may not start yet, so nothing was sent. The dialog says what is missing.`
  String get errStepBlocked {
    return Intl.message(
      'This step may not start yet, so nothing was sent. The dialog says what is missing.',
      name: 'errStepBlocked',
      desc: '',
      args: [],
    );
  }

  /// `Upload and check the file first`
  String get rstNotChecked {
    return Intl.message(
      'Upload and check the file first',
      name: 'rstNotChecked',
      desc: '',
      args: [],
    );
  }

  /// `The backups of this broker could not be read, so none is offered here. The error is in Problems.`
  String get bakReadFailed {
    return Intl.message(
      'The backups of this broker could not be read, so none is offered here. The error is in Problems.',
      name: 'bakReadFailed',
      desc: '',
      args: [],
    );
  }

  /// `The backups of this broker are not read yet.`
  String get bakNotReadYet {
    return Intl.message(
      'The backups of this broker are not read yet.',
      name: 'bakNotReadYet',
      desc: '',
      args: [],
    );
  }

  /// `Read again`
  String get bakReadAgain {
    return Intl.message('Read again', name: 'bakReadAgain', desc: '', args: []);
  }

  /// `The file is still going to the broker`
  String get rstStillUploading {
    return Intl.message(
      'The file is still going to the broker',
      name: 'rstStillUploading',
      desc: '',
      args: [],
    );
  }

  /// `Clear`
  String get paramClear {
    return Intl.message('Clear', name: 'paramClear', desc: '', args: []);
  }

  /// `Undo`
  String get paramUndoClear {
    return Intl.message('Undo', name: 'paramUndoClear', desc: '', args: []);
  }

  /// `Cleared: the stored value is taken away`
  String get paramCleared {
    return Intl.message(
      'Cleared: the stored value is taken away',
      name: 'paramCleared',
      desc: '',
      args: [],
    );
  }

  /// `Add item`
  String get rowsAddItem {
    return Intl.message('Add item', name: 'rowsAddItem', desc: '', args: []);
  }

  /// `Add field`
  String get rowsAddField {
    return Intl.message('Add field', name: 'rowsAddField', desc: '', args: []);
  }

  /// `Key`
  String get rowsKey {
    return Intl.message('Key', name: 'rowsKey', desc: '', args: []);
  }

  /// `text`
  String get rowsKindText {
    return Intl.message('text', name: 'rowsKindText', desc: '', args: []);
  }

  /// `number`
  String get rowsKindNumber {
    return Intl.message('number', name: 'rowsKindNumber', desc: '', args: []);
  }

  /// `true/false`
  String get rowsKindFlag {
    return Intl.message('true/false', name: 'rowsKindFlag', desc: '', args: []);
  }

  /// `list`
  String get rowsKindList {
    return Intl.message('list', name: 'rowsKindList', desc: '', args: []);
  }

  /// `map`
  String get rowsKindMap {
    return Intl.message('map', name: 'rowsKindMap', desc: '', args: []);
  }

  /// `null`
  String get rowsKindNone {
    return Intl.message('null', name: 'rowsKindNone', desc: '', args: []);
  }

  /// `No items`
  String get rowsEmptyList {
    return Intl.message('No items', name: 'rowsEmptyList', desc: '', args: []);
  }

  /// `No fields`
  String get rowsEmptyMap {
    return Intl.message('No fields', name: 'rowsEmptyMap', desc: '', args: []);
  }

  /// `Nested too deep to edit here; kept as it is`
  String get rowsTooDeep {
    return Intl.message(
      'Nested too deep to edit here; kept as it is',
      name: 'rowsTooDeep',
      desc: '',
      args: [],
    );
  }

  /// `log in`
  String get errDeedLogIn {
    return Intl.message('log in', name: 'errDeedLogIn', desc: '', args: []);
  }

  /// `read your account`
  String get errDeedReadMe {
    return Intl.message(
      'read your account',
      name: 'errDeedReadMe',
      desc: '',
      args: [],
    );
  }

  /// `read the devices`
  String get errDeedReadDevices {
    return Intl.message(
      'read the devices',
      name: 'errDeedReadDevices',
      desc: '',
      args: [],
    );
  }

  /// `sign out everywhere`
  String get errDeedSignOut {
    return Intl.message(
      'sign out everywhere',
      name: 'errDeedSignOut',
      desc: '',
      args: [],
    );
  }

  /// `turn on unlock with this device`
  String get errDeedEnableDevice {
    return Intl.message(
      'turn on unlock with this device',
      name: 'errDeedEnableDevice',
      desc: '',
      args: [],
    );
  }

  /// `probe the address range`
  String get errDeedProbeRange {
    return Intl.message(
      'probe the address range',
      name: 'errDeedProbeRange',
      desc: '',
      args: [],
    );
  }

  /// `Name this field: a field needs a key`
  String get rowsKeyMissing {
    return Intl.message(
      'Name this field: a field needs a key',
      name: 'rowsKeyMissing',
      desc: '',
      args: [],
    );
  }

  /// `The key “{key}” is used by another field`
  String rowsKeyTwice(String key) {
    return Intl.message(
      'The key “$key” is used by another field',
      name: 'rowsKeyTwice',
      desc: '',
      args: [key],
    );
  }

  /// `Views lab`
  String get viewsLab {
    return Intl.message('Views lab', name: 'viewsLab', desc: '', args: []);
  }

  /// `GenUI prototype: a stored A2UI document drawn with live values.`
  String get viewsLabNote {
    return Intl.message(
      'GenUI prototype: a stored A2UI document drawn with live values.',
      name: 'viewsLabNote',
      desc: '',
      args: [],
    );
  }

  /// `Sample`
  String get viewsSample {
    return Intl.message('Sample', name: 'viewsSample', desc: '', args: []);
  }

  /// `Pasted`
  String get viewsPasted {
    return Intl.message('Pasted', name: 'viewsPasted', desc: '', args: []);
  }

  /// `Paste JSONL`
  String get viewsPaste {
    return Intl.message('Paste JSONL', name: 'viewsPaste', desc: '', args: []);
  }

  /// `Show`
  String get viewsShow {
    return Intl.message('Show', name: 'viewsShow', desc: '', args: []);
  }

  /// `Apply the refine turn`
  String get viewsRefine {
    return Intl.message(
      'Apply the refine turn',
      name: 'viewsRefine',
      desc: '',
      args: [],
    );
  }

  /// `Project`
  String get viewsProject {
    return Intl.message('Project', name: 'viewsProject', desc: '', args: []);
  }

  /// `Last action`
  String get viewsResult {
    return Intl.message('Last action', name: 'viewsResult', desc: '', args: []);
  }

  /// `Desktop`
  String get viewsWidthDesktop {
    return Intl.message(
      'Desktop',
      name: 'viewsWidthDesktop',
      desc: '',
      args: [],
    );
  }

  /// `Panel 10"`
  String get viewsWidthPanel {
    return Intl.message(
      'Panel 10"',
      name: 'viewsWidthPanel',
      desc: '',
      args: [],
    );
  }

  /// `Phone`
  String get viewsWidthPhone {
    return Intl.message('Phone', name: 'viewsWidthPhone', desc: '', args: []);
  }

  /// `Density`
  String get viewsDensity {
    return Intl.message('Density', name: 'viewsDensity', desc: '', args: []);
  }

  /// `By width`
  String get viewsDensityAuto {
    return Intl.message(
      'By width',
      name: 'viewsDensityAuto',
      desc: '',
      args: [],
    );
  }

  /// `Panel`
  String get viewsDensityPanel {
    return Intl.message('Panel', name: 'viewsDensityPanel', desc: '', args: []);
  }

  /// `Kiosk`
  String get viewsDensityKiosk {
    return Intl.message('Kiosk', name: 'viewsDensityKiosk', desc: '', args: []);
  }

  /// `Checks`
  String get viewsTabChecks {
    return Intl.message('Checks', name: 'viewsTabChecks', desc: '', args: []);
  }

  /// `A2UI`
  String get viewsTabMessages {
    return Intl.message('A2UI', name: 'viewsTabMessages', desc: '', args: []);
  }

  /// `Data`
  String get viewsTabData {
    return Intl.message('Data', name: 'viewsTabData', desc: '', args: []);
  }

  /// `Nothing is checked yet.`
  String get viewsNoChecks {
    return Intl.message(
      'Nothing is checked yet.',
      name: 'viewsNoChecks',
      desc: '',
      args: [],
    );
  }

  /// `Value not shown`
  String get viewsWithheld {
    return Intl.message(
      'Value not shown',
      name: 'viewsWithheld',
      desc: '',
      args: [],
    );
  }

  /// `The document draws nothing.`
  String get viewsEmpty {
    return Intl.message(
      'The document draws nothing.',
      name: 'viewsEmpty',
      desc: '',
      args: [],
    );
  }

  /// `Write this value?`
  String get viewsConfirmSetTitle {
    return Intl.message(
      'Write this value?',
      name: 'viewsConfirmSetTitle',
      desc: '',
      args: [],
    );
  }

  /// `Run this action?`
  String get viewsConfirmRunTitle {
    return Intl.message(
      'Run this action?',
      name: 'viewsConfirmRunTitle',
      desc: '',
      args: [],
    );
  }

  /// `Write {value} to {key}?`
  String viewsConfirmSet(String value, String key) {
    return Intl.message(
      'Write $value to $key?',
      name: 'viewsConfirmSet',
      desc: '',
      args: [value, key],
    );
  }

  /// `Run {action} on {key}?`
  String viewsConfirmRun(String action, String key) {
    return Intl.message(
      'Run $action on $key?',
      name: 'viewsConfirmRun',
      desc: '',
      args: [action, key],
    );
  }

  /// `Wrote {value} to {key}`
  String viewsResultWrote(String value, String key) {
    return Intl.message(
      'Wrote $value to $key',
      name: 'viewsResultWrote',
      desc: '',
      args: [value, key],
    );
  }

  /// `Ran {action} on {key}`
  String viewsResultRan(String action, String key) {
    return Intl.message(
      'Ran $action on $key',
      name: 'viewsResultRan',
      desc: '',
      args: [action, key],
    );
  }

  /// `Ran {action} on {key}: {answer}`
  String viewsResultRanAnswer(String action, String key, String answer) {
    return Intl.message(
      'Ran $action on $key: $answer',
      name: 'viewsResultRanAnswer',
      desc: '',
      args: [action, key, answer],
    );
  }

  /// `There is no page {page} to open.`
  String viewsResultNoPage(String page) {
    return Intl.message(
      'There is no page $page to open.',
      name: 'viewsResultNoPage',
      desc: '',
      args: [page],
    );
  }

  /// `Running the action…`
  String get viewsActionRunning {
    return Intl.message(
      'Running the action…',
      name: 'viewsActionRunning',
      desc: '',
      args: [],
    );
  }

  /// `Keep in focus`
  String get previewKeepInFocus {
    return Intl.message(
      'Keep in focus',
      name: 'previewKeepInFocus',
      desc: '',
      args: [],
    );
  }

  /// `Opening the views lab…`
  String get viewsOpening {
    return Intl.message(
      'Opening the views lab…',
      name: 'viewsOpening',
      desc: '',
      args: [],
    );
  }

  /// `Write`
  String get viewsWrite {
    return Intl.message('Write', name: 'viewsWrite', desc: '', args: []);
  }

  /// `Run`
  String get viewsRun {
    return Intl.message('Run', name: 'viewsRun', desc: '', args: []);
  }

  /// `Cancel`
  String get viewsCancel {
    return Intl.message('Cancel', name: 'viewsCancel', desc: '', args: []);
  }

  /// `{part} is not in the catalog`
  String viewsUnknownPart(String part) {
    return Intl.message(
      '$part is not in the catalog',
      name: 'viewsUnknownPart',
      desc: '',
      args: [part],
    );
  }

  /// `no data`
  String get viewsNoData {
    return Intl.message('no data', name: 'viewsNoData', desc: '', args: []);
  }

  /// `bad quality`
  String get viewsBadQuality {
    return Intl.message(
      'bad quality',
      name: 'viewsBadQuality',
      desc: '',
      args: [],
    );
  }

  /// `uncertain`
  String get viewsUncertain {
    return Intl.message(
      'uncertain',
      name: 'viewsUncertain',
      desc: '',
      args: [],
    );
  }

  /// `running`
  String get viewsRunning {
    return Intl.message('running', name: 'viewsRunning', desc: '', args: []);
  }

  /// `stopped`
  String get viewsStopped {
    return Intl.message('stopped', name: 'viewsStopped', desc: '', args: []);
  }

  /// `fault`
  String get viewsFault {
    return Intl.message('fault', name: 'viewsFault', desc: '', args: []);
  }

  /// `open`
  String get viewsOpen {
    return Intl.message('open', name: 'viewsOpen', desc: '', args: []);
  }

  /// `closed`
  String get viewsClosed {
    return Intl.message('closed', name: 'viewsClosed', desc: '', args: []);
  }

  /// `live`
  String get viewsLive {
    return Intl.message('live', name: 'viewsLive', desc: '', args: []);
  }

  /// `No active alarms`
  String get viewsAlarmsNone {
    return Intl.message(
      'No active alarms',
      name: 'viewsAlarmsNone',
      desc: '',
      args: [],
    );
  }

  /// `{n} active`
  String viewsAlarmsActive(int n) {
    return Intl.message(
      '$n active',
      name: 'viewsAlarmsActive',
      desc: '',
      args: [n],
    );
  }

  /// `Acknowledge`
  String get viewsAcknowledge {
    return Intl.message(
      'Acknowledge',
      name: 'viewsAcknowledge',
      desc: '',
      args: [],
    );
  }

  /// `Back`
  String get viewsBack {
    return Intl.message('Back', name: 'viewsBack', desc: '', args: []);
  }

  /// `More`
  String get viewsMore {
    return Intl.message('More', name: 'viewsMore', desc: '', args: []);
  }

  /// `Save to Studio`
  String get viewsSaveProject {
    return Intl.message(
      'Save to Studio',
      name: 'viewsSaveProject',
      desc: '',
      args: [],
    );
  }

  /// `WYRM Studio`
  String get trayTooltip {
    return Intl.message('WYRM Studio', name: 'trayTooltip', desc: '', args: []);
  }

  /// `Open WYRM Studio`
  String get trayOpenStudio {
    return Intl.message(
      'Open WYRM Studio',
      name: 'trayOpenStudio',
      desc: '',
      args: [],
    );
  }

  /// `{title} (shared)`
  String trayProjectShared(String title) {
    return Intl.message(
      '$title (shared)',
      name: 'trayProjectShared',
      desc: '',
      args: [title],
    );
  }

  /// `Views are shared on this computer`
  String get traySharingHere {
    return Intl.message(
      'Views are shared on this computer',
      name: 'traySharingHere',
      desc: '',
      args: [],
    );
  }

  /// `Views are shared on the network`
  String get traySharingNetwork {
    return Intl.message(
      'Views are shared on the network',
      name: 'traySharingNetwork',
      desc: '',
      args: [],
    );
  }

  /// `Projects`
  String get trayProjects {
    return Intl.message('Projects', name: 'trayProjects', desc: '', args: []);
  }

  /// `No projects yet`
  String get trayNoProjects {
    return Intl.message(
      'No projects yet',
      name: 'trayNoProjects',
      desc: '',
      args: [],
    );
  }

  /// `Quit WYRM Studio`
  String get trayQuit {
    return Intl.message(
      'Quit WYRM Studio',
      name: 'trayQuit',
      desc: '',
      args: [],
    );
  }

  /// `This project cannot be shown here: open it again from Studio's icon in the tray once you are logged in.`
  String get previewGone {
    return Intl.message(
      'This project cannot be shown here: open it again from Studio\'s icon in the tray once you are logged in.',
      name: 'previewGone',
      desc: '',
      args: [],
    );
  }

  /// `Views`
  String get viewsTitle {
    return Intl.message('Views', name: 'viewsTitle', desc: '', args: []);
  }

  /// `Screens you build for the people who run the plant: dashboards and mimic diagrams on live values.`
  String get viewsSubtitle {
    return Intl.message(
      'Screens you build for the people who run the plant: dashboards and mimic diagrams on live values.',
      name: 'viewsSubtitle',
      desc: '',
      args: [],
    );
  }

  /// `New view`
  String get viewsNew {
    return Intl.message('New view', name: 'viewsNew', desc: '', args: []);
  }

  /// `All`
  String get viewsFilterAll {
    return Intl.message('All', name: 'viewsFilterAll', desc: '', args: []);
  }

  /// `Published`
  String get viewsFilterPublished {
    return Intl.message(
      'Published',
      name: 'viewsFilterPublished',
      desc: '',
      args: [],
    );
  }

  /// `Drafts`
  String get viewsFilterDrafts {
    return Intl.message(
      'Drafts',
      name: 'viewsFilterDrafts',
      desc: '',
      args: [],
    );
  }

  /// `View`
  String get viewsColView {
    return Intl.message('View', name: 'viewsColView', desc: '', args: []);
  }

  /// `State`
  String get viewsColState {
    return Intl.message('State', name: 'viewsColState', desc: '', args: []);
  }

  /// `Pages`
  String get viewsColPages {
    return Intl.message('Pages', name: 'viewsColPages', desc: '', args: []);
  }

  /// `Changed`
  String get viewsColChanged {
    return Intl.message('Changed', name: 'viewsColChanged', desc: '', args: []);
  }

  /// `No views yet. New view starts one.`
  String get viewsNone {
    return Intl.message(
      'No views yet. New view starts one.',
      name: 'viewsNone',
      desc: '',
      args: [],
    );
  }

  /// `No view matches this filter.`
  String get viewsNoneFiltered {
    return Intl.message(
      'No view matches this filter.',
      name: 'viewsNoneFiltered',
      desc: '',
      args: [],
    );
  }

  /// `never published`
  String get viewsNeverPublished {
    return Intl.message(
      'never published',
      name: 'viewsNeverPublished',
      desc: '',
      args: [],
    );
  }

  /// `v{n} published`
  String viewsPublished(int n) {
    return Intl.message(
      'v$n published',
      name: 'viewsPublished',
      desc: '',
      args: [n],
    );
  }

  /// `v{n} · draft changed`
  String viewsDraftChanged(int n) {
    return Intl.message(
      'v$n · draft changed',
      name: 'viewsDraftChanged',
      desc: '',
      args: [n],
    );
  }

  /// `{n, plural, =0{no pages} one{1 page} other{{n} pages}}`
  String viewsPagesCount(int n) {
    return Intl.plural(
      n,
      zero: 'no pages',
      one: '1 page',
      other: '$n pages',
      name: 'viewsPagesCount',
      desc: '',
      args: [n],
    );
  }

  /// `View`
  String get viewsEyebrow {
    return Intl.message('View', name: 'viewsEyebrow', desc: '', args: []);
  }

  /// `Tags`
  String get viewsFactTags {
    return Intl.message('Tags', name: 'viewsFactTags', desc: '', args: []);
  }

  /// `Pages`
  String get viewsFactPages {
    return Intl.message('Pages', name: 'viewsFactPages', desc: '', args: []);
  }

  /// `Changed`
  String get viewsFactChanged {
    return Intl.message(
      'Changed',
      name: 'viewsFactChanged',
      desc: '',
      args: [],
    );
  }

  /// `Who may open`
  String get viewsFactOpens {
    return Intl.message(
      'Who may open',
      name: 'viewsFactOpens',
      desc: '',
      args: [],
    );
  }

  /// `Versions`
  String get viewsFactVersions {
    return Intl.message(
      'Versions',
      name: 'viewsFactVersions',
      desc: '',
      args: [],
    );
  }

  /// `Style guide`
  String get viewsFactStyle {
    return Intl.message(
      'Style guide',
      name: 'viewsFactStyle',
      desc: '',
      args: [],
    );
  }

  /// `everyone who logs in`
  String get viewsEveryone {
    return Intl.message(
      'everyone who logs in',
      name: 'viewsEveryone',
      desc: '',
      args: [],
    );
  }

  /// `Studio's`
  String get viewsStudioStyle {
    return Intl.message(
      'Studio\'s',
      name: 'viewsStudioStyle',
      desc: '',
      args: [],
    );
  }

  /// `{who} · {when}`
  String viewsChangedBy(String who, String when) {
    return Intl.message(
      '$who · $when',
      name: 'viewsChangedBy',
      desc: '',
      args: [who, when],
    );
  }

  /// `v{n} · {who} · {when}`
  String viewsVersionLine(int n, String who, String when) {
    return Intl.message(
      'v$n · $who · $when',
      name: 'viewsVersionLine',
      desc: '',
      args: [n, who, when],
    );
  }

  /// `Open`
  String get viewsActOpen {
    return Intl.message('Open', name: 'viewsActOpen', desc: '', args: []);
  }

  /// `In a window of its own, on live values.`
  String get viewsActOpenNote {
    return Intl.message(
      'In a window of its own, on live values.',
      name: 'viewsActOpenNote',
      desc: '',
      args: [],
    );
  }

  /// `Edit`
  String get viewsActEdit {
    return Intl.message('Edit', name: 'viewsActEdit', desc: '', args: []);
  }

  /// `Opens the draft; viewers keep the published version.`
  String get viewsActEditNote {
    return Intl.message(
      'Opens the draft; viewers keep the published version.',
      name: 'viewsActEditNote',
      desc: '',
      args: [],
    );
  }

  /// `Publish`
  String get viewsActPublish {
    return Intl.message('Publish', name: 'viewsActPublish', desc: '', args: []);
  }

  /// `The draft becomes the next version.`
  String get viewsActPublishNote {
    return Intl.message(
      'The draft becomes the next version.',
      name: 'viewsActPublishNote',
      desc: '',
      args: [],
    );
  }

  /// `The draft is the published version.`
  String get viewsActPublishNothing {
    return Intl.message(
      'The draft is the published version.',
      name: 'viewsActPublishNothing',
      desc: '',
      args: [],
    );
  }

  /// `Remove…`
  String get viewsActRemove {
    return Intl.message('Remove…', name: 'viewsActRemove', desc: '', args: []);
  }

  /// `The draft and every version leave this computer.`
  String get viewsActRemoveNote {
    return Intl.message(
      'The draft and every version leave this computer.',
      name: 'viewsActRemoveNote',
      desc: '',
      args: [],
    );
  }

  /// `Remove this view?`
  String get viewsRemoveTitle {
    return Intl.message(
      'Remove this view?',
      name: 'viewsRemoveTitle',
      desc: '',
      args: [],
    );
  }

  /// `{name} with its draft and every version is removed from this computer. This cannot be undone.`
  String viewsRemoveMessage(String name) {
    return Intl.message(
      '$name with its draft and every version is removed from this computer. This cannot be undone.',
      name: 'viewsRemoveMessage',
      desc: '',
      args: [name],
    );
  }

  /// `Views are kept in Studio on this computer. The broker holds the data they show.`
  String get viewsFooter {
    return Intl.message(
      'Views are kept in Studio on this computer. The broker holds the data they show.',
      name: 'viewsFooter',
      desc: '',
      args: [],
    );
  }

  /// `New view`
  String get viewsNewTitle {
    return Intl.message('New view', name: 'viewsNewTitle', desc: '', args: []);
  }

  /// `Name`
  String get viewsNewName {
    return Intl.message('Name', name: 'viewsNewName', desc: '', args: []);
  }

  /// `Pump station`
  String get viewsNewNameHint {
    return Intl.message(
      'Pump station',
      name: 'viewsNewNameHint',
      desc: '',
      args: [],
    );
  }

  /// `Its id will be {id}`
  String viewsNewId(String id) {
    return Intl.message(
      'Its id will be $id',
      name: 'viewsNewId',
      desc: '',
      args: [id],
    );
  }

  /// `Type a name with a letter or a digit.`
  String get viewsNewIdNone {
    return Intl.message(
      'Type a name with a letter or a digit.',
      name: 'viewsNewIdNone',
      desc: '',
      args: [],
    );
  }

  /// `Tags`
  String get viewsNewTags {
    return Intl.message('Tags', name: 'viewsNewTags', desc: '', args: []);
  }

  /// `line2, water`
  String get viewsNewTagsHint {
    return Intl.message(
      'line2, water',
      name: 'viewsNewTagsHint',
      desc: '',
      args: [],
    );
  }

  /// `Description`
  String get viewsNewDescription {
    return Intl.message(
      'Description',
      name: 'viewsNewDescription',
      desc: '',
      args: [],
    );
  }

  /// `Start from`
  String get viewsNewStart {
    return Intl.message(
      'Start from',
      name: 'viewsNewStart',
      desc: '',
      args: [],
    );
  }

  /// `Empty`
  String get viewsTemplateEmpty {
    return Intl.message(
      'Empty',
      name: 'viewsTemplateEmpty',
      desc: '',
      args: [],
    );
  }

  /// `Demo plant`
  String get viewsTemplateDemo {
    return Intl.message(
      'Demo plant',
      name: 'viewsTemplateDemo',
      desc: '',
      args: [],
    );
  }

  /// `Create`
  String get viewsCreate {
    return Intl.message('Create', name: 'viewsCreate', desc: '', args: []);
  }

  /// `v{n} withdrawn`
  String viewsWithdrawn(int n) {
    return Intl.message(
      'v$n withdrawn',
      name: 'viewsWithdrawn',
      desc: '',
      args: [n],
    );
  }

  /// `Details…`
  String get viewsActDetails {
    return Intl.message(
      'Details…',
      name: 'viewsActDetails',
      desc: '',
      args: [],
    );
  }

  /// `Name, tags, description and what the view may do.`
  String get viewsActDetailsNote {
    return Intl.message(
      'Name, tags, description and what the view may do.',
      name: 'viewsActDetailsNote',
      desc: '',
      args: [],
    );
  }

  /// `Unpublish`
  String get viewsActUnpublish {
    return Intl.message(
      'Unpublish',
      name: 'viewsActUnpublish',
      desc: '',
      args: [],
    );
  }

  /// `Viewers and kiosks stop opening it; the versions stay.`
  String get viewsActUnpublishNote {
    return Intl.message(
      'Viewers and kiosks stop opening it; the versions stay.',
      name: 'viewsActUnpublishNote',
      desc: '',
      args: [],
    );
  }

  /// `It is not published.`
  String get viewsActUnpublishNothing {
    return Intl.message(
      'It is not published.',
      name: 'viewsActUnpublishNothing',
      desc: '',
      args: [],
    );
  }

  /// `View details`
  String get viewsDetailsTitle {
    return Intl.message(
      'View details',
      name: 'viewsDetailsTitle',
      desc: '',
      args: [],
    );
  }

  /// `Save`
  String get viewsSave {
    return Intl.message('Save', name: 'viewsSave', desc: '', args: []);
  }

  /// `May set values`
  String get viewsMayWrite {
    return Intl.message(
      'May set values',
      name: 'viewsMayWrite',
      desc: '',
      args: [],
    );
  }

  /// `Off: the view only shows. On: its controls set values and run actions, each after a confirm and within the viewer's own rights.`
  String get viewsMayWriteNote {
    return Intl.message(
      'Off: the view only shows. On: its controls set values and run actions, each after a confirm and within the viewer\'s own rights.',
      name: 'viewsMayWriteNote',
      desc: '',
      args: [],
    );
  }

  /// `Sets values`
  String get viewsFactWrites {
    return Intl.message(
      'Sets values',
      name: 'viewsFactWrites',
      desc: '',
      args: [],
    );
  }

  /// `yes`
  String get viewsYes {
    return Intl.message('yes', name: 'viewsYes', desc: '', args: []);
  }

  /// `no, it only shows`
  String get viewsNo {
    return Intl.message(
      'no, it only shows',
      name: 'viewsNo',
      desc: '',
      args: [],
    );
  }

  /// `Who may open`
  String get viewsOpens {
    return Intl.message('Who may open', name: 'viewsOpens', desc: '', args: []);
  }

  /// `Company groups: OT-Engineers, Operators — empty: everyone who logs in`
  String get viewsOpensHint {
    return Intl.message(
      'Company groups: OT-Engineers, Operators — empty: everyone who logs in',
      name: 'viewsOpensHint',
      desc: '',
      args: [],
    );
  }

  /// `Only people of these company groups (and admins) open the published view; a local account opens it only when no group is named. This decides who sees the screens, not the data: each value and action still needs the viewer's own rights.`
  String get viewsOpensNote {
    return Intl.message(
      'Only people of these company groups (and admins) open the published view; a local account opens it only when no group is named. This decides who sees the screens, not the data: each value and action still needs the viewer\'s own rights.',
      name: 'viewsOpensNote',
      desc: '',
      args: [],
    );
  }

  /// `Groups Studio knows`
  String get viewsOpensKnown {
    return Intl.message(
      'Groups Studio knows',
      name: 'viewsOpensKnown',
      desc: '',
      args: [],
    );
  }

  /// `This view was limited to the roles {roles}. Views now open by company groups, so until you save it opens for admins only. Name groups here; saved with none, everyone who logs in may open it.`
  String viewsOpensLegacy(String roles) {
    return Intl.message(
      'This view was limited to the roles $roles. Views now open by company groups, so until you save it opens for admins only. Name groups here; saved with none, everyone who logs in may open it.',
      name: 'viewsOpensLegacy',
      desc: '',
      args: [roles],
    );
  }

  /// `admins only (it named the roles {roles}; pick groups in Details…)`
  String viewsAdminsOnly(String roles) {
    return Intl.message(
      'admins only (it named the roles $roles; pick groups in Details…)',
      name: 'viewsAdminsOnly',
      desc: '',
      args: [roles],
    );
  }

  /// `live · {site}`
  String viewRunLive(String site) {
    return Intl.message(
      'live · $site',
      name: 'viewRunLive',
      desc: '',
      args: [site],
    );
  }

  /// `Full screen`
  String get viewRunFullScreen {
    return Intl.message(
      'Full screen',
      name: 'viewRunFullScreen',
      desc: '',
      args: [],
    );
  }

  /// `draft`
  String get viewRunDraft {
    return Intl.message('draft', name: 'viewRunDraft', desc: '', args: []);
  }

  /// `Elements`
  String get viewEdElements {
    return Intl.message('Elements', name: 'viewEdElements', desc: '', args: []);
  }

  /// `Layers`
  String get viewEdLayers {
    return Intl.message('Layers', name: 'viewEdLayers', desc: '', args: []);
  }

  /// `Pages`
  String get viewEdPages {
    return Intl.message('Pages', name: 'viewEdPages', desc: '', args: []);
  }

  /// `Properties`
  String get viewEdProperties {
    return Intl.message(
      'Properties',
      name: 'viewEdProperties',
      desc: '',
      args: [],
    );
  }

  /// `Desktop`
  String get viewEdDesktop {
    return Intl.message('Desktop', name: 'viewEdDesktop', desc: '', args: []);
  }

  /// `Tablet`
  String get viewEdTablet {
    return Intl.message('Tablet', name: 'viewEdTablet', desc: '', args: []);
  }

  /// `Phone`
  String get viewEdPhone {
    return Intl.message('Phone', name: 'viewEdPhone', desc: '', args: []);
  }

  /// `Undo`
  String get viewEdUndo {
    return Intl.message('Undo', name: 'viewEdUndo', desc: '', args: []);
  }

  /// `Redo`
  String get viewEdRedo {
    return Intl.message('Redo', name: 'viewEdRedo', desc: '', args: []);
  }

  /// `Preview`
  String get viewEdPreview {
    return Intl.message('Preview', name: 'viewEdPreview', desc: '', args: []);
  }

  /// `Publish`
  String get viewEdPublish {
    return Intl.message('Publish', name: 'viewEdPublish', desc: '', args: []);
  }

  /// `+ Page`
  String get viewEdAddPage {
    return Intl.message('+ Page', name: 'viewEdAddPage', desc: '', args: []);
  }

  /// `New page`
  String get viewEdNewPageTitle {
    return Intl.message(
      'New page',
      name: 'viewEdNewPageTitle',
      desc: '',
      args: [],
    );
  }

  /// `A dashboard page: a grid of 12 columns.`
  String get viewEdNewPageNote {
    return Intl.message(
      'A dashboard page: a grid of 12 columns.',
      name: 'viewEdNewPageNote',
      desc: '',
      args: [],
    );
  }

  /// `Page name`
  String get viewEdPageName {
    return Intl.message(
      'Page name',
      name: 'viewEdPageName',
      desc: '',
      args: [],
    );
  }

  /// `Add`
  String get viewEdAdd {
    return Intl.message('Add', name: 'viewEdAdd', desc: '', args: []);
  }

  /// `Pick an element on the page, or add one from Elements.`
  String get viewEdNothingPicked {
    return Intl.message(
      'Pick an element on the page, or add one from Elements.',
      name: 'viewEdNothingPicked',
      desc: '',
      args: [],
    );
  }

  /// `Place on the grid`
  String get viewEdPlace {
    return Intl.message(
      'Place on the grid',
      name: 'viewEdPlace',
      desc: '',
      args: [],
    );
  }

  /// `Width`
  String get viewEdWidth {
    return Intl.message('Width', name: 'viewEdWidth', desc: '', args: []);
  }

  /// `Height`
  String get viewEdHeight {
    return Intl.message('Height', name: 'viewEdHeight', desc: '', args: []);
  }

  /// `{n} col`
  String viewEdCols(int n) {
    return Intl.message('$n col', name: 'viewEdCols', desc: '', args: [n]);
  }

  /// `{n, plural, one{1 row} other{{n} rows}}`
  String viewEdRows(int n) {
    return Intl.plural(
      n,
      one: '1 row',
      other: '$n rows',
      name: 'viewEdRows',
      desc: '',
      args: [n],
    );
  }

  /// `auto`
  String get viewEdAuto {
    return Intl.message('auto', name: 'viewEdAuto', desc: '', args: []);
  }

  /// `Earlier`
  String get viewEdEarlier {
    return Intl.message('Earlier', name: 'viewEdEarlier', desc: '', args: []);
  }

  /// `Later`
  String get viewEdLater {
    return Intl.message('Later', name: 'viewEdLater', desc: '', args: []);
  }

  /// `Remove element`
  String get viewEdRemove {
    return Intl.message(
      'Remove element',
      name: 'viewEdRemove',
      desc: '',
      args: [],
    );
  }

  /// `A key (wy/…) binds a value to live data; anything else is the value itself.`
  String get viewEdBindHint {
    return Intl.message(
      'A key (wy/…) binds a value to live data; anything else is the value itself.',
      name: 'viewEdBindHint',
      desc: '',
      args: [],
    );
  }

  /// `This page's document does not read as a page. Open it in the views lab.`
  String get viewEdNoDraft {
    return Intl.message(
      'This page\'s document does not read as a page. Open it in the views lab.',
      name: 'viewEdNoDraft',
      desc: '',
      args: [],
    );
  }

  /// `Show`
  String get viewEdGroupShow {
    return Intl.message('Show', name: 'viewEdGroupShow', desc: '', args: []);
  }

  /// `Control`
  String get viewEdGroupControl {
    return Intl.message(
      'Control',
      name: 'viewEdGroupControl',
      desc: '',
      args: [],
    );
  }

  /// `Layout`
  String get viewEdGroupLayout {
    return Intl.message(
      'Layout',
      name: 'viewEdGroupLayout',
      desc: '',
      args: [],
    );
  }

  /// `A new element goes into the picked container, or onto the page.`
  String get viewEdElementsNote {
    return Intl.message(
      'A new element goes into the picked container, or onto the page.',
      name: 'viewEdElementsNote',
      desc: '',
      args: [],
    );
  }

  /// `Order here is the drawing order.`
  String get viewEdLayersNote {
    return Intl.message(
      'Order here is the drawing order.',
      name: 'viewEdLayersNote',
      desc: '',
      args: [],
    );
  }

  /// `Order`
  String get viewEdOrder {
    return Intl.message('Order', name: 'viewEdOrder', desc: '', args: []);
  }

  /// `A number or text with its unit`
  String get viewPartTipValue {
    return Intl.message(
      'A number or text with its unit',
      name: 'viewPartTipValue',
      desc: '',
      args: [],
    );
  }

  /// `On/off or a state by colour`
  String get viewPartTipLamp {
    return Intl.message(
      'On/off or a state by colour',
      name: 'viewPartTipLamp',
      desc: '',
      args: [],
    );
  }

  /// `Live and history lines`
  String get viewPartTipTrend {
    return Intl.message(
      'Live and history lines',
      name: 'viewPartTipTrend',
      desc: '',
      args: [],
    );
  }

  /// `A pump, a valve, a motor, a fan or a tank: running, fault, level`
  String get viewPartTipSymbol {
    return Intl.message(
      'A pump, a valve, a motor, a fan or a tank: running, fault, level',
      name: 'viewPartTipSymbol',
      desc: '',
      args: [],
    );
  }

  /// `The alarm list of the alarm link`
  String get viewPartTipAlarmList {
    return Intl.message(
      'The alarm list of the alarm link',
      name: 'viewPartTipAlarmList',
      desc: '',
      args: [],
    );
  }

  /// `Runs an action, sets a value or opens a page`
  String get viewPartTipButton {
    return Intl.message(
      'Runs an action, sets a value or opens a page',
      name: 'viewPartTipButton',
      desc: '',
      args: [],
    );
  }

  /// `Writes true or false`
  String get viewPartTipSwitch {
    return Intl.message(
      'Writes true or false',
      name: 'viewPartTipSwitch',
      desc: '',
      args: [],
    );
  }

  /// `Writes a number in a range`
  String get viewPartTipSlider {
    return Intl.message(
      'Writes a number in a range',
      name: 'viewPartTipSlider',
      desc: '',
      args: [],
    );
  }

  /// `A container with a title`
  String get viewPartTipCard {
    return Intl.message(
      'A container with a title',
      name: 'viewPartTipCard',
      desc: '',
      args: [],
    );
  }

  /// `A heading or a note`
  String get viewPartTipText {
    return Intl.message(
      'A heading or a note',
      name: 'viewPartTipText',
      desc: '',
      args: [],
    );
  }

  /// `Its parts side by side`
  String get viewPartTipRow {
    return Intl.message(
      'Its parts side by side',
      name: 'viewPartTipRow',
      desc: '',
      args: [],
    );
  }

  /// `Its parts one under another`
  String get viewPartTipColumn {
    return Intl.message(
      'Its parts one under another',
      name: 'viewPartTipColumn',
      desc: '',
      args: [],
    );
  }

  /// `A grid of 12 columns`
  String get viewPartTipGrid {
    return Intl.message(
      'A grid of 12 columns',
      name: 'viewPartTipGrid',
      desc: '',
      args: [],
    );
  }

  /// `Menu`
  String get viewEdMenu {
    return Intl.message('Menu', name: 'viewEdMenu', desc: '', args: []);
  }

  /// `+ This page`
  String get viewEdMenuAddPage {
    return Intl.message(
      '+ This page',
      name: 'viewEdMenuAddPage',
      desc: '',
      args: [],
    );
  }

  /// `+ Group`
  String get viewEdMenuAddGroup {
    return Intl.message(
      '+ Group',
      name: 'viewEdMenuAddGroup',
      desc: '',
      args: [],
    );
  }

  /// `Into the group above`
  String get viewEdMenuNest {
    return Intl.message(
      'Into the group above',
      name: 'viewEdMenuNest',
      desc: '',
      args: [],
    );
  }

  /// `Out of its group`
  String get viewEdMenuUnnest {
    return Intl.message(
      'Out of its group',
      name: 'viewEdMenuUnnest',
      desc: '',
      args: [],
    );
  }

  /// `One item per {param}`
  String viewEdMenuEach(String param) {
    return Intl.message(
      'One item per $param',
      name: 'viewEdMenuEach',
      desc: '',
      args: [param],
    );
  }

  /// `One item only`
  String get viewEdMenuEachOff {
    return Intl.message(
      'One item only',
      name: 'viewEdMenuEachOff',
      desc: '',
      args: [],
    );
  }

  /// `List its pages`
  String get viewEdMenuGroupList {
    return Intl.message(
      'List its pages',
      name: 'viewEdMenuGroupList',
      desc: '',
      args: [],
    );
  }

  /// `The project's menu: pages, groups of pages, or one item per child of a node. A page not in the menu is still opened by a button or a card.`
  String get viewEdMenuNote {
    return Intl.message(
      'The project\'s menu: pages, groups of pages, or one item per child of a node. A page not in the menu is still opened by a button or a card.',
      name: 'viewEdMenuNote',
      desc: '',
      args: [],
    );
  }

  /// `group`
  String get viewEdMenuGroup {
    return Intl.message('group', name: 'viewEdMenuGroup', desc: '', args: []);
  }

  /// `one per {param}`
  String viewEdMenuPerChild(String param) {
    return Intl.message(
      'one per $param',
      name: 'viewEdMenuPerChild',
      desc: '',
      args: [param],
    );
  }

  /// `The menu is empty.`
  String get viewEdMenuEmpty {
    return Intl.message(
      'The menu is empty.',
      name: 'viewEdMenuEmpty',
      desc: '',
      args: [],
    );
  }

  /// `New group`
  String get viewEdNewGroupTitle {
    return Intl.message(
      'New group',
      name: 'viewEdNewGroupTitle',
      desc: '',
      args: [],
    );
  }

  /// `A group of the menu holds pages.`
  String get viewEdNewGroupNote {
    return Intl.message(
      'A group of the menu holds pages.',
      name: 'viewEdNewGroupNote',
      desc: '',
      args: [],
    );
  }

  /// `Group name`
  String get viewEdGroupName {
    return Intl.message(
      'Group name',
      name: 'viewEdGroupName',
      desc: '',
      args: [],
    );
  }

  /// `the first page`
  String get viewEdPageHome {
    return Intl.message(
      'the first page',
      name: 'viewEdPageHome',
      desc: '',
      args: [],
    );
  }

  /// `{n, plural, =0{no elements} one{1 element} other{{n} elements}}`
  String viewEdPageElements(int n) {
    return Intl.plural(
      n,
      zero: 'no elements',
      one: '1 element',
      other: '$n elements',
      name: 'viewEdPageElements',
      desc: '',
      args: [n],
    );
  }

  /// `grid`
  String get viewEdPageGrid {
    return Intl.message('grid', name: 'viewEdPageGrid', desc: '', args: []);
  }

  /// `free`
  String get viewEdPageFree {
    return Intl.message('free', name: 'viewEdPageFree', desc: '', args: []);
  }

  /// `{name}: a child of {node}`
  String viewEdPageParam(String name, String node) {
    return Intl.message(
      '$name: a child of $node',
      name: 'viewEdPageParam',
      desc: '',
      args: [name, node],
    );
  }

  /// `A page with a variable is one layout opened for many things: its keys are written relative to it.`
  String get viewEdPagesNote {
    return Intl.message(
      'A page with a variable is one layout opened for many things: its keys are written relative to it.',
      name: 'viewEdPagesNote',
      desc: '',
      args: [],
    );
  }

  /// `Bind {prop} of {part}`
  String bindTitle(String prop, String part) {
    return Intl.message(
      'Bind $prop of $part',
      name: 'bindTitle',
      desc: '',
      args: [prop, part],
    );
  }

  /// `Pick a value. You see what you may read.`
  String get bindNote {
    return Intl.message(
      'Pick a value. You see what you may read.',
      name: 'bindNote',
      desc: '',
      args: [],
    );
  }

  /// `Key`
  String get bindKey {
    return Intl.message('Key', name: 'bindKey', desc: '', args: []);
  }

  /// `Write it relative to the page's variable`
  String get bindRelative {
    return Intl.message(
      'Write it relative to the page\'s variable',
      name: 'bindRelative',
      desc: '',
      args: [],
    );
  }

  /// `Remove the binding`
  String get bindRemove {
    return Intl.message(
      'Remove the binding',
      name: 'bindRemove',
      desc: '',
      args: [],
    );
  }

  /// `Bind`
  String get bindDo {
    return Intl.message('Bind', name: 'bindDo', desc: '', args: []);
  }

  /// `Reading…`
  String get bindReading {
    return Intl.message('Reading…', name: 'bindReading', desc: '', args: []);
  }

  /// `Nothing below it.`
  String get bindNothing {
    return Intl.message(
      'Nothing below it.',
      name: 'bindNothing',
      desc: '',
      args: [],
    );
  }

  /// `It did not answer.`
  String get bindFailed {
    return Intl.message(
      'It did not answer.',
      name: 'bindFailed',
      desc: '',
      args: [],
    );
  }

  /// `writable`
  String get bindWritable {
    return Intl.message('writable', name: 'bindWritable', desc: '', args: []);
  }

  /// `Bind…`
  String get viewEdBind {
    return Intl.message('Bind…', name: 'viewEdBind', desc: '', args: []);
  }

  /// `On press`
  String get viewEdOnPress {
    return Intl.message('On press', name: 'viewEdOnPress', desc: '', args: []);
  }

  /// `Nothing`
  String get viewEdActNone {
    return Intl.message('Nothing', name: 'viewEdActNone', desc: '', args: []);
  }

  /// `Set a value`
  String get viewEdActSet {
    return Intl.message(
      'Set a value',
      name: 'viewEdActSet',
      desc: '',
      args: [],
    );
  }

  /// `Run an action`
  String get viewEdActInvoke {
    return Intl.message(
      'Run an action',
      name: 'viewEdActInvoke',
      desc: '',
      args: [],
    );
  }

  /// `Open a page`
  String get viewEdActOpen {
    return Intl.message(
      'Open a page',
      name: 'viewEdActOpen',
      desc: '',
      args: [],
    );
  }

  /// `Key`
  String get viewEdActKey {
    return Intl.message('Key', name: 'viewEdActKey', desc: '', args: []);
  }

  /// `Node`
  String get viewEdActNode {
    return Intl.message('Node', name: 'viewEdActNode', desc: '', args: []);
  }

  /// `Value`
  String get viewEdActValue {
    return Intl.message('Value', name: 'viewEdActValue', desc: '', args: []);
  }

  /// `Action`
  String get viewEdActAction {
    return Intl.message('Action', name: 'viewEdActAction', desc: '', args: []);
  }

  /// `Page`
  String get viewEdActPage {
    return Intl.message('Page', name: 'viewEdActPage', desc: '', args: []);
  }

  /// `Ask first`
  String get viewEdActAsk {
    return Intl.message('Ask first', name: 'viewEdActAsk', desc: '', args: []);
  }

  /// `Empty: no question. A write to a device should ask.`
  String get viewEdActAskNote {
    return Intl.message(
      'Empty: no question. A write to a device should ask.',
      name: 'viewEdActAskNote',
      desc: '',
      args: [],
    );
  }

  /// `Enabled when`
  String get viewEdActEnabled {
    return Intl.message(
      'Enabled when',
      name: 'viewEdActEnabled',
      desc: '',
      args: [],
    );
  }

  /// `equals`
  String get viewEdActEquals {
    return Intl.message('equals', name: 'viewEdActEquals', desc: '', args: []);
  }

  /// `It runs with the rights of whoever presses it, never yours. $value is the control's own new value.`
  String get viewEdActNote {
    return Intl.message(
      'It runs with the rights of whoever presses it, never yours. \$value is the control\'s own new value.',
      name: 'viewEdActNote',
      desc: '',
      args: [],
    );
  }

  /// `Rules`
  String get viewEdRules {
    return Intl.message('Rules', name: 'viewEdRules', desc: '', args: []);
  }

  /// `Show when`
  String get viewEdShowWhen {
    return Intl.message(
      'Show when',
      name: 'viewEdShowWhen',
      desc: '',
      args: [],
    );
  }

  /// `Empty: always shown. A key, then how its value is compared.`
  String get viewEdShowNote {
    return Intl.message(
      'Empty: always shown. A key, then how its value is compared.',
      name: 'viewEdShowNote',
      desc: '',
      args: [],
    );
  }

  /// `State by rule`
  String get viewEdStateRules {
    return Intl.message(
      'State by rule',
      name: 'viewEdStateRules',
      desc: '',
      args: [],
    );
  }

  /// `Rule {n}: when`
  String viewEdRuleWhen(int n) {
    return Intl.message(
      'Rule $n: when',
      name: 'viewEdRuleWhen',
      desc: '',
      args: [n],
    );
  }

  /// `+ Rule`
  String get viewEdAddRule {
    return Intl.message('+ Rule', name: 'viewEdAddRule', desc: '', args: []);
  }

  /// `The first rule that holds gives the state; with none, the part's own. A state is a role: the style guide colours it.`
  String get viewEdRulesNote {
    return Intl.message(
      'The first rule that holds gives the state; with none, the part\'s own. A state is a role: the style guide colours it.',
      name: 'viewEdRulesNote',
      desc: '',
      args: [],
    );
  }

  /// `equals`
  String get viewEdCmpEquals {
    return Intl.message('equals', name: 'viewEdCmpEquals', desc: '', args: []);
  }

  /// `is not`
  String get viewEdCmpNot {
    return Intl.message('is not', name: 'viewEdCmpNot', desc: '', args: []);
  }

  /// `is above`
  String get viewEdCmpAbove {
    return Intl.message('is above', name: 'viewEdCmpAbove', desc: '', args: []);
  }

  /// `is below`
  String get viewEdCmpBelow {
    return Intl.message('is below', name: 'viewEdCmpBelow', desc: '', args: []);
  }

  /// `Normal`
  String get viewEdStateNormal {
    return Intl.message(
      'Normal',
      name: 'viewEdStateNormal',
      desc: '',
      args: [],
    );
  }

  /// `On`
  String get viewEdStateOn {
    return Intl.message('On', name: 'viewEdStateOn', desc: '', args: []);
  }

  /// `Warning`
  String get viewEdStateWarn {
    return Intl.message('Warning', name: 'viewEdStateWarn', desc: '', args: []);
  }

  /// `Alarm`
  String get viewEdStateAlarm {
    return Intl.message('Alarm', name: 'viewEdStateAlarm', desc: '', args: []);
  }

  /// `Off`
  String get viewEdStateOff {
    return Intl.message('Off', name: 'viewEdStateOff', desc: '', args: []);
  }

  /// `Remove rule`
  String get viewEdRemoveRule {
    return Intl.message(
      'Remove rule',
      name: 'viewEdRemoveRule',
      desc: '',
      args: [],
    );
  }

  /// `+ Mimic page`
  String get viewEdAddMimic {
    return Intl.message(
      '+ Mimic page',
      name: 'viewEdAddMimic',
      desc: '',
      args: [],
    );
  }

  /// `A mimic page: a sheet of a fixed size, its parts placed freely.`
  String get viewEdNewMimicNote {
    return Intl.message(
      'A mimic page: a sheet of a fixed size, its parts placed freely.',
      name: 'viewEdNewMimicNote',
      desc: '',
      args: [],
    );
  }

  /// `Place on the canvas`
  String get viewEdPlaceCanvas {
    return Intl.message(
      'Place on the canvas',
      name: 'viewEdPlaceCanvas',
      desc: '',
      args: [],
    );
  }

  /// `X`
  String get viewEdBoxX {
    return Intl.message('X', name: 'viewEdBoxX', desc: '', args: []);
  }

  /// `Y`
  String get viewEdBoxY {
    return Intl.message('Y', name: 'viewEdBoxY', desc: '', args: []);
  }

  /// `In the sheet's own units, from its top left corner. A part later in Layers is drawn over an earlier one.`
  String get viewEdBoxNote {
    return Intl.message(
      'In the sheet\'s own units, from its top left corner. A part later in Layers is drawn over an earlier one.',
      name: 'viewEdBoxNote',
      desc: '',
      args: [],
    );
  }

  /// `A sheet of a fixed size: parts placed freely`
  String get viewPartTipCanvas {
    return Intl.message(
      'A sheet of a fixed size: parts placed freely',
      name: 'viewPartTipCanvas',
      desc: '',
      args: [],
    );
  }

  /// `no picture`
  String get viewsNoImage {
    return Intl.message('no picture', name: 'viewsNoImage', desc: '', args: []);
  }

  /// `Parts one over another, placed in percent of its area`
  String get viewPartTipStack {
    return Intl.message(
      'Parts one over another, placed in percent of its area',
      name: 'viewPartTipStack',
      desc: '',
      args: [],
    );
  }

  /// `A picture from an address, kept in a cache`
  String get viewPartTipImage {
    return Intl.message(
      'A picture from an address, kept in a cache',
      name: 'viewPartTipImage',
      desc: '',
      args: [],
    );
  }

  /// `An outline of a mimic: a vessel, a room, a zone`
  String get viewPartTipShape {
    return Intl.message(
      'An outline of a mimic: a vessel, a room, a zone',
      name: 'viewPartTipShape',
      desc: '',
      args: [],
    );
  }

  /// `A pipe of a mimic: straight or a bend, coloured while it flows`
  String get viewPartTipPipe {
    return Intl.message(
      'A pipe of a mimic: straight or a bend, coloured while it flows',
      name: 'viewPartTipPipe',
      desc: '',
      args: [],
    );
  }

  /// `In percent of the stack's area, from its top left corner. A part later in Layers is drawn over an earlier one.`
  String get viewEdBoxNotePercent {
    return Intl.message(
      'In percent of the stack\'s area, from its top left corner. A part later in Layers is drawn over an earlier one.',
      name: 'viewEdBoxNotePercent',
      desc: '',
      args: [],
    );
  }

  /// `Place in the stack`
  String get viewEdPlaceStack {
    return Intl.message(
      'Place in the stack',
      name: 'viewEdPlaceStack',
      desc: '',
      args: [],
    );
  }

  /// `{first} or {last}`
  String listOr(Object first, Object last) {
    return Intl.message(
      '$first or $last',
      name: 'listOr',
      desc: '',
      args: [first, last],
    );
  }

  /// `Continue with {label}`
  String signInContinueWith(Object label) {
    return Intl.message(
      'Continue with $label',
      name: 'signInContinueWith',
      desc: '',
      args: [label],
    );
  }

  /// `or with a password`
  String get signInOrPassword {
    return Intl.message(
      'or with a password',
      name: 'signInOrPassword',
      desc: '',
      args: [],
    );
  }

  /// `Local account`
  String get signInKindLocal {
    return Intl.message(
      'Local account',
      name: 'signInKindLocal',
      desc: '',
      args: [],
    );
  }

  /// `Local administrator`
  String get signInKindLocalAdmin {
    return Intl.message(
      'Local administrator',
      name: 'signInKindLocalAdmin',
      desc: '',
      args: [],
    );
  }

  /// `{label} user`
  String signInUserOf(Object label) {
    return Intl.message(
      '$label user',
      name: 'signInUserOf',
      desc: '',
      args: [label],
    );
  }

  /// `Local user`
  String get signInLocalUser {
    return Intl.message(
      'Local user',
      name: 'signInLocalUser',
      desc: '',
      args: [],
    );
  }

  /// `Your Windows sign-in name, with or without the domain.`
  String get signInHintDirectory {
    return Intl.message(
      'Your Windows sign-in name, with or without the domain.',
      name: 'signInHintDirectory',
      desc: '',
      args: [],
    );
  }

  /// `An account that an administrator of {site} made on this gateway.`
  String signInHintLocal(Object site) {
    return Intl.message(
      'An account that an administrator of $site made on this gateway.',
      name: 'signInHintLocal',
      desc: '',
      args: [site],
    );
  }

  /// `Only administrators of {site} have local accounts (sign-in: local admins only). Use it when the company sign-in cannot be reached.`
  String signInHintLocalAdmins(Object site) {
    return Intl.message(
      'Only administrators of $site have local accounts (sign-in: local admins only). Use it when the company sign-in cannot be reached.',
      name: 'signInHintLocalAdmins',
      desc: '',
      args: [site],
    );
  }

  /// `Local account`
  String get signInLocalLink {
    return Intl.message(
      'Local account',
      name: 'signInLocalLink',
      desc: '',
      args: [],
    );
  }

  /// `Local administrator account`
  String get signInLocalLinkAdmin {
    return Intl.message(
      'Local administrator account',
      name: 'signInLocalLinkAdmin',
      desc: '',
      args: [],
    );
  }

  /// `The {label} directory does not answer`
  String signInDirectoryDownTitle(Object label) {
    return Intl.message(
      'The $label directory does not answer',
      name: 'signInDirectoryDownTitle',
      desc: '',
      args: [label],
    );
  }

  /// `{site} could not reach the directory. Your password was not checked.`
  String signInDirectoryDown(Object site) {
    return Intl.message(
      '$site could not reach the directory. Your password was not checked.',
      name: 'signInDirectoryDown',
      desc: '',
      args: [site],
    );
  }

  /// `{site} could not reach the directory in {seconds} s. Your password was not checked.`
  String signInDirectoryDownIn(Object site, Object seconds) {
    return Intl.message(
      '$site could not reach the directory in $seconds s. Your password was not checked.',
      name: 'signInDirectoryDownIn',
      desc: '',
      args: [site, seconds],
    );
  }

  /// `Use {ways}.`
  String signInUse(Object ways) {
    return Intl.message(
      'Use $ways.',
      name: 'signInUse',
      desc: '',
      args: [ways],
    );
  }

  /// `your {label} password below`
  String signInWayPassword(Object label) {
    return Intl.message(
      'your $label password below',
      name: 'signInWayPassword',
      desc: '',
      args: [label],
    );
  }

  /// `a local account`
  String get signInWayLocal {
    return Intl.message(
      'a local account',
      name: 'signInWayLocal',
      desc: '',
      args: [],
    );
  }

  /// `a local administrator account`
  String get signInWayLocalAdmin {
    return Intl.message(
      'a local administrator account',
      name: 'signInWayLocalAdmin',
      desc: '',
      args: [],
    );
  }

  /// `{site} cannot reach {label}.`
  String signInIdpDown(Object site, Object label) {
    return Intl.message(
      '$site cannot reach $label.',
      name: 'signInIdpDown',
      desc: '',
      args: [site, label],
    );
  }

  /// `Only administrators of {site} log in with a local account here.`
  String signInLocalNotAllowed(Object site) {
    return Intl.message(
      'Only administrators of $site log in with a local account here.',
      name: 'signInLocalNotAllowed',
      desc: '',
      args: [site],
    );
  }

  /// `An administrator of {site} turned this account off.`
  String signInAccountDisabled(Object site) {
    return Intl.message(
      'An administrator of $site turned this account off.',
      name: 'signInAccountDisabled',
      desc: '',
      args: [site],
    );
  }

  /// `{name} is already a local account on {site}. Ask an administrator.`
  String signInNameClash(Object name, Object site) {
    return Intl.message(
      '$name is already a local account on $site. Ask an administrator.',
      name: 'signInNameClash',
      desc: '',
      args: [name, site],
    );
  }

  /// `The sign-in in the browser was cancelled. Nothing was opened.`
  String get signInSsoCancelled {
    return Intl.message(
      'The sign-in in the browser was cancelled. Nothing was opened.',
      name: 'signInSsoCancelled',
      desc: '',
      args: [],
    );
  }

  /// `{site} did not accept the answer of {label}. Try again, or ask an administrator.`
  String signInSsoRefused(Object site, Object label) {
    return Intl.message(
      '$site did not accept the answer of $label. Try again, or ask an administrator.',
      name: 'signInSsoRefused',
      desc: '',
      args: [site, label],
    );
  }

  /// `{site} did not answer. Try again.`
  String signInSsoNoAnswer(Object site) {
    return Intl.message(
      '$site did not answer. Try again.',
      name: 'signInSsoNoAnswer',
      desc: '',
      args: [site],
    );
  }

  /// `Finish signing in in your browser`
  String get signInWaitTitle {
    return Intl.message(
      'Finish signing in in your browser',
      name: 'signInWaitTitle',
      desc: '',
      args: [],
    );
  }

  /// `Opened {label} in your browser`
  String signInWaitOpened(Object label) {
    return Intl.message(
      'Opened $label in your browser',
      name: 'signInWaitOpened',
      desc: '',
      args: [label],
    );
  }

  /// `Waiting for {label} (password, MFA as your company asks)…`
  String signInWaitIdp(Object label) {
    return Intl.message(
      'Waiting for $label (password, MFA as your company asks)…',
      name: 'signInWaitIdp',
      desc: '',
      args: [label],
    );
  }

  /// `{label} accepted you · back on {site}’s gateway`
  String signInWaitAccepted(Object label, Object site) {
    return Intl.message(
      '$label accepted you · back on $site’s gateway',
      name: 'signInWaitAccepted',
      desc: '',
      args: [label, site],
    );
  }

  /// `Studio gets its session from {site}`
  String signInWaitSession(Object site) {
    return Intl.message(
      'Studio gets its session from $site',
      name: 'signInWaitSession',
      desc: '',
      args: [site],
    );
  }

  /// `Studio never sees your company password. The browser comes back to {site}’s gateway, and the gateway hands Studio a one-time code for this login only.`
  String signInWaitNote(Object site) {
    return Intl.message(
      'Studio never sees your company password. The browser comes back to $site’s gateway, and the gateway hands Studio a one-time code for this login only.',
      name: 'signInWaitNote',
      desc: '',
      args: [site],
    );
  }

  /// `Open the browser again`
  String get signInOpenAgain {
    return Intl.message(
      'Open the browser again',
      name: 'signInOpenAgain',
      desc: '',
      args: [],
    );
  }

  /// `Sign out`
  String get signOut {
    return Intl.message('Sign out', name: 'signOut', desc: '', args: []);
  }

  /// `signed in with {method}`
  String noRoleSignedInWith(Object method) {
    return Intl.message(
      'signed in with $method',
      name: 'noRoleSignedInWith',
      desc: '',
      args: [method],
    );
  }

  /// `a local account`
  String get noRoleSignedInLocal {
    return Intl.message(
      'a local account',
      name: 'noRoleSignedInLocal',
      desc: '',
      args: [],
    );
  }

  /// `groups: {groups}`
  String noRoleGroups(Object groups) {
    return Intl.message(
      'groups: $groups',
      name: 'noRoleGroups',
      desc: '',
      args: [groups],
    );
  }

  /// `You have no role on {site} yet`
  String noRoleTitle(Object site) {
    return Intl.message(
      'You have no role on $site yet',
      name: 'noRoleTitle',
      desc: '',
      args: [site],
    );
  }

  /// `{method} knows you, but none of your groups is mapped to a role on this gateway, and no one added one for you. Ask the administrators of {site}; they choose the role.`
  String noRoleText(Object method, Object site) {
    return Intl.message(
      '$method knows you, but none of your groups is mapped to a role on this gateway, and no one added one for you. Ask the administrators of $site; they choose the role.',
      name: 'noRoleText',
      desc: '',
      args: [method, site],
    );
  }

  /// `This account has no role on this gateway. Ask the administrators of {site}; they choose the role.`
  String noRoleTextLocal(Object site) {
    return Intl.message(
      'This account has no role on this gateway. Ask the administrators of $site; they choose the role.',
      name: 'noRoleTextLocal',
      desc: '',
      args: [site],
    );
  }

  /// `Why you need it (shown to the administrators)`
  String get noRoleWhy {
    return Intl.message(
      'Why you need it (shown to the administrators)',
      name: 'noRoleWhy',
      desc: '',
      args: [],
    );
  }

  /// `Ask for access`
  String get noRoleAsk {
    return Intl.message(
      'Ask for access',
      name: 'noRoleAsk',
      desc: '',
      args: [],
    );
  }

  /// `Ask again`
  String get noRoleAskAgain {
    return Intl.message(
      'Ask again',
      name: 'noRoleAskAgain',
      desc: '',
      args: [],
    );
  }

  /// `Waiting for an administrator`
  String get noRoleWaitingTitle {
    return Intl.message(
      'Waiting for an administrator',
      name: 'noRoleWaitingTitle',
      desc: '',
      args: [],
    );
  }

  /// `Nothing on {site} is open to you until then.`
  String noRoleWaitingText(Object site) {
    return Intl.message(
      'Nothing on $site is open to you until then.',
      name: 'noRoleWaitingText',
      desc: '',
      args: [site],
    );
  }

  /// `✓ Asked at {time}`
  String noRoleAskedAt(Object time) {
    return Intl.message(
      '✓ Asked at $time',
      name: 'noRoleAskedAt',
      desc: '',
      args: [time],
    );
  }

  /// `The administrators of {site} see it in Access › Sign-in › Requests. Leave this open: Studio lets you in as soon as a role is given, or tells you if it is declined.`
  String noRoleAskedNext(Object site) {
    return Intl.message(
      'The administrators of $site see it in Access › Sign-in › Requests. Leave this open: Studio lets you in as soon as a role is given, or tells you if it is declined.',
      name: 'noRoleAskedNext',
      desc: '',
      args: [site],
    );
  }

  /// `Asked at {time}, and no answer in 7 days`
  String noRoleOldTitle(Object time) {
    return Intl.message(
      'Asked at $time, and no answer in 7 days',
      name: 'noRoleOldTitle',
      desc: '',
      args: [time],
    );
  }

  /// `You can ask the administrators of {site} again.`
  String noRoleOldText(Object site) {
    return Intl.message(
      'You can ask the administrators of $site again.',
      name: 'noRoleOldText',
      desc: '',
      args: [site],
    );
  }

  /// `Your request was declined`
  String get noRoleDeclinedTitle {
    return Intl.message(
      'Your request was declined',
      name: 'noRoleDeclinedTitle',
      desc: '',
      args: [],
    );
  }

  /// `Declined by {admin}`
  String noRoleDeclinedBy(Object admin) {
    return Intl.message(
      'Declined by $admin',
      name: 'noRoleDeclinedBy',
      desc: '',
      args: [admin],
    );
  }

  /// `Declined`
  String get noRoleDeclined {
    return Intl.message('Declined', name: 'noRoleDeclined', desc: '', args: []);
  }

  /// `The administrators of {site} gave you no role. Ask one of them why, then sign out.`
  String noRoleDeclinedText(Object site) {
    return Intl.message(
      'The administrators of $site gave you no role. Ask one of them why, then sign out.',
      name: 'noRoleDeclinedText',
      desc: '',
      args: [site],
    );
  }

  /// `Studio cannot read the answer now`
  String get noRoleLostTitle {
    return Intl.message(
      'Studio cannot read the answer now',
      name: 'noRoleLostTitle',
      desc: '',
      args: [],
    );
  }

  /// `{site} did not answer several times in a row. Ask again to go on waiting; your request stays with the administrators.`
  String noRoleLostText(Object site) {
    return Intl.message(
      '$site did not answer several times in a row. Ask again to go on waiting; your request stays with the administrators.',
      name: 'noRoleLostText',
      desc: '',
      args: [site],
    );
  }

  /// `{label} directory`
  String signInDirectoryOf(Object label) {
    return Intl.message(
      '$label directory',
      name: 'signInDirectoryOf',
      desc: '',
      args: [label],
    );
  }

  /// `✓ Asked`
  String get noRoleAsked {
    return Intl.message('✓ Asked', name: 'noRoleAsked', desc: '', args: []);
  }

  /// `Sign-in`
  String get tabSignIn {
    return Intl.message('Sign-in', name: 'tabSignIn', desc: '', args: []);
  }

  /// `Add OpenID Connect`
  String get signInAddOidc {
    return Intl.message(
      'Add OpenID Connect',
      name: 'signInAddOidc',
      desc: '',
      args: [],
    );
  }

  /// `Add LDAP`
  String get signInAddLdap {
    return Intl.message('Add LDAP', name: 'signInAddLdap', desc: '', args: []);
  }

  /// `OpenID Connect`
  String get signInKindOidc {
    return Intl.message(
      'OpenID Connect',
      name: 'signInKindOidc',
      desc: '',
      args: [],
    );
  }

  /// `LDAP`
  String get signInKindLdap {
    return Intl.message('LDAP', name: 'signInKindLdap', desc: '', args: []);
  }

  /// `from memberOf of the person`
  String get signInGroupsMemberOf {
    return Intl.message(
      'from memberOf of the person',
      name: 'signInGroupsMemberOf',
      desc: '',
      args: [],
    );
  }

  /// `groups that list the person as member`
  String get signInGroupsMember {
    return Intl.message(
      'groups that list the person as member',
      name: 'signInGroupsMember',
      desc: '',
      args: [],
    );
  }

  /// `nested groups too`
  String get signInGroupsNested {
    return Intl.message(
      'nested groups too',
      name: 'signInGroupsNested',
      desc: '',
      args: [],
    );
  }

  /// `not set`
  String get signInSecretNotSet {
    return Intl.message(
      'not set',
      name: 'signInSecretNotSet',
      desc: '',
      args: [],
    );
  }

  /// `set {date}`
  String signInSecretSet(Object date) {
    return Intl.message(
      'set $date',
      name: 'signInSecretSet',
      desc: '',
      args: [date],
    );
  }

  /// `set`
  String get signInSecretSetNoDate {
    return Intl.message(
      'set',
      name: 'signInSecretSetNoDate',
      desc: '',
      args: [],
    );
  }

  /// `A change is on its way.`
  String get signInBusy {
    return Intl.message(
      'A change is on its way.',
      name: 'signInBusy',
      desc: '',
      args: [],
    );
  }

  /// `This method comes from wyrmd.json5; change it there.`
  String get signInFromFile {
    return Intl.message(
      'This method comes from wyrmd.json5; change it there.',
      name: 'signInFromFile',
      desc: '',
      args: [],
    );
  }

  /// `from wyrmd.json5`
  String get signInFromFilePill {
    return Intl.message(
      'from wyrmd.json5',
      name: 'signInFromFilePill',
      desc: '',
      args: [],
    );
  }

  /// `Label`
  String get signInRowLabel {
    return Intl.message('Label', name: 'signInRowLabel', desc: '', args: []);
  }

  /// `Id`
  String get signInRowId {
    return Intl.message('Id', name: 'signInRowId', desc: '', args: []);
  }

  /// `Issuer`
  String get signInRowIssuer {
    return Intl.message('Issuer', name: 'signInRowIssuer', desc: '', args: []);
  }

  /// `discovery read {time} · {n} signing keys`
  String signInDiscovery(Object time, Object n) {
    return Intl.message(
      'discovery read $time · $n signing keys',
      name: 'signInDiscovery',
      desc: '',
      args: [time, n],
    );
  }

  /// `Client ID`
  String get signInRowClientId {
    return Intl.message(
      'Client ID',
      name: 'signInRowClientId',
      desc: '',
      args: [],
    );
  }

  /// `Client secret`
  String get signInRowSecret {
    return Intl.message(
      'Client secret',
      name: 'signInRowSecret',
      desc: '',
      args: [],
    );
  }

  /// `Redirect URI`
  String get signInRowRedirect {
    return Intl.message(
      'Redirect URI',
      name: 'signInRowRedirect',
      desc: '',
      args: [],
    );
  }

  /// `The gateway has no public URL yet (gateway.public_url).`
  String get signInNoPublicUrl {
    return Intl.message(
      'The gateway has no public URL yet (gateway.public_url).',
      name: 'signInNoPublicUrl',
      desc: '',
      args: [],
    );
  }

  /// `Scopes`
  String get signInRowScopes {
    return Intl.message('Scopes', name: 'signInRowScopes', desc: '', args: []);
  }

  /// `Claims`
  String get signInRowClaims {
    return Intl.message('Claims', name: 'signInRowClaims', desc: '', args: []);
  }

  /// `name: {name} · groups: {groups}`
  String signInClaims(Object name, Object groups) {
    return Intl.message(
      'name: $name · groups: $groups',
      name: 'signInClaims',
      desc: '',
      args: [name, groups],
    );
  }

  /// `Claim of the name`
  String get signInRowNameClaim {
    return Intl.message(
      'Claim of the name',
      name: 'signInRowNameClaim',
      desc: '',
      args: [],
    );
  }

  /// `Claim of the groups`
  String get signInRowGroupsClaim {
    return Intl.message(
      'Claim of the groups',
      name: 'signInRowGroupsClaim',
      desc: '',
      args: [],
    );
  }

  /// `Check again`
  String get signInRowRecheck {
    return Intl.message(
      'Check again',
      name: 'signInRowRecheck',
      desc: '',
      args: [],
    );
  }

  /// `every {hours} h · sign in again {days, plural, one{every day} other{every {days} days}}`
  String signInRecheck(Object hours, num days) {
    return Intl.message(
      'every $hours h · sign in again ${Intl.plural(days, one: 'every day', other: 'every $days days')}',
      name: 'signInRecheck',
      desc: '',
      args: [hours, days],
    );
  }

  /// `Check again every, hours`
  String get signInRowRecheckH {
    return Intl.message(
      'Check again every, hours',
      name: 'signInRowRecheckH',
      desc: '',
      args: [],
    );
  }

  /// `Sign in again every, days`
  String get signInRowReauthDays {
    return Intl.message(
      'Sign in again every, days',
      name: 'signInRowReauthDays',
      desc: '',
      args: [],
    );
  }

  /// `CA`
  String get signInRowCa {
    return Intl.message('CA', name: 'signInRowCa', desc: '', args: []);
  }

  /// `CA certificate (PEM)`
  String get signInRowCaPem {
    return Intl.message(
      'CA certificate (PEM)',
      name: 'signInRowCaPem',
      desc: '',
      args: [],
    );
  }

  /// `its own CA is pinned`
  String get signInCaSet {
    return Intl.message(
      'its own CA is pinned',
      name: 'signInCaSet',
      desc: '',
      args: [],
    );
  }

  /// `the system's roots`
  String get signInCaSystem {
    return Intl.message(
      'the system\'s roots',
      name: 'signInCaSystem',
      desc: '',
      args: [],
    );
  }

  /// `Servers, in order`
  String get signInRowServers {
    return Intl.message(
      'Servers, in order',
      name: 'signInRowServers',
      desc: '',
      args: [],
    );
  }

  /// `One per line: ldaps://dc1.corp.example`
  String get signInServersHint {
    return Intl.message(
      'One per line: ldaps://dc1.corp.example',
      name: 'signInServersHint',
      desc: '',
      args: [],
    );
  }

  /// `TLS`
  String get signInRowTls {
    return Intl.message('TLS', name: 'signInRowTls', desc: '', args: []);
  }

  /// `Service account`
  String get signInRowBindDn {
    return Intl.message(
      'Service account',
      name: 'signInRowBindDn',
      desc: '',
      args: [],
    );
  }

  /// `Its password`
  String get signInRowBindPassword {
    return Intl.message(
      'Its password',
      name: 'signInRowBindPassword',
      desc: '',
      args: [],
    );
  }

  /// `Users base`
  String get signInRowUserBase {
    return Intl.message(
      'Users base',
      name: 'signInRowUserBase',
      desc: '',
      args: [],
    );
  }

  /// `Find filter`
  String get signInRowUserFilter {
    return Intl.message(
      'Find filter',
      name: 'signInRowUserFilter',
      desc: '',
      args: [],
    );
  }

  /// `Empty: the default, which finds olena.k and olena.k@corp.example.`
  String get signInFilterHint {
    return Intl.message(
      'Empty: the default, which finds olena.k and olena.k@corp.example.',
      name: 'signInFilterHint',
      desc: '',
      args: [],
    );
  }

  /// `the gateway's default (short name or name@domain)`
  String get signInFilterDefault {
    return Intl.message(
      'the gateway\'s default (short name or name@domain)',
      name: 'signInFilterDefault',
      desc: '',
      args: [],
    );
  }

  /// `Groups`
  String get signInRowGroups {
    return Intl.message('Groups', name: 'signInRowGroups', desc: '', args: []);
  }

  /// `How groups are read`
  String get signInRowGroupsBy {
    return Intl.message(
      'How groups are read',
      name: 'signInRowGroupsBy',
      desc: '',
      args: [],
    );
  }

  /// `Nested groups`
  String get signInRowNested {
    return Intl.message(
      'Nested groups',
      name: 'signInRowNested',
      desc: '',
      args: [],
    );
  }

  /// `Groups base`
  String get signInRowGroupBase {
    return Intl.message(
      'Groups base',
      name: 'signInRowGroupBase',
      desc: '',
      args: [],
    );
  }

  /// `Time-out`
  String get signInRowTimeout {
    return Intl.message(
      'Time-out',
      name: 'signInRowTimeout',
      desc: '',
      args: [],
    );
  }

  /// `{seconds} s per server · sign in again {days, plural, one{every day} other{every {days} days}}`
  String signInTimeout(Object seconds, num days) {
    return Intl.message(
      '$seconds s per server · sign in again ${Intl.plural(days, one: 'every day', other: 'every $days days')}',
      name: 'signInTimeout',
      desc: '',
      args: [seconds, days],
    );
  }

  /// `Time-out per server, seconds`
  String get signInRowTimeoutS {
    return Intl.message(
      'Time-out per server, seconds',
      name: 'signInRowTimeoutS',
      desc: '',
      args: [],
    );
  }

  /// `Connection`
  String get signInGroupConnection {
    return Intl.message(
      'Connection',
      name: 'signInGroupConnection',
      desc: '',
      args: [],
    );
  }

  /// `Edit the method`
  String get signInEdit {
    return Intl.message(
      'Edit the method',
      name: 'signInEdit',
      desc: '',
      args: [],
    );
  }

  /// `Every row but the secret. Saved at once; config, in the audit.`
  String get signInEditNote {
    return Intl.message(
      'Every row but the secret. Saved at once; config, in the audit.',
      name: 'signInEditNote',
      desc: '',
      args: [],
    );
  }

  /// `Replace the client secret`
  String get signInReplaceSecret {
    return Intl.message(
      'Replace the client secret',
      name: 'signInReplaceSecret',
      desc: '',
      args: [],
    );
  }

  /// `Replace the password`
  String get signInReplacePassword {
    return Intl.message(
      'Replace the password',
      name: 'signInReplacePassword',
      desc: '',
      args: [],
    );
  }

  /// `Set at once and sealed on the gateway; never shown again.`
  String get signInReplaceNote {
    return Intl.message(
      'Set at once and sealed on the gateway; never shown again.',
      name: 'signInReplaceNote',
      desc: '',
      args: [],
    );
  }

  /// `Copy the redirect URI`
  String get signInCopyRedirect {
    return Intl.message(
      'Copy the redirect URI',
      name: 'signInCopyRedirect',
      desc: '',
      args: [],
    );
  }

  /// `Add it in the IdP's app registration.`
  String get signInCopyRedirectNote {
    return Intl.message(
      'Add it in the IdP\'s app registration.',
      name: 'signInCopyRedirectNote',
      desc: '',
      args: [],
    );
  }

  /// `Test`
  String get signInGroupTest {
    return Intl.message('Test', name: 'signInGroupTest', desc: '', args: []);
  }

  /// `Test the connection`
  String get signInTestConnection {
    return Intl.message(
      'Test the connection',
      name: 'signInTestConnection',
      desc: '',
      args: [],
    );
  }

  /// `Checks every step the gateway can without a person.`
  String get signInTestConnectionNote {
    return Intl.message(
      'Checks every step the gateway can without a person.',
      name: 'signInTestConnectionNote',
      desc: '',
      args: [],
    );
  }

  /// `Test with a user`
  String get signInTestUser {
    return Intl.message(
      'Test with a user',
      name: 'signInTestUser',
      desc: '',
      args: [],
    );
  }

  /// `A name, and a password if you want the bind checked too.`
  String get signInTestUserNote {
    return Intl.message(
      'A name, and a password if you want the bind checked too.',
      name: 'signInTestUserNote',
      desc: '',
      args: [],
    );
  }

  /// `Sign in as you to test`
  String get signInTestAsYou {
    return Intl.message(
      'Sign in as you to test',
      name: 'signInTestAsYou',
      desc: '',
      args: [],
    );
  }

  /// `Opens the browser; nothing about your session changes.`
  String get signInTestAsYouNote {
    return Intl.message(
      'Opens the browser; nothing about your session changes.',
      name: 'signInTestAsYouNote',
      desc: '',
      args: [],
    );
  }

  /// `Groups → roles · read at every sign-in`
  String get signInGroupMap {
    return Intl.message(
      'Groups → roles · read at every sign-in',
      name: 'signInGroupMap',
      desc: '',
      args: [],
    );
  }

  /// `{group} → {role}`
  String signInMapRow(Object group, Object role) {
    return Intl.message(
      '$group → $role',
      name: 'signInMapRow',
      desc: '',
      args: [group, role],
    );
  }

  /// `reaches sys`
  String get signInReachesSys {
    return Intl.message(
      'reaches sys',
      name: 'signInReachesSys',
      desc: '',
      args: [],
    );
  }

  /// `Map a group`
  String get signInMapGroup {
    return Intl.message(
      'Map a group',
      name: 'signInMapGroup',
      desc: '',
      args: [],
    );
  }

  /// `No mapped group → no role; the person can ask (Requests).`
  String get signInMapNote {
    return Intl.message(
      'No mapped group → no role; the person can ask (Requests).',
      name: 'signInMapNote',
      desc: '',
      args: [],
    );
  }

  /// `Change the role of {group}`
  String signInMapEdit(Object group) {
    return Intl.message(
      'Change the role of $group',
      name: 'signInMapEdit',
      desc: '',
      args: [group],
    );
  }

  /// `Group (name or id)`
  String get signInMapGroupField {
    return Intl.message(
      'Group (name or id)',
      name: 'signInMapGroupField',
      desc: '',
      args: [],
    );
  }

  /// `no role (remove the row)`
  String get signInMapRemoveChoice {
    return Intl.message(
      'no role (remove the row)',
      name: 'signInMapRemoveChoice',
      desc: '',
      args: [],
    );
  }

  /// `Remove the method`
  String get signInRemove {
    return Intl.message(
      'Remove the method',
      name: 'signInRemove',
      desc: '',
      args: [],
    );
  }

  /// `Who signed in with it keeps the account record and can no longer sign in.`
  String get signInRemoveNote {
    return Intl.message(
      'Who signed in with it keeps the account record and can no longer sign in.',
      name: 'signInRemoveNote',
      desc: '',
      args: [],
    );
  }

  /// `Remove {label}?`
  String signInRemoveTitle(Object label) {
    return Intl.message(
      'Remove $label?',
      name: 'signInRemoveTitle',
      desc: '',
      args: [label],
    );
  }

  /// `Turn the method off`
  String get signInTurnOff {
    return Intl.message(
      'Turn the method off',
      name: 'signInTurnOff',
      desc: '',
      args: [],
    );
  }

  /// `Its button goes from the log-in page and the people who signed in with it are signed out. The method, its groups and its secret stay.`
  String get signInTurnOffNote {
    return Intl.message(
      'Its button goes from the log-in page and the people who signed in with it are signed out. The method, its groups and its secret stay.',
      name: 'signInTurnOffNote',
      desc: '',
      args: [],
    );
  }

  /// `Turn {label} off?`
  String signInTurnOffTitle(Object label) {
    return Intl.message(
      'Turn $label off?',
      name: 'signInTurnOffTitle',
      desc: '',
      args: [label],
    );
  }

  /// `Turn off`
  String get signInTurnOffConfirm {
    return Intl.message(
      'Turn off',
      name: 'signInTurnOffConfirm',
      desc: '',
      args: [],
    );
  }

  /// `Turn the method on`
  String get signInTurnOn {
    return Intl.message(
      'Turn the method on',
      name: 'signInTurnOn',
      desc: '',
      args: [],
    );
  }

  /// `Its button comes back on the log-in page.`
  String get signInTurnOnNote {
    return Intl.message(
      'Its button comes back on the log-in page.',
      name: 'signInTurnOnNote',
      desc: '',
      args: [],
    );
  }

  /// `off`
  String get signInOffPill {
    return Intl.message('off', name: 'signInOffPill', desc: '', args: []);
  }

  /// `off`
  String get signInOffTag {
    return Intl.message('off', name: 'signInOffTag', desc: '', args: []);
  }

  /// `Kind`
  String get signInColKind {
    return Intl.message('Kind', name: 'signInColKind', desc: '', args: []);
  }

  /// `Mapped groups`
  String get signInColGroups {
    return Intl.message(
      'Mapped groups',
      name: 'signInColGroups',
      desc: '',
      args: [],
    );
  }

  /// `Secret`
  String get signInColSecret {
    return Intl.message('Secret', name: 'signInColSecret', desc: '', args: []);
  }

  /// `Reading the sign-in methods…`
  String get signInLoading {
    return Intl.message(
      'Reading the sign-in methods…',
      name: 'signInLoading',
      desc: '',
      args: [],
    );
  }

  /// `No company sign-in yet. Add OpenID Connect or LDAP.`
  String get signInNoMethods {
    return Intl.message(
      'No company sign-in yet. Add OpenID Connect or LDAP.',
      name: 'signInNoMethods',
      desc: '',
      args: [],
    );
  }

  /// `Sign-in is managed by the gateway's administrators.`
  String get signInAdminsOnly {
    return Intl.message(
      'Sign-in is managed by the gateway\'s administrators.',
      name: 'signInAdminsOnly',
      desc: '',
      args: [],
    );
  }

  /// `The gateway checks who someone is; the roles decide what they may do. Secrets stay sealed on {site} and are never shown again. Every change here is config and goes to the audit.`
  String signInAdminNote(Object site) {
    return Intl.message(
      'The gateway checks who someone is; the roles decide what they may do. Secrets stay sealed on $site and are never shown again. Every change here is config and goes to the audit.',
      name: 'signInAdminNote',
      desc: '',
      args: [site],
    );
  }

  /// `Sign-in methods`
  String get signInMethodsTitle {
    return Intl.message(
      'Sign-in methods',
      name: 'signInMethodsTitle',
      desc: '',
      args: [],
    );
  }

  /// `Pick a method to see its rows, test it and map its groups.`
  String get signInMethodsNote {
    return Intl.message(
      'Pick a method to see its rows, test it and map its groups.',
      name: 'signInMethodsNote',
      desc: '',
      args: [],
    );
  }

  /// `Test of {label}`
  String signInTestOf(Object label) {
    return Intl.message(
      'Test of $label',
      name: 'signInTestOf',
      desc: '',
      args: [label],
    );
  }

  /// `Connect`
  String get signInStepConnect {
    return Intl.message(
      'Connect',
      name: 'signInStepConnect',
      desc: '',
      args: [],
    );
  }

  /// `Service account bind`
  String get signInStepBind {
    return Intl.message(
      'Service account bind',
      name: 'signInStepBind',
      desc: '',
      args: [],
    );
  }

  /// `Find the user`
  String get signInStepFind {
    return Intl.message(
      'Find the user',
      name: 'signInStepFind',
      desc: '',
      args: [],
    );
  }

  /// `Read the groups`
  String get signInStepGroups {
    return Intl.message(
      'Read the groups',
      name: 'signInStepGroups',
      desc: '',
      args: [],
    );
  }

  /// `Bind as the user`
  String get signInStepUserBind {
    return Intl.message(
      'Bind as the user',
      name: 'signInStepUserBind',
      desc: '',
      args: [],
    );
  }

  /// `Discovery`
  String get signInStepDiscovery {
    return Intl.message(
      'Discovery',
      name: 'signInStepDiscovery',
      desc: '',
      args: [],
    );
  }

  /// `Signing keys`
  String get signInStepKeys {
    return Intl.message(
      'Signing keys',
      name: 'signInStepKeys',
      desc: '',
      args: [],
    );
  }

  /// `Client secret`
  String get signInStepClientSecret {
    return Intl.message(
      'Client secret',
      name: 'signInStepClientSecret',
      desc: '',
      args: [],
    );
  }

  /// `Redirect URI`
  String get signInStepRedirectUri {
    return Intl.message(
      'Redirect URI',
      name: 'signInStepRedirectUri',
      desc: '',
      args: [],
    );
  }

  /// `{step} · {ms} ms`
  String signInStepTime(Object step, Object ms) {
    return Intl.message(
      '$step · $ms ms',
      name: 'signInStepTime',
      desc: '',
      args: [step, ms],
    );
  }

  /// `no role`
  String get signInNoRoles {
    return Intl.message('no role', name: 'signInNoRoles', desc: '', args: []);
  }

  /// `{name} would get {roles}`
  String signInWouldGet(Object name, Object roles) {
    return Intl.message(
      '$name would get $roles',
      name: 'signInWouldGet',
      desc: '',
      args: [name, roles],
    );
  }

  /// `groups {groups}`
  String signInGroupsOf(Object groups) {
    return Intl.message(
      'groups $groups',
      name: 'signInGroupsOf',
      desc: '',
      args: [groups],
    );
  }

  /// `{ok} of {all} checked · finish with a real sign-in`
  String signInTestPartly(Object ok, Object all) {
    return Intl.message(
      '$ok of $all checked · finish with a real sign-in',
      name: 'signInTestPartly',
      desc: '',
      args: [ok, all],
    );
  }

  /// `Who may use a local account`
  String get signInLocalTitle {
    return Intl.message(
      'Who may use a local account',
      name: 'signInLocalTitle',
      desc: '',
      args: [],
    );
  }

  /// `Everyone with a local account`
  String get signInLocalEveryone {
    return Intl.message(
      'Everyone with a local account',
      name: 'signInLocalEveryone',
      desc: '',
      args: [],
    );
  }

  /// `Local accounts work beside the company sign-in. Use while moving people over.`
  String get signInLocalEveryoneNote {
    return Intl.message(
      'Local accounts work beside the company sign-in. Use while moving people over.',
      name: 'signInLocalEveryoneNote',
      desc: '',
      args: [],
    );
  }

  /// `Administrators only (default with a company method)`
  String get signInLocalAdmins {
    return Intl.message(
      'Administrators only (default with a company method)',
      name: 'signInLocalAdmins',
      desc: '',
      args: [],
    );
  }

  /// `Local accounts with the admin role still log in; everyone else uses the company sign-in. Keep it for when the internet or the directory is down.`
  String get signInLocalAdminsNote {
    return Intl.message(
      'Local accounts with the admin role still log in; everyone else uses the company sign-in. Keep it for when the internet or the directory is down.',
      name: 'signInLocalAdminsNote',
      desc: '',
      args: [],
    );
  }

  /// `Nobody`
  String get signInLocalNobody {
    return Intl.message(
      'Nobody',
      name: 'signInLocalNobody',
      desc: '',
      args: [],
    );
  }

  /// `Needs a directory on the plant network that answers.`
  String get signInLocalNobodyNote {
    return Intl.message(
      'Needs a directory on the plant network that answers.',
      name: 'signInLocalNobodyNote',
      desc: '',
      args: [],
    );
  }

  /// `Add an LDAP method first: a browser sign-in alone would lock everyone out without internet.`
  String get signInLocalNobodyRefused {
    return Intl.message(
      'Add an LDAP method first: a browser sign-in alone would lock everyone out without internet.',
      name: 'signInLocalNobodyRefused',
      desc: '',
      args: [],
    );
  }

  /// `{directory} answers on the plant network. A browser sign-in alone would lock everyone out when {site} has no internet.`
  String signInLocalNobodyWarning(Object directory, Object site) {
    return Intl.message(
      '$directory answers on the plant network. A browser sign-in alone would lock everyone out when $site has no internet.',
      name: 'signInLocalNobodyWarning',
      desc: '',
      args: [directory, site],
    );
  }

  /// `Access requests · {n}`
  String signInRequestsTitle(Object n) {
    return Intl.message(
      'Access requests · $n',
      name: 'signInRequestsTitle',
      desc: '',
      args: [n],
    );
  }

  /// `A role given here is added by hand: it stays when the person’s groups change, until the date you chose or until you remove it. A request nobody answers ends after 7 days; the person may ask again.`
  String get signInRequestsNote {
    return Intl.message(
      'A role given here is added by hand: it stays when the person’s groups change, until the date you chose or until you remove it. A request nobody answers ends after 7 days; the person may ask again.',
      name: 'signInRequestsNote',
      desc: '',
      args: [],
    );
  }

  /// `Nobody asks for access.`
  String get signInNoRequests {
    return Intl.message(
      'Nobody asks for access.',
      name: 'signInNoRequests',
      desc: '',
      args: [],
    );
  }

  /// `1 day`
  String get signInFor1Day {
    return Intl.message('1 day', name: 'signInFor1Day', desc: '', args: []);
  }

  /// `7 days`
  String get signInFor7Days {
    return Intl.message('7 days', name: 'signInFor7Days', desc: '', args: []);
  }

  /// `30 days`
  String get signInFor30Days {
    return Intl.message('30 days', name: 'signInFor30Days', desc: '', args: []);
  }

  /// `no end`
  String get signInNoEnd {
    return Intl.message('no end', name: 'signInNoEnd', desc: '', args: []);
  }

  /// `until {date}`
  String signInUntil(Object date) {
    return Intl.message(
      'until $date',
      name: 'signInUntil',
      desc: '',
      args: [date],
    );
  }

  /// `✓ Given {role} ({end}) by {by} · they are in`
  String signInRequestGiven(Object role, Object end, Object by) {
    return Intl.message(
      '✓ Given $role ($end) by $by · they are in',
      name: 'signInRequestGiven',
      desc: '',
      args: [role, end, by],
    );
  }

  /// `Declined by {by} · they were told`
  String signInRequestDeclined(Object by) {
    return Intl.message(
      'Declined by $by · they were told',
      name: 'signInRequestDeclined',
      desc: '',
      args: [by],
    );
  }

  /// `Nobody answered in 7 days`
  String get signInRequestExpired {
    return Intl.message(
      'Nobody answered in 7 days',
      name: 'signInRequestExpired',
      desc: '',
      args: [],
    );
  }

  /// `“{text}”`
  String signInQuoted(Object text) {
    return Intl.message(
      '“$text”',
      name: 'signInQuoted',
      desc: '',
      args: [text],
    );
  }

  /// `Give`
  String get signInGive {
    return Intl.message('Give', name: 'signInGive', desc: '', args: []);
  }

  /// `for`
  String get signInGiveFor {
    return Intl.message('for', name: 'signInGiveFor', desc: '', args: []);
  }

  /// `Decline`
  String get signInDecline {
    return Intl.message('Decline', name: 'signInDecline', desc: '', args: []);
  }

  /// `Give the role`
  String get signInGiveRole {
    return Intl.message(
      'Give the role',
      name: 'signInGiveRole',
      desc: '',
      args: [],
    );
  }

  /// `Check a person`
  String get signInCheckPerson {
    return Intl.message(
      'Check a person',
      name: 'signInCheckPerson',
      desc: '',
      args: [],
    );
  }

  /// `Where their roles come from, as of their last sign-in.`
  String get signInCheckPersonNote {
    return Intl.message(
      'Where their roles come from, as of their last sign-in.',
      name: 'signInCheckPersonNote',
      desc: '',
      args: [],
    );
  }

  /// `Turned off in the company directory? Their sessions end at the next check, or at once with Sign out everywhere.`
  String get signInCheckPersonFooter {
    return Intl.message(
      'Turned off in the company directory? Their sessions end at the next check, or at once with Sign out everywhere.',
      name: 'signInCheckPersonFooter',
      desc: '',
      args: [],
    );
  }

  /// `Name`
  String get signInPersonName {
    return Intl.message('Name', name: 'signInPersonName', desc: '', args: []);
  }

  /// `Check`
  String get signInCheck {
    return Intl.message('Check', name: 'signInCheck', desc: '', args: []);
  }

  /// `Source`
  String get signInPersonSource {
    return Intl.message(
      'Source',
      name: 'signInPersonSource',
      desc: '',
      args: [],
    );
  }

  /// `local account`
  String get signInSourceLocal {
    return Intl.message(
      'local account',
      name: 'signInSourceLocal',
      desc: '',
      args: [],
    );
  }

  /// `last sign-in {time}`
  String signInLastSignIn(Object time) {
    return Intl.message(
      'last sign-in $time',
      name: 'signInLastSignIn',
      desc: '',
      args: [time],
    );
  }

  /// `checked again {time}`
  String signInCheckedAgain(Object time) {
    return Intl.message(
      'checked again $time',
      name: 'signInCheckedAgain',
      desc: '',
      args: [time],
    );
  }

  /// `Groups`
  String get signInPersonGroups {
    return Intl.message(
      'Groups',
      name: 'signInPersonGroups',
      desc: '',
      args: [],
    );
  }

  /// `From groups`
  String get signInPersonFromGroups {
    return Intl.message(
      'From groups',
      name: 'signInPersonFromGroups',
      desc: '',
      args: [],
    );
  }

  /// `Added by hand`
  String get signInPersonByHand {
    return Intl.message(
      'Added by hand',
      name: 'signInPersonByHand',
      desc: '',
      args: [],
    );
  }

  /// `{role} · by {by}, {date} · {end}`
  String signInHandRole(Object role, Object by, Object date, Object end) {
    return Intl.message(
      '$role · by $by, $date · $end',
      name: 'signInHandRole',
      desc: '',
      args: [role, by, date, end],
    );
  }

  /// `Effective`
  String get signInPersonEffective {
    return Intl.message(
      'Effective',
      name: 'signInPersonEffective',
      desc: '',
      args: [],
    );
  }

  /// `Add a role by hand`
  String get signInAddHandRole {
    return Intl.message(
      'Add a role by hand',
      name: 'signInAddHandRole',
      desc: '',
      args: [],
    );
  }

  /// `Remove {role}`
  String signInDropHandRole(Object role) {
    return Intl.message(
      'Remove $role',
      name: 'signInDropHandRole',
      desc: '',
      args: [role],
    );
  }

  /// `Sign out everywhere`
  String get signInSignOutEverywhere {
    return Intl.message(
      'Sign out everywhere',
      name: 'signInSignOutEverywhere',
      desc: '',
      args: [],
    );
  }

  /// `Sign {name} out everywhere?`
  String signInSignOutTitle(Object name) {
    return Intl.message(
      'Sign $name out everywhere?',
      name: 'signInSignOutTitle',
      desc: '',
      args: [name],
    );
  }

  /// `Every session of this person ends now, on every device.`
  String get signInSignOutNote {
    return Intl.message(
      'Every session of this person ends now, on every device.',
      name: 'signInSignOutNote',
      desc: '',
      args: [],
    );
  }

  /// `Password (optional)`
  String get signInTestPassword {
    return Intl.message(
      'Password (optional)',
      name: 'signInTestPassword',
      desc: '',
      args: [],
    );
  }

  /// `Role`
  String get signInFieldRole {
    return Intl.message('Role', name: 'signInFieldRole', desc: '', args: []);
  }

  /// `For`
  String get signInFieldFor {
    return Intl.message('For', name: 'signInFieldFor', desc: '', args: []);
  }

  /// `Sign out`
  String get signInSignOutConfirm {
    return Intl.message(
      'Sign out',
      name: 'signInSignOutConfirm',
      desc: '',
      args: [],
    );
  }

  /// `Your rights changed`
  String get rightsChanged {
    return Intl.message(
      'Your rights changed',
      name: 'rightsChanged',
      desc: '',
      args: [],
    );
  }

  /// `The rail and the screens now follow your new rights.`
  String get rightsChangedLine {
    return Intl.message(
      'The rail and the screens now follow your new rights.',
      name: 'rightsChangedLine',
      desc: '',
      args: [],
    );
  }

  /// `My access`
  String get myAccessTitle {
    return Intl.message('My access', name: 'myAccessTitle', desc: '', args: []);
  }

  /// `What the roles of {user} reach on {site}`
  String myAccessSubtitle(Object user, Object site) {
    return Intl.message(
      'What the roles of $user reach on $site',
      name: 'myAccessSubtitle',
      desc: '',
      args: [user, site],
    );
  }

  /// `Roles`
  String get myAccessRoles {
    return Intl.message('Roles', name: 'myAccessRoles', desc: '', args: []);
  }

  /// `An administrator gives roles in Access › Users.`
  String get myAccessRolesNote {
    return Intl.message(
      'An administrator gives roles in Access › Users.',
      name: 'myAccessRolesNote',
      desc: '',
      args: [],
    );
  }

  /// `No role`
  String get myAccessNoRole {
    return Intl.message('No role', name: 'myAccessNoRole', desc: '', args: []);
  }

  /// `Highest level`
  String get myAccessMax {
    return Intl.message(
      'Highest level',
      name: 'myAccessMax',
      desc: '',
      args: [],
    );
  }

  /// `Sections`
  String get myAccessReach {
    return Intl.message('Sections', name: 'myAccessReach', desc: '', args: []);
  }

  /// `The gateway checks every request against these. A downstream site is checked as this one.`
  String get myAccessReachNote {
    return Intl.message(
      'The gateway checks every request against these. A downstream site is checked as this one.',
      name: 'myAccessReachNote',
      desc: '',
      args: [],
    );
  }

  /// `some at`
  String get myAccessSome {
    return Intl.message('some at', name: 'myAccessSome', desc: '', args: []);
  }

  /// `all at`
  String get myAccessAll {
    return Intl.message('all at', name: 'myAccessAll', desc: '', args: []);
  }

  /// `Grants`
  String get myAccessGrants {
    return Intl.message('Grants', name: 'myAccessGrants', desc: '', args: []);
  }

  /// `In order: the first grant that matches a key decides its level.`
  String get myAccessGrantsNote {
    return Intl.message(
      'In order: the first grant that matches a key decides its level.',
      name: 'myAccessGrantsNote',
      desc: '',
      args: [],
    );
  }

  /// `Not in the rail`
  String get myAccessHidden {
    return Intl.message(
      'Not in the rail',
      name: 'myAccessHidden',
      desc: '',
      args: [],
    );
  }

  /// `These workspaces need rights your roles do not give. Ask an administrator for a role that has them.`
  String get myAccessHiddenNote {
    return Intl.message(
      'These workspaces need rights your roles do not give. Ask an administrator for a role that has them.',
      name: 'myAccessHiddenNote',
      desc: '',
      args: [],
    );
  }

  /// `needs {level} on {section}`
  String myAccessNeeds(Object level, Object section) {
    return Intl.message(
      'needs $level on $section',
      name: 'myAccessNeeds',
      desc: '',
      args: [level, section],
    );
  }

  /// `History`
  String get readableHistoryTitle {
    return Intl.message(
      'History',
      name: 'readableHistoryTitle',
      desc: '',
      args: [],
    );
  }

  /// `The recorded points you may read on {site}`
  String readableHistorySubtitle(Object site) {
    return Intl.message(
      'The recorded points you may read on $site',
      name: 'readableHistorySubtitle',
      desc: '',
      args: [site],
    );
  }

  /// `Search again`
  String get readableHistorySearch {
    return Intl.message(
      'Search again',
      name: 'readableHistorySearch',
      desc: '',
      args: [],
    );
  }

  /// `Recorded points`
  String get readableHistoryPoints {
    return Intl.message(
      'Recorded points',
      name: 'readableHistoryPoints',
      desc: '',
      args: [],
    );
  }

  /// `Points whose values a watch records, in the sections your role reaches. Pick one to open its trend.`
  String get readableHistoryNote {
    return Intl.message(
      'Points whose values a watch records, in the sections your role reaches. Pick one to open its trend.',
      name: 'readableHistoryNote',
      desc: '',
      args: [],
    );
  }

  /// `Searching the tree…`
  String get readableHistorySearching {
    return Intl.message(
      'Searching the tree…',
      name: 'readableHistorySearching',
      desc: '',
      args: [],
    );
  }

  /// `No recorded point you may read was found.`
  String get readableHistoryEmpty {
    return Intl.message(
      'No recorded point you may read was found.',
      name: 'readableHistoryEmpty',
      desc: '',
      args: [],
    );
  }

  /// `The search stopped at its limit: open a branch in Explorer to find more.`
  String get readableHistoryCapped {
    return Intl.message(
      'The search stopped at its limit: open a branch in Explorer to find more.',
      name: 'readableHistoryCapped',
      desc: '',
      args: [],
    );
  }

  /// `The last read failed: these values are from the time below.`
  String get attrsStale {
    return Intl.message(
      'The last read failed: these values are from the time below.',
      name: 'attrsStale',
      desc: '',
      args: [],
    );
  }

  /// `The values are being read from the provider.`
  String get attrsLoading {
    return Intl.message(
      'The values are being read from the provider.',
      name: 'attrsLoading',
      desc: '',
      args: [],
    );
  }

  /// `No values now: the provider cannot be asked. They come back at the next sign-in or read.`
  String get attrsUnavailable {
    return Intl.message(
      'No values now: the provider cannot be asked. They come back at the next sign-in or read.',
      name: 'attrsUnavailable',
      desc: '',
      args: [],
    );
  }

  /// `yes`
  String get attrYes {
    return Intl.message('yes', name: 'attrYes', desc: '', args: []);
  }

  /// `no`
  String get attrNo {
    return Intl.message('no', name: 'attrNo', desc: '', args: []);
  }

  /// `The photo cannot be shown.`
  String get attrPhotoUnreadable {
    return Intl.message(
      'The photo cannot be shown.',
      name: 'attrPhotoUnreadable',
      desc: '',
      args: [],
    );
  }

  /// `photo, {kib} KiB`
  String attrPhotoSize(Object kib) {
    return Intl.message(
      'photo, $kib KiB',
      name: 'attrPhotoSize',
      desc: '',
      args: [kib],
    );
  }

  /// `From {from}, read {time}. Kept in memory only.`
  String attrsReadFrom(Object from, Object time) {
    return Intl.message(
      'From $from, read $time. Kept in memory only.',
      name: 'attrsReadFrom',
      desc: '',
      args: [from, time],
    );
  }

  /// `Read {time}. Kept in memory only.`
  String attrsRead(Object time) {
    return Intl.message(
      'Read $time. Kept in memory only.',
      name: 'attrsRead',
      desc: '',
      args: [time],
    );
  }

  /// `Kept in memory only. After a restart they are read again from the provider.`
  String get attrsMemoryOnly {
    return Intl.message(
      'Kept in memory only. After a restart they are read again from the provider.',
      name: 'attrsMemoryOnly',
      desc: '',
      args: [],
    );
  }

  /// `Attributes`
  String get attrsTitle {
    return Intl.message('Attributes', name: 'attrsTitle', desc: '', args: []);
  }

  /// `About you`
  String get attrsYoursTitle {
    return Intl.message(
      'About you',
      name: 'attrsYoursTitle',
      desc: '',
      args: [],
    );
  }

  /// `What your company sign-in says about you. Pages can show it; it never gives a right.`
  String get attrsYoursNote {
    return Intl.message(
      'What your company sign-in says about you. Pages can show it; it never gives a right.',
      name: 'attrsYoursNote',
      desc: '',
      args: [],
    );
  }

  /// `Attributes`
  String get signInGroupAttrs {
    return Intl.message(
      'Attributes',
      name: 'signInGroupAttrs',
      desc: '',
      args: [],
    );
  }

  /// `{name} ← {from}`
  String signInAttrRow(Object name, Object from) {
    return Intl.message(
      '$name ← $from',
      name: 'signInAttrRow',
      desc: '',
      args: [name, from],
    );
  }

  /// `{type} · Remove`
  String signInAttrRowNote(Object type) {
    return Intl.message(
      '$type · Remove',
      name: 'signInAttrRowNote',
      desc: '',
      args: [type],
    );
  }

  /// `Add an attribute`
  String get signInAttrAdd {
    return Intl.message(
      'Add an attribute',
      name: 'signInAttrAdd',
      desc: '',
      args: [],
    );
  }

  /// `Map a claim or a directory attribute to a name that pages can show. An attribute never gives a right.`
  String get signInAttrAddNote {
    return Intl.message(
      'Map a claim or a directory attribute to a name that pages can show. An attribute never gives a right.',
      name: 'signInAttrAddNote',
      desc: '',
      args: [],
    );
  }

  /// `Suggest for a provider`
  String get signInAttrSuggest {
    return Intl.message(
      'Suggest for a provider',
      name: 'signInAttrSuggest',
      desc: '',
      args: [],
    );
  }

  /// `Adds the usual rows of a provider. Remove the rows you do not want.`
  String get signInAttrSuggestNote {
    return Intl.message(
      'Adds the usual rows of a provider. Remove the rows you do not want.',
      name: 'signInAttrSuggestNote',
      desc: '',
      args: [],
    );
  }

  /// `Where attributes come from`
  String get signInAttrSource {
    return Intl.message(
      'Where attributes come from',
      name: 'signInAttrSource',
      desc: '',
      args: [],
    );
  }

  /// `The ID token or UserInfo, and the hosts a picture may be fetched from.`
  String get signInAttrSourceNote {
    return Intl.message(
      'The ID token or UserInfo, and the hosts a picture may be fetched from.',
      name: 'signInAttrSourceNote',
      desc: '',
      args: [],
    );
  }

  /// `Values are kept in memory only. After a restart they are read again from the provider.`
  String get signInAttrsMemory {
    return Intl.message(
      'Values are kept in memory only. After a restart they are read again from the provider.',
      name: 'signInAttrsMemory',
      desc: '',
      args: [],
    );
  }

  /// `Attributes`
  String get signInRowAttrs {
    return Intl.message(
      'Attributes',
      name: 'signInRowAttrs',
      desc: '',
      args: [],
    );
  }

  /// `none mapped`
  String get signInAttrsNone {
    return Intl.message(
      'none mapped',
      name: 'signInAttrsNone',
      desc: '',
      args: [],
    );
  }

  /// `{count} mapped · from {source}`
  String signInAttrsFrom(Object count, Object source) {
    return Intl.message(
      '$count mapped · from $source',
      name: 'signInAttrsFrom',
      desc: '',
      args: [count, source],
    );
  }

  /// `Picture hosts`
  String get signInRowPictureHosts {
    return Intl.message(
      'Picture hosts',
      name: 'signInRowPictureHosts',
      desc: '',
      args: [],
    );
  }

  /// `none: no picture is fetched`
  String get signInPictureHostsNone {
    return Intl.message(
      'none: no picture is fetched',
      name: 'signInPictureHostsNone',
      desc: '',
      args: [],
    );
  }

  /// `Remove the attribute {name}?`
  String signInAttrRemoveTitle(Object name) {
    return Intl.message(
      'Remove the attribute $name?',
      name: 'signInAttrRemoveTitle',
      desc: '',
      args: [name],
    );
  }

  /// `Pages that show it show nothing in its place. The values go from memory at once.`
  String get signInAttrRemoveNote {
    return Intl.message(
      'Pages that show it show nothing in its place. The values go from memory at once.',
      name: 'signInAttrRemoveNote',
      desc: '',
      args: [],
    );
  }

  /// `Name (a-z, 0-9, _)`
  String get signInFieldAttrName {
    return Intl.message(
      'Name (a-z, 0-9, _)',
      name: 'signInFieldAttrName',
      desc: '',
      args: [],
    );
  }

  /// `From (claim or attribute)`
  String get signInFieldAttrFrom {
    return Intl.message(
      'From (claim or attribute)',
      name: 'signInFieldAttrFrom',
      desc: '',
      args: [],
    );
  }

  /// `Type`
  String get signInFieldAttrType {
    return Intl.message(
      'Type',
      name: 'signInFieldAttrType',
      desc: '',
      args: [],
    );
  }

  /// `Field of an object claim (OIDC)`
  String get signInFieldAttrField {
    return Intl.message(
      'Field of an object claim (OIDC)',
      name: 'signInFieldAttrField',
      desc: '',
      args: [],
    );
  }

  /// `Transform`
  String get signInFieldAttrTransform {
    return Intl.message(
      'Transform',
      name: 'signInFieldAttrTransform',
      desc: '',
      args: [],
    );
  }

  /// `Provider`
  String get signInFieldAttrPreset {
    return Intl.message(
      'Provider',
      name: 'signInFieldAttrPreset',
      desc: '',
      args: [],
    );
  }

  /// `Read from`
  String get signInFieldAttrSource {
    return Intl.message(
      'Read from',
      name: 'signInFieldAttrSource',
      desc: '',
      args: [],
    );
  }

  /// `Picture hosts`
  String get signInFieldPictureHosts {
    return Intl.message(
      'Picture hosts',
      name: 'signInFieldPictureHosts',
      desc: '',
      args: [],
    );
  }

  /// `One https host per line. None: no picture is fetched.`
  String get signInPictureHostsHint {
    return Intl.message(
      'One https host per line. None: no picture is fetched.',
      name: 'signInPictureHostsHint',
      desc: '',
      args: [],
    );
  }

  /// `text`
  String get attrTypeText {
    return Intl.message('text', name: 'attrTypeText', desc: '', args: []);
  }

  /// `list`
  String get attrTypeList {
    return Intl.message('list', name: 'attrTypeList', desc: '', args: []);
  }

  /// `yes or no`
  String get attrTypeFlag {
    return Intl.message('yes or no', name: 'attrTypeFlag', desc: '', args: []);
  }

  /// `number`
  String get attrTypeNumber {
    return Intl.message('number', name: 'attrTypeNumber', desc: '', args: []);
  }

  /// `photo`
  String get attrTypeImage {
    return Intl.message('photo', name: 'attrTypeImage', desc: '', args: []);
  }

  /// `none`
  String get attrTransformNone {
    return Intl.message('none', name: 'attrTransformNone', desc: '', args: []);
  }

  /// `first part of a DN`
  String get attrTransformRdn {
    return Intl.message(
      'first part of a DN',
      name: 'attrTransformRdn',
      desc: '',
      args: [],
    );
  }

  /// `ID token`
  String get attrSourceIdToken {
    return Intl.message(
      'ID token',
      name: 'attrSourceIdToken',
      desc: '',
      args: [],
    );
  }

  /// `UserInfo`
  String get attrSourceUserInfo {
    return Intl.message(
      'UserInfo',
      name: 'attrSourceUserInfo',
      desc: '',
      args: [],
    );
  }

  /// `Microsoft Entra ID`
  String get attrPresetEntra {
    return Intl.message(
      'Microsoft Entra ID',
      name: 'attrPresetEntra',
      desc: '',
      args: [],
    );
  }

  /// `Google`
  String get attrPresetGoogle {
    return Intl.message('Google', name: 'attrPresetGoogle', desc: '', args: []);
  }

  /// `Keycloak`
  String get attrPresetKeycloak {
    return Intl.message(
      'Keycloak',
      name: 'attrPresetKeycloak',
      desc: '',
      args: [],
    );
  }

  /// `Okta`
  String get attrPresetOkta {
    return Intl.message('Okta', name: 'attrPresetOkta', desc: '', args: []);
  }

  /// `Active Directory`
  String get attrPresetAd {
    return Intl.message(
      'Active Directory',
      name: 'attrPresetAd',
      desc: '',
      args: [],
    );
  }

  /// `OpenLDAP (inetOrgPerson)`
  String get attrPresetOpenLdap {
    return Intl.message(
      'OpenLDAP (inetOrgPerson)',
      name: 'attrPresetOpenLdap',
      desc: '',
      args: [],
    );
  }

  /// `Claims of the ID token`
  String get signInTestClaims {
    return Intl.message(
      'Claims of the ID token',
      name: 'signInTestClaims',
      desc: '',
      args: [],
    );
  }

  /// `Attributes as mapped`
  String get signInTestAttrs {
    return Intl.message(
      'Attributes as mapped',
      name: 'signInTestAttrs',
      desc: '',
      args: [],
    );
  }

  /// `Attributes on the entry`
  String get signInTestNames {
    return Intl.message(
      'Attributes on the entry',
      name: 'signInTestNames',
      desc: '',
      args: [],
    );
  }

  /// `{value} ({count} more left out)`
  String signInAttrCut(Object value, Object count) {
    return Intl.message(
      '$value ($count more left out)',
      name: 'signInAttrCut',
      desc: '',
      args: [value, count],
    );
  }

  /// `not there`
  String get attrProblemMissing {
    return Intl.message(
      'not there',
      name: 'attrProblemMissing',
      desc: '',
      args: [],
    );
  }

  /// `binary: map it as a photo, or not at all`
  String get attrProblemBinary {
    return Intl.message(
      'binary: map it as a photo, or not at all',
      name: 'attrProblemBinary',
      desc: '',
      args: [],
    );
  }

  /// `longer than 256 characters`
  String get attrProblemTooLong {
    return Intl.message(
      'longer than 256 characters',
      name: 'attrProblemTooLong',
      desc: '',
      args: [],
    );
  }

  /// `not of this type`
  String get attrProblemWrongType {
    return Intl.message(
      'not of this type',
      name: 'attrProblemWrongType',
      desc: '',
      args: [],
    );
  }

  /// `has control characters`
  String get attrProblemControlChars {
    return Intl.message(
      'has control characters',
      name: 'attrProblemControlChars',
      desc: '',
      args: [],
    );
  }

  /// `over 4 KiB for one person`
  String get attrProblemOverBudget {
    return Intl.message(
      'over 4 KiB for one person',
      name: 'attrProblemOverBudget',
      desc: '',
      args: [],
    );
  }

  /// `UserInfo is not JSON (a signed answer is not read)`
  String get attrProblemNotJson {
    return Intl.message(
      'UserInfo is not JSON (a signed answer is not read)',
      name: 'attrProblemNotJson',
      desc: '',
      args: [],
    );
  }

  /// `UserInfo names another person`
  String get attrProblemSubMismatch {
    return Intl.message(
      'UserInfo names another person',
      name: 'attrProblemSubMismatch',
      desc: '',
      args: [],
    );
  }

  /// `picture host not listed`
  String get attrProblemHostNotListed {
    return Intl.message(
      'picture host not listed',
      name: 'attrProblemHostNotListed',
      desc: '',
      args: [],
    );
  }

  /// `not a JPEG, PNG or WebP image`
  String get attrProblemNotImage {
    return Intl.message(
      'not a JPEG, PNG or WebP image',
      name: 'attrProblemNotImage',
      desc: '',
      args: [],
    );
  }

  /// `photo over 64 KiB`
  String get attrProblemTooLarge {
    return Intl.message(
      'photo over 64 KiB',
      name: 'attrProblemTooLarge',
      desc: '',
      args: [],
    );
  }

  /// `no answer`
  String get attrProblemUnreachable {
    return Intl.message(
      'no answer',
      name: 'attrProblemUnreachable',
      desc: '',
      args: [],
    );
  }

  /// `Source`
  String get colAccountSource {
    return Intl.message('Source', name: 'colAccountSource', desc: '', args: []);
  }

  /// `local`
  String get userSourceLocal {
    return Intl.message('local', name: 'userSourceLocal', desc: '', args: []);
  }

  /// `Roles by hand`
  String get userRolesByHand {
    return Intl.message(
      'Roles by hand',
      name: 'userRolesByHand',
      desc: '',
      args: [],
    );
  }

  /// `A company account: its roles come from its groups in {source} at every sign-in, and it has no password here. Roles by hand are given and taken in Access › Sign-in.`
  String userRolesByHandNote(Object source) {
    return Intl.message(
      'A company account: its roles come from its groups in $source at every sign-in, and it has no password here. Roles by hand are given and taken in Access › Sign-in.',
      name: 'userRolesByHandNote',
      desc: '',
      args: [source],
    );
  }

  /// `{n, plural, one{{n} person asks for access} other{{n} people ask for access}}`
  String sysAttnRequests(int n) {
    return Intl.plural(
      n,
      one: '$n person asks for access',
      other: '$n people ask for access',
      name: 'sysAttnRequests',
      desc: '',
      args: [n],
    );
  }

  /// `Signed in with a company account and no role yet; they wait for an answer`
  String get sysAttnRequestsDetail {
    return Intl.message(
      'Signed in with a company account and no role yet; they wait for an answer',
      name: 'sysAttnRequestsDetail',
      desc: '',
      args: [],
    );
  }

  /// `Open Requests ›`
  String get sysAttnOpenRequests {
    return Intl.message(
      'Open Requests ›',
      name: 'sysAttnOpenRequests',
      desc: '',
      args: [],
    );
  }

  /// `{last} · via {method}`
  String unlockVia(Object last, Object method) {
    return Intl.message(
      '$last · via $method',
      name: 'unlockVia',
      desc: '',
      args: [last, method],
    );
  }

  /// `via {method}`
  String unlockViaOnly(Object method) {
    return Intl.message(
      'via $method',
      name: 'unlockViaOnly',
      desc: '',
      args: [method],
    );
  }

  /// `Sign in with {label} instead`
  String unlockUseSso(Object label) {
    return Intl.message(
      'Sign in with $label instead',
      name: 'unlockUseSso',
      desc: '',
      args: [label],
    );
  }

  /// `{site} asks for a fresh sign-in with {label}`
  String unlockDueCompanyTitle(Object site, Object label) {
    return Intl.message(
      '$site asks for a fresh sign-in with $label',
      name: 'unlockDueCompanyTitle',
      desc: '',
      args: [site, label],
    );
  }

  /// `{label} sets how often {site} asks for it. {name} works again after the sign-in.`
  String unlockDueSsoNext(Object label, Object site, Object name) {
    return Intl.message(
      '$label sets how often $site asks for it. $name works again after the sign-in.',
      name: 'unlockDueSsoNext',
      desc: '',
      args: [label, site, name],
    );
  }

  /// `{label} sets how often {site} asks for it. Log in with the password; {name} works again after this login.`
  String unlockDueDirNext(Object label, Object site, Object name) {
    return Intl.message(
      '$label sets how often $site asks for it. Log in with the password; $name works again after this login.',
      name: 'unlockDueDirNext',
      desc: '',
      args: [label, site, name],
    );
  }

  /// `Sign in with {label}. {name} stays on for the next time.`
  String unlockFallbackSso(Object label, Object name) {
    return Intl.message(
      'Sign in with $label. $name stays on for the next time.',
      name: 'unlockFallbackSso',
      desc: '',
      args: [label, name],
    );
  }

  /// `An administrator removed {device} from your devices. Sign in with {label}; you can turn {name} on again after.`
  String unlockRemovedSso(Object device, Object label, Object name) {
    return Intl.message(
      'An administrator removed $device from your devices. Sign in with $label; you can turn $name on again after.',
      name: 'unlockRemovedSso',
      desc: '',
      args: [device, label, name],
    );
  }

  /// `An administrator turned devices off on this gateway. Studio removed its key; sign in with {label}.`
  String unlockOffSso(Object label) {
    return Intl.message(
      'An administrator turned devices off on this gateway. Studio removed its key; sign in with $label.',
      name: 'unlockOffSso',
      desc: '',
      args: [label],
    );
  }

  /// `The gateway has no record of {device} any more. Sign in with {label}; you can turn {name} on again after.`
  String unlockUnknownSso(Object device, Object label, Object name) {
    return Intl.message(
      'The gateway has no record of $device any more. Sign in with $label; you can turn $name on again after.',
      name: 'unlockUnknownSso',
      desc: '',
      args: [device, label, name],
    );
  }

  /// `This page has a session for this view only. Copy its link in Studio and log in on the page to do this.`
  String get errViewSessionOnly {
    return Intl.message(
      'This page has a session for this view only. Copy its link in Studio and log in on the page to do this.',
      name: 'errViewSessionOnly',
      desc: '',
      args: [],
    );
  }

  /// `This session has ended`
  String get viewerSessionEnded {
    return Intl.message(
      'This session has ended',
      name: 'viewerSessionEnded',
      desc: '',
      args: [],
    );
  }

  /// `Open the view from Studio again, or log in here.`
  String get viewerSessionEndedNote {
    return Intl.message(
      'Open the view from Studio again, or log in here.',
      name: 'viewerSessionEndedNote',
      desc: '',
      args: [],
    );
  }

  /// `The sign-in did not go through. Try again.`
  String get viewerSsoFailed {
    return Intl.message(
      'The sign-in did not go through. Try again.',
      name: 'viewerSsoFailed',
      desc: '',
      args: [],
    );
  }

  /// `The gateway does not take a company sign-in on this page now. Log in with a password, or ask an administrator.`
  String get viewerSsoReturn {
    return Intl.message(
      'The gateway does not take a company sign-in on this page now. Log in with a password, or ask an administrator.',
      name: 'viewerSsoReturn',
      desc: '',
      args: [],
    );
  }

  /// `Some actions will not run`
  String get viewsUnservedTitle {
    return Intl.message(
      'Some actions will not run',
      name: 'viewsUnservedTitle',
      desc: '',
      args: [],
    );
  }

  /// `The browser gets a session for this view only. These actions need the rights of a full log-in and will be refused there:\n{actions}\nTo run them, copy the link and log in on the page.`
  String viewsUnservedMessage(String actions) {
    return Intl.message(
      'The browser gets a session for this view only. These actions need the rights of a full log-in and will be refused there:\n$actions\nTo run them, copy the link and log in on the page.',
      name: 'viewsUnservedMessage',
      desc: '',
      args: [actions],
    );
  }

  /// `and {count} more`
  String viewsUnservedMore(int count) {
    return Intl.message(
      'and $count more',
      name: 'viewsUnservedMore',
      desc: '',
      args: [count],
    );
  }

  /// `Open anyway`
  String get viewsUnservedOpen {
    return Intl.message(
      'Open anyway',
      name: 'viewsUnservedOpen',
      desc: '',
      args: [],
    );
  }

  /// `This view is not available`
  String get viewerNotAvailable {
    return Intl.message(
      'This view is not available',
      name: 'viewerNotAvailable',
      desc: '',
      args: [],
    );
  }

  /// `In a browser`
  String get viewsGroupBrowser {
    return Intl.message(
      'In a browser',
      name: 'viewsGroupBrowser',
      desc: '',
      args: [],
    );
  }

  /// `Link`
  String get viewsFactLink {
    return Intl.message('Link', name: 'viewsFactLink', desc: '', args: []);
  }

  /// `Share views`
  String get viewsActShare {
    return Intl.message(
      'Share views',
      name: 'viewsActShare',
      desc: '',
      args: [],
    );
  }

  /// `Stop sharing views`
  String get viewsActShareStop {
    return Intl.message(
      'Stop sharing views',
      name: 'viewsActShareStop',
      desc: '',
      args: [],
    );
  }

  /// `Published views open in a browser on this computer. Each viewer logs in as themselves.`
  String get viewsActShareNote {
    return Intl.message(
      'Published views open in a browser on this computer. Each viewer logs in as themselves.',
      name: 'viewsActShareNote',
      desc: '',
      args: [],
    );
  }

  /// `Studio serves published views at {address} while it runs.`
  String viewsActShareOn(String address) {
    return Intl.message(
      'Studio serves published views at $address while it runs.',
      name: 'viewsActShareOn',
      desc: '',
      args: [address],
    );
  }

  /// `On. The views are served once you are logged in to a gateway.`
  String get viewsActShareWaits {
    return Intl.message(
      'On. The views are served once you are logged in to a gateway.',
      name: 'viewsActShareWaits',
      desc: '',
      args: [],
    );
  }

  /// `On, but not served: another program uses the port {port}.`
  String viewsShareBusy(int port) {
    return Intl.message(
      'On, but not served: another program uses the port $port.',
      name: 'viewsShareBusy',
      desc: '',
      args: [port],
    );
  }

  /// `On, but not served: this build of Studio has no viewer.`
  String get viewsShareNoViewer {
    return Intl.message(
      'On, but not served: this build of Studio has no viewer.',
      name: 'viewsShareNoViewer',
      desc: '',
      args: [],
    );
  }

  /// `On, but not served: the server did not start. See the log.`
  String get viewsShareFailed {
    return Intl.message(
      'On, but not served: the server did not start. See the log.',
      name: 'viewsShareFailed',
      desc: '',
      args: [],
    );
  }

  /// `Copy link`
  String get viewsActCopyLink {
    return Intl.message(
      'Copy link',
      name: 'viewsActCopyLink',
      desc: '',
      args: [],
    );
  }

  /// `The address of this view for a browser.`
  String get viewsActCopyLinkNote {
    return Intl.message(
      'The address of this view for a browser.',
      name: 'viewsActCopyLinkNote',
      desc: '',
      args: [],
    );
  }

  /// `Share views and publish the project first.`
  String get viewsActCopyLinkNothing {
    return Intl.message(
      'Share views and publish the project first.',
      name: 'viewsActCopyLinkNothing',
      desc: '',
      args: [],
    );
  }

  /// `Open to the network`
  String get viewsActShareNetwork {
    return Intl.message(
      'Open to the network',
      name: 'viewsActShareNetwork',
      desc: '',
      args: [],
    );
  }

  /// `This computer only`
  String get viewsActShareNetworkStop {
    return Intl.message(
      'This computer only',
      name: 'viewsActShareNetworkStop',
      desc: '',
      args: [],
    );
  }

  /// `Experimental. Now only a browser on this computer opens the views. Open them to other computers over HTTPS: they log in through this computer, and their browsers warn about Studio's own certificate.`
  String get viewsActShareNetworkNote {
    return Intl.message(
      'Experimental. Now only a browser on this computer opens the views. Open them to other computers over HTTPS: they log in through this computer, and their browsers warn about Studio\'s own certificate.',
      name: 'viewsActShareNetworkNote',
      desc: '',
      args: [],
    );
  }

  /// `Other computers open the views over HTTPS. Studio's certificate is its own, so a browser warns once: compare the SHA-256 fingerprint it shows with {fingerprint}`
  String viewsActShareNetworkOn(String fingerprint) {
    return Intl.message(
      'Other computers open the views over HTTPS. Studio\'s certificate is its own, so a browser warns once: compare the SHA-256 fingerprint it shows with $fingerprint',
      name: 'viewsActShareNetworkOn',
      desc: '',
      args: [fingerprint],
    );
  }

  /// `On. Other computers open the views over HTTPS once they are shared.`
  String get viewsActShareNetworkWaits {
    return Intl.message(
      'On. Other computers open the views over HTTPS once they are shared.',
      name: 'viewsActShareNetworkWaits',
      desc: '',
      args: [],
    );
  }

  /// `Change the port…`
  String get viewsActSharePort {
    return Intl.message(
      'Change the port…',
      name: 'viewsActSharePort',
      desc: '',
      args: [],
    );
  }

  /// `Shared views use the port {port}.`
  String viewsActSharePortNote(int port) {
    return Intl.message(
      'Shared views use the port $port.',
      name: 'viewsActSharePortNote',
      desc: '',
      args: [port],
    );
  }

  /// `Port of the shared views`
  String get viewsPortTitle {
    return Intl.message(
      'Port of the shared views',
      name: 'viewsPortTitle',
      desc: '',
      args: [],
    );
  }

  /// `A number from 1024 to 65535. Links copied before stop working.`
  String get viewsPortNote {
    return Intl.message(
      'A number from 1024 to 65535. Links copied before stop working.',
      name: 'viewsPortNote',
      desc: '',
      args: [],
    );
  }

  /// `Port`
  String get viewsPortLabel {
    return Intl.message('Port', name: 'viewsPortLabel', desc: '', args: []);
  }

  /// `Change`
  String get viewsPortConfirm {
    return Intl.message('Change', name: 'viewsPortConfirm', desc: '', args: []);
  }

  /// `Other computers open the views over HTTPS with a certificate of the site. A computer that trusts the site's CA shows no warning: see Viewer server.`
  String get viewsActShareNetworkSite {
    return Intl.message(
      'Other computers open the views over HTTPS with a certificate of the site. A computer that trusts the site\'s CA shows no warning: see Viewer server.',
      name: 'viewsActShareNetworkSite',
      desc: '',
      args: [],
    );
  }

  /// `Viewer server…`
  String get viewsActServer {
    return Intl.message(
      'Viewer server…',
      name: 'viewsActServer',
      desc: '',
      args: [],
    );
  }

  /// `The gateway does not know this computer. Registered, it gets a certificate of the site, and the gateway counts each viewer by their own address.`
  String get viewsActServerNone {
    return Intl.message(
      'The gateway does not know this computer. Registered, it gets a certificate of the site, and the gateway counts each viewer by their own address.',
      name: 'viewsActServerNone',
      desc: '',
      args: [],
    );
  }

  /// `The gateway knows this computer.`
  String get viewsActServerGood {
    return Intl.message(
      'The gateway knows this computer.',
      name: 'viewsActServerGood',
      desc: '',
      args: [],
    );
  }

  /// `The record of this computer is disabled.`
  String get viewsActServerOff {
    return Intl.message(
      'The record of this computer is disabled.',
      name: 'viewsActServerOff',
      desc: '',
      args: [],
    );
  }

  /// `The record of this computer needs attention.`
  String get viewsActServerTrouble {
    return Intl.message(
      'The record of this computer needs attention.',
      name: 'viewsActServerTrouble',
      desc: '',
      args: [],
    );
  }

  /// `Viewer server`
  String get viewerServerTitle {
    return Intl.message(
      'Viewer server',
      name: 'viewerServerTitle',
      desc: '',
      args: [],
    );
  }

  /// `What the gateway of {site} knows of this computer as a server of views.`
  String viewerServerNote(String site) {
    return Intl.message(
      'What the gateway of $site knows of this computer as a server of views.',
      name: 'viewerServerNote',
      desc: '',
      args: [site],
    );
  }

  /// `The gateway does not know this computer. An administrator of {site} can register it here: they log in to Studio on this computer and open this window. Until then the views use the certificate Studio made itself.`
  String viewerServerAskAdmin(String site) {
    return Intl.message(
      'The gateway does not know this computer. An administrator of $site can register it here: they log in to Studio on this computer and open this window. Until then the views use the certificate Studio made itself.',
      name: 'viewerServerAskAdmin',
      desc: '',
      args: [site],
    );
  }

  /// `Only an administrator of {site} can change or remove the record.`
  String viewerServerChangeAdmin(String site) {
    return Intl.message(
      'Only an administrator of $site can change or remove the record.',
      name: 'viewerServerChangeAdmin',
      desc: '',
      args: [site],
    );
  }

  /// `Name`
  String get viewerServerName {
    return Intl.message('Name', name: 'viewerServerName', desc: '', args: []);
  }

  /// `Names and addresses`
  String get viewerServerNames {
    return Intl.message(
      'Names and addresses',
      name: 'viewerServerNames',
      desc: '',
      args: [],
    );
  }

  /// `Other computers open the views at these names and addresses, on the port {port}. The certificate stands for them. They cannot be changed later: a change makes a new record. Separate them with commas.`
  String viewerServerNamesNote(int port) {
    return Intl.message(
      'Other computers open the views at these names and addresses, on the port $port. The certificate stands for them. They cannot be changed later: a change makes a new record. Separate them with commas.',
      name: 'viewerServerNamesNote',
      desc: '',
      args: [port],
    );
  }

  /// `Name at least one address or name of this computer.`
  String get viewerServerNamesNone {
    return Intl.message(
      'Name at least one address or name of this computer.',
      name: 'viewerServerNamesNone',
      desc: '',
      args: [],
    );
  }

  /// `At most {most} names.`
  String viewerServerNamesMany(int most) {
    return Intl.message(
      'At most $most names.',
      name: 'viewerServerNamesMany',
      desc: '',
      args: [most],
    );
  }

  /// `{name} is not an IPv4 address or a name of a computer.`
  String viewerServerNamesBad(String name) {
    return Intl.message(
      '$name is not an IPv4 address or a name of a computer.',
      name: 'viewerServerNamesBad',
      desc: '',
      args: [name],
    );
  }

  /// `The new record replaces the one the gateway has now.`
  String get viewerServerReplaces {
    return Intl.message(
      'The new record replaces the one the gateway has now.',
      name: 'viewerServerReplaces',
      desc: '',
      args: [],
    );
  }

  /// `Register`
  String get viewerServerRegister {
    return Intl.message(
      'Register',
      name: 'viewerServerRegister',
      desc: '',
      args: [],
    );
  }

  /// `Register again…`
  String get viewerServerAgain {
    return Intl.message(
      'Register again…',
      name: 'viewerServerAgain',
      desc: '',
      args: [],
    );
  }

  /// `Enable`
  String get viewerServerEnable {
    return Intl.message(
      'Enable',
      name: 'viewerServerEnable',
      desc: '',
      args: [],
    );
  }

  /// `Disable`
  String get viewerServerDisable {
    return Intl.message(
      'Disable',
      name: 'viewerServerDisable',
      desc: '',
      args: [],
    );
  }

  /// `Remove…`
  String get viewerServerRemove {
    return Intl.message(
      'Remove…',
      name: 'viewerServerRemove',
      desc: '',
      args: [],
    );
  }

  /// `Save the CA certificate…`
  String get viewerServerSaveCa {
    return Intl.message(
      'Save the CA certificate…',
      name: 'viewerServerSaveCa',
      desc: '',
      args: [],
    );
  }

  /// `Certificate until`
  String get viewerServerUntil {
    return Intl.message(
      'Certificate until',
      name: 'viewerServerUntil',
      desc: '',
      args: [],
    );
  }

  /// `CA, SHA-256`
  String get viewerServerCa {
    return Intl.message(
      'CA, SHA-256',
      name: 'viewerServerCa',
      desc: '',
      args: [],
    );
  }

  /// `Install the CA certificate on the computers of the viewers, and compare its SHA-256 there. Their browsers then open the views with no warning. Studio renews the certificate of this computer itself while somebody is logged in.`
  String get viewerServerCaNote {
    return Intl.message(
      'Install the CA certificate on the computers of the viewers, and compare its SHA-256 there. Their browsers then open the views with no warning. Studio renews the certificate of this computer itself while somebody is logged in.',
      name: 'viewerServerCaNote',
      desc: '',
      args: [],
    );
  }

  /// `The gateway knows this computer, and the views use a certificate of the site.`
  String get viewerServerGood {
    return Intl.message(
      'The gateway knows this computer, and the views use a certificate of the site.',
      name: 'viewerServerGood',
      desc: '',
      args: [],
    );
  }

  /// `The gateway knows this computer. The views are not open to the network now.`
  String get viewerServerLocal {
    return Intl.message(
      'The gateway knows this computer. The views are not open to the network now.',
      name: 'viewerServerLocal',
      desc: '',
      args: [],
    );
  }

  /// `The record is disabled. Other computers get the certificate Studio made itself.`
  String get viewerServerDisabled {
    return Intl.message(
      'The record is disabled. Other computers get the certificate Studio made itself.',
      name: 'viewerServerDisabled',
      desc: '',
      args: [],
    );
  }

  /// `The gateway has this record no more, or it is disabled there. Other computers get the certificate Studio made itself. Register this computer again.`
  String get viewerServerRefused {
    return Intl.message(
      'The gateway has this record no more, or it is disabled there. Other computers get the certificate Studio made itself. Register this computer again.',
      name: 'viewerServerRefused',
      desc: '',
      args: [],
    );
  }

  /// `The certificate ended on {date}. Other computers get the certificate Studio made itself. Register this computer again.`
  String viewerServerExpired(String date) {
    return Intl.message(
      'The certificate ended on $date. Other computers get the certificate Studio made itself. Register this computer again.',
      name: 'viewerServerExpired',
      desc: '',
      args: [date],
    );
  }

  /// `The gateway no longer accepts {name}, so it does not renew the certificate. It is good until {date}. Register this computer again without that name.`
  String viewerServerNameRefused(String name, String date) {
    return Intl.message(
      'The gateway no longer accepts $name, so it does not renew the certificate. It is good until $date. Register this computer again without that name.',
      name: 'viewerServerNameRefused',
      desc: '',
      args: [name, date],
    );
  }

  /// `This computer has other addresses now than the record names. Register it again with its addresses.`
  String get viewerServerMoved {
    return Intl.message(
      'This computer has other addresses now than the record names. Register it again with its addresses.',
      name: 'viewerServerMoved',
      desc: '',
      args: [],
    );
  }

  /// `The views use the port {port}, the record names {was}. Company sign-in does not come back to the views. Use the port {was} again, or register this computer again.`
  String viewerServerPortMoved(int port, int was) {
    return Intl.message(
      'The views use the port $port, the record names $was. Company sign-in does not come back to the views. Use the port $was again, or register this computer again.',
      name: 'viewerServerPortMoved',
      desc: '',
      args: [port, was],
    );
  }

  /// `Remove this viewer server?`
  String get viewerServerRemoveTitle {
    return Intl.message(
      'Remove this viewer server?',
      name: 'viewerServerRemoveTitle',
      desc: '',
      args: [],
    );
  }

  /// `The gateway forgets this computer, and its certificate and key are deleted here. Other computers then get the certificate Studio made itself. Links copied before may stop working.`
  String get viewerServerRemoveMessage {
    return Intl.message(
      'The gateway forgets this computer, and its certificate and key are deleted here. Other computers then get the certificate Studio made itself. Links copied before may stop working.',
      name: 'viewerServerRemoveMessage',
      desc: '',
      args: [],
    );
  }

  /// `CA certificate saved to {path}`
  String sysCaSaved(String path) {
    return Intl.message(
      'CA certificate saved to $path',
      name: 'sysCaSaved',
      desc: '',
      args: [path],
    );
  }

  /// `The CA certificate was not saved`
  String get sysCaNotSaved {
    return Intl.message(
      'The CA certificate was not saved',
      name: 'sysCaNotSaved',
      desc: '',
      args: [],
    );
  }

  /// `Open in browser`
  String get viewsActOpenBrowser {
    return Intl.message(
      'Open in browser',
      name: 'viewsActOpenBrowser',
      desc: '',
      args: [],
    );
  }

  /// `Opens this view in the browser of this computer without another log-in. A gateway that can gives the browser a session for this view only, an older one gets yours. The link works once, for a minute.`
  String get viewsActOpenBrowserNote {
    return Intl.message(
      'Opens this view in the browser of this computer without another log-in. A gateway that can gives the browser a session for this view only, an older one gets yours. The link works once, for a minute.',
      name: 'viewsActOpenBrowserNote',
      desc: '',
      args: [],
    );
  }

  /// `{site} does not answer. Shown: the last it answered, {ago}.`
  String staleAway(Object site, Object ago) {
    return Intl.message(
      '$site does not answer. Shown: the last it answered, $ago.',
      name: 'staleAway',
      desc: '',
      args: [site, ago],
    );
  }

  /// `{site} does not answer. Shown: the last it answered.`
  String staleAwayNoAge(Object site) {
    return Intl.message(
      '$site does not answer. Shown: the last it answered.',
      name: 'staleAwayNoAge',
      desc: '',
      args: [site],
    );
  }

  /// `Shown: the answers of {site} kept {ago}. Reading them again…`
  String staleCached(Object site, Object ago) {
    return Intl.message(
      'Shown: the answers of $site kept $ago. Reading them again…',
      name: 'staleCached',
      desc: '',
      args: [site, ago],
    );
  }

  /// `unknown`
  String get stateUnknown {
    return Intl.message('unknown', name: 'stateUnknown', desc: '', args: []);
  }

  /// `Progress`
  String get colProgress {
    return Intl.message('Progress', name: 'colProgress', desc: '', args: []);
  }

  /// `Pipeline`
  String get flowPipeline {
    return Intl.message('Pipeline', name: 'flowPipeline', desc: '', args: []);
  }

  /// `Pending`
  String get flowStepPending {
    return Intl.message('Pending', name: 'flowStepPending', desc: '', args: []);
  }

  /// `Running`
  String get flowStepRunning {
    return Intl.message('Running', name: 'flowStepRunning', desc: '', args: []);
  }

  /// `Done`
  String get flowStepDone {
    return Intl.message('Done', name: 'flowStepDone', desc: '', args: []);
  }

  /// `Failed`
  String get flowStepFailed {
    return Intl.message('Failed', name: 'flowStepFailed', desc: '', args: []);
  }

  /// `Cancelled`
  String get flowStepCancelled {
    return Intl.message(
      'Cancelled',
      name: 'flowStepCancelled',
      desc: '',
      args: [],
    );
  }

  /// `Not run yet`
  String get flowRunIdle {
    return Intl.message('Not run yet', name: 'flowRunIdle', desc: '', args: []);
  }

  /// `Run {n}`
  String flowRunNumber(Object n) {
    return Intl.message('Run $n', name: 'flowRunNumber', desc: '', args: [n]);
  }

  /// `Row {row}`
  String flowRow(int row) {
    return Intl.message('Row $row', name: 'flowRow', desc: '', args: [row]);
  }

  /// `Row {row} · {label}`
  String flowRowLabelled(int row, String label) {
    return Intl.message(
      'Row $row · $label',
      name: 'flowRowLabelled',
      desc: '',
      args: [row, label],
    );
  }

  /// `Open a row`
  String get openRepeatRow {
    return Intl.message(
      'Open a row',
      name: 'openRepeatRow',
      desc: '',
      args: [],
    );
  }

  /// `Previous row`
  String get rowBarPrevious {
    return Intl.message(
      'Previous row',
      name: 'rowBarPrevious',
      desc: '',
      args: [],
    );
  }

  /// `Next row`
  String get rowBarNext {
    return Intl.message('Next row', name: 'rowBarNext', desc: '', args: []);
  }

  /// `Row number, from 0: press Enter to show it`
  String get rowBarNumber {
    return Intl.message(
      'Row number, from 0: press Enter to show it',
      name: 'rowBarNumber',
      desc: '',
      args: [],
    );
  }

  /// `of {count}`
  String rowBarOf(int count) {
    return Intl.message('of $count', name: 'rowBarOf', desc: '', args: [count]);
  }

  /// `Running`
  String get rowBarRunning {
    return Intl.message('Running', name: 'rowBarRunning', desc: '', args: []);
  }

  /// `No instance runs at this row`
  String get rowBarStopped {
    return Intl.message(
      'No instance runs at this row',
      name: 'rowBarStopped',
      desc: '',
      args: [],
    );
  }

  /// `Waiting for live values`
  String get rowBarWaiting {
    return Intl.message(
      'Waiting for live values',
      name: 'rowBarWaiting',
      desc: '',
      args: [],
    );
  }

  /// `This broker does not show the values of one row`
  String get rowBarUnseen {
    return Intl.message(
      'This broker does not show the values of one row',
      name: 'rowBarUnseen',
      desc: '',
      args: [],
    );
  }

  /// `An edit here changes the block for every row`
  String get rowBarEditsAll {
    return Intl.message(
      'An edit here changes the block for every row',
      name: 'rowBarEditsAll',
      desc: '',
      args: [],
    );
  }

  /// `Open the block as this row runs it`
  String get pipelineOpenRow {
    return Intl.message(
      'Open the block as this row runs it',
      name: 'pipelineOpenRow',
      desc: '',
      args: [],
    );
  }

  /// `{done} of {total}`
  String flowStepCount(Object done, Object total) {
    return Intl.message(
      '$done of $total',
      name: 'flowStepCount',
      desc: '',
      args: [done, total],
    );
  }

  /// `{n} failed`
  String flowStepFailedCount(Object n) {
    return Intl.message(
      '$n failed',
      name: 'flowStepFailedCount',
      desc: '',
      args: [n],
    );
  }

  /// `{n, plural, =1{1 step} other{{n} steps}}`
  String flowStepsCount(num n) {
    return Intl.plural(
      n,
      one: '1 step',
      other: '$n steps',
      name: 'flowStepsCount',
      desc: '',
      args: [n],
    );
  }

  /// `Pipeline`
  String get flowPipelineOpen {
    return Intl.message(
      'Pipeline',
      name: 'flowPipelineOpen',
      desc: '',
      args: [],
    );
  }

  /// `This flow has no steps`
  String get flowPipelineNone {
    return Intl.message(
      'This flow has no steps',
      name: 'flowPipelineNone',
      desc: '',
      args: [],
    );
  }

  /// `Click a step to select its block on the canvas · earlier runs are in the broker log`
  String get flowPipelineHint {
    return Intl.message(
      'Click a step to select its block on the canvas · earlier runs are in the broker log',
      name: 'flowPipelineHint',
      desc: '',
      args: [],
    );
  }

  /// `Each`
  String get eachTitle {
    return Intl.message('Each', name: 'eachTitle', desc: '', args: []);
  }

  /// `Makes this block once per item of a list: one copy for each site, device or line.`
  String get eachOffNote {
    return Intl.message(
      'Makes this block once per item of a list: one copy for each site, device or line.',
      name: 'eachOffNote',
      desc: '',
      args: [],
    );
  }

  /// `One copy per item. The number of a copy is the place of its item in the list, from 0. When you move an item, its wires move with it.`
  String get eachOnNote {
    return Intl.message(
      'One copy per item. The number of a copy is the place of its item in the list, from 0. When you move an item, its wires move with it.',
      name: 'eachOnNote',
      desc: '',
      args: [],
    );
  }

  /// `Inside the block, write {mark} as a whole segment of the path of an action or set block: each copy puts its item there.`
  String eachItemNote(String mark) {
    return Intl.message(
      'Inside the block, write $mark as a whole segment of the path of an action or set block: each copy puts its item there.',
      name: 'eachItemNote',
      desc: '',
      args: [mark],
    );
  }

  /// `No items yet: no copy is made`
  String get eachEmpty {
    return Intl.message(
      'No items yet: no copy is made',
      name: 'eachEmpty',
      desc: '',
      args: [],
    );
  }

  /// `Add items, one per line`
  String get eachAddHint {
    return Intl.message(
      'Add items, one per line',
      name: 'eachAddHint',
      desc: '',
      args: [],
    );
  }

  /// `Add`
  String get eachAdd {
    return Intl.message('Add', name: 'eachAdd', desc: '', args: []);
  }

  /// `Move up: its wires move with it`
  String get eachMoveUp {
    return Intl.message(
      'Move up: its wires move with it',
      name: 'eachMoveUp',
      desc: '',
      args: [],
    );
  }

  /// `Move down: its wires move with it`
  String get eachMoveDown {
    return Intl.message(
      'Move down: its wires move with it',
      name: 'eachMoveDown',
      desc: '',
      args: [],
    );
  }

  /// `Remove this item and the wires of its copy`
  String get eachRemove {
    return Intl.message(
      'Remove this item and the wires of its copy',
      name: 'eachRemove',
      desc: '',
      args: [],
    );
  }

  /// `{n, plural, =1{1 copy} other{{n} copies}}`
  String eachCopies(int n) {
    return Intl.plural(
      n,
      one: '1 copy',
      other: '$n copies',
      name: 'eachCopies',
      desc: '',
      args: [n],
    );
  }

  /// `{n} items: at most {max}`
  String eachTooMany(int n, int max) {
    return Intl.message(
      '$n items: at most $max',
      name: 'eachTooMany',
      desc: '',
      args: [n, max],
    );
  }

  /// `An item cannot be empty`
  String get eachItemEmpty {
    return Intl.message(
      'An item cannot be empty',
      name: 'eachItemEmpty',
      desc: '',
      args: [],
    );
  }

  /// `An item cannot start with ~`
  String get eachItemReserved {
    return Intl.message(
      'An item cannot start with ~',
      name: 'eachItemReserved',
      desc: '',
      args: [],
    );
  }

  /// `Only letters, digits, _ - and . : an item is one segment of a key`
  String get eachItemIllegal {
    return Intl.message(
      'Only letters, digits, _ - and . : an item is one segment of a key',
      name: 'eachItemIllegal',
      desc: '',
      args: [],
    );
  }

  /// `Longer than {max} bytes`
  String eachItemLong(int max) {
    return Intl.message(
      'Longer than $max bytes',
      name: 'eachItemLong',
      desc: '',
      args: [max],
    );
  }

  /// `This item is in the list twice`
  String get eachItemTwice {
    return Intl.message(
      'This item is in the list twice',
      name: 'eachItemTwice',
      desc: '',
      args: [],
    );
  }

  /// `Item goes to input`
  String get eachInput {
    return Intl.message(
      'Item goes to input',
      name: 'eachInput',
      desc: '',
      args: [],
    );
  }

  /// `None`
  String get eachInputNone {
    return Intl.message('None', name: 'eachInputNone', desc: '', args: []);
  }

  /// `This input of the block gets the item as its constant in each copy.`
  String get eachInputNote {
    return Intl.message(
      'This input of the block gets the item as its constant in each copy.',
      name: 'eachInputNote',
      desc: '',
      args: [],
    );
  }

  /// `The block has no input {name}`
  String eachInputMissing(String name) {
    return Intl.message(
      'The block has no input $name',
      name: 'eachInputMissing',
      desc: '',
      args: [name],
    );
  }

  /// `{name} is read-only: only the inside of the block sets it`
  String eachInputReadOnly(String name) {
    return Intl.message(
      '$name is read-only: only the inside of the block sets it',
      name: 'eachInputReadOnly',
      desc: '',
      args: [name],
    );
  }

  /// `{name} has a constant in this instance too: clear it first`
  String eachInputInValues(String name) {
    return Intl.message(
      '$name has a constant in this instance too: clear it first',
      name: 'eachInputInValues',
      desc: '',
      args: [name],
    );
  }

  /// `This block is used inside a copy of another list. An instance here cannot have a list of its own.`
  String get eachNested {
    return Intl.message(
      'This block is used inside a copy of another list. An instance here cannot have a list of its own.',
      name: 'eachNested',
      desc: '',
      args: [],
    );
  }

  /// `A repeat runs this block. An instance here cannot have a list.`
  String get eachInRepeat {
    return Intl.message(
      'A repeat runs this block. An instance here cannot have a list.',
      name: 'eachInRepeat',
      desc: '',
      args: [],
    );
  }

  /// `{n, plural, =1{1 wire names a copy that is not in the list} other{{n} wires name a copy that is not in the list}}`
  String eachDangling(int n) {
    return Intl.plural(
      n,
      one: '1 wire names a copy that is not in the list',
      other: '$n wires name a copy that is not in the list',
      name: 'eachDangling',
      desc: '',
      args: [n],
    );
  }

  /// `Remove them`
  String get eachDropWires {
    return Intl.message(
      'Remove them',
      name: 'eachDropWires',
      desc: '',
      args: [],
    );
  }

  /// `{n, plural, =1{Made once per item: 1 copy} other{Made once per item: {n} copies}}`
  String eachCountTip(int n) {
    return Intl.plural(
      n,
      one: 'Made once per item: 1 copy',
      other: 'Made once per item: $n copies',
      name: 'eachCountTip',
      desc: '',
      args: [n],
    );
  }

  /// `{copy} · {item}`
  String eachCopyShown(int copy, String item) {
    return Intl.message(
      '$copy · $item',
      name: 'eachCopyShown',
      desc: '',
      args: [copy, item],
    );
  }

  /// `No items`
  String get eachNoCopies {
    return Intl.message('No items', name: 'eachNoCopies', desc: '', args: []);
  }

  /// `Show the copy before`
  String get eachCopyPrevious {
    return Intl.message(
      'Show the copy before',
      name: 'eachCopyPrevious',
      desc: '',
      args: [],
    );
  }

  /// `Show the next copy`
  String get eachCopyNext {
    return Intl.message(
      'Show the next copy',
      name: 'eachCopyNext',
      desc: '',
      args: [],
    );
  }

  /// `The block shows this copy: the values of its outputs. A wire you draw from an output reads this copy.`
  String get eachCopyTip {
    return Intl.message(
      'The block shows this copy: the values of its outputs. A wire you draw from an output reads this copy.',
      name: 'eachCopyTip',
      desc: '',
      args: [],
    );
  }

  /// `This wire names copy {copy}, which is not in the list`
  String eachWireDangling(int copy) {
    return Intl.message(
      'This wire names copy $copy, which is not in the list',
      name: 'eachWireDangling',
      desc: '',
      args: [copy],
    );
  }

  /// `One of several wires into this input: drag it to another input, or off to unbind it; a double click unbinds it`
  String get wireCopyNote {
    return Intl.message(
      'One of several wires into this input: drag it to another input, or off to unbind it; a double click unbinds it',
      name: 'wireCopyNote',
      desc: '',
      args: [],
    );
  }

  /// `Copy {copy}`
  String flowCopy(int copy) {
    return Intl.message('Copy $copy', name: 'flowCopy', desc: '', args: [copy]);
  }

  /// `Copy {copy} · {label}`
  String flowCopyLabelled(int copy, String label) {
    return Intl.message(
      'Copy $copy · $label',
      name: 'flowCopyLabelled',
      desc: '',
      args: [copy, label],
    );
  }

  /// `Open the block as this copy runs it`
  String get pipelineOpenCopy {
    return Intl.message(
      'Open the block as this copy runs it',
      name: 'pipelineOpenCopy',
      desc: '',
      args: [],
    );
  }

  /// `Previous copy`
  String get rowBarPreviousCopy {
    return Intl.message(
      'Previous copy',
      name: 'rowBarPreviousCopy',
      desc: '',
      args: [],
    );
  }

  /// `Next copy`
  String get rowBarNextCopy {
    return Intl.message(
      'Next copy',
      name: 'rowBarNextCopy',
      desc: '',
      args: [],
    );
  }

  /// `Copy number, from 0: press Enter to show it`
  String get rowBarNumberCopy {
    return Intl.message(
      'Copy number, from 0: press Enter to show it',
      name: 'rowBarNumberCopy',
      desc: '',
      args: [],
    );
  }

  /// `The list has no copy with this number`
  String get rowBarStoppedCopy {
    return Intl.message(
      'The list has no copy with this number',
      name: 'rowBarStoppedCopy',
      desc: '',
      args: [],
    );
  }

  /// `An edit here changes the block for every copy`
  String get rowBarEditsAllCopies {
    return Intl.message(
      'An edit here changes the block for every copy',
      name: 'rowBarEditsAllCopies',
      desc: '',
      args: [],
    );
  }

  /// `between`
  String get condOpBetween {
    return Intl.message('between', name: 'condOpBetween', desc: '', args: []);
  }

  /// `equals`
  String get condOpEquals {
    return Intl.message('equals', name: 'condOpEquals', desc: '', args: []);
  }

  /// `contains`
  String get condOpContains {
    return Intl.message('contains', name: 'condOpContains', desc: '', args: []);
  }

  /// `starts with`
  String get condOpStartsWith {
    return Intl.message(
      'starts with',
      name: 'condOpStartsWith',
      desc: '',
      args: [],
    );
  }

  /// `ends with`
  String get condOpEndsWith {
    return Intl.message(
      'ends with',
      name: 'condOpEndsWith',
      desc: '',
      args: [],
    );
  }

  /// `matches pattern`
  String get condOpMatches {
    return Intl.message(
      'matches pattern',
      name: 'condOpMatches',
      desc: '',
      args: [],
    );
  }

  /// `is one of`
  String get condOpOneOf {
    return Intl.message('is one of', name: 'condOpOneOf', desc: '', args: []);
  }

  /// `is true`
  String get condOpIsTrue {
    return Intl.message('is true', name: 'condOpIsTrue', desc: '', args: []);
  }

  /// `is false`
  String get condOpIsFalse {
    return Intl.message('is false', name: 'condOpIsFalse', desc: '', args: []);
  }

  /// `is empty`
  String get condOpIsEmpty {
    return Intl.message('is empty', name: 'condOpIsEmpty', desc: '', args: []);
  }

  /// `has a value`
  String get condOpHasValue {
    return Intl.message(
      'has a value',
      name: 'condOpHasValue',
      desc: '',
      args: [],
    );
  }

  /// `before`
  String get condOpBefore {
    return Intl.message('before', name: 'condOpBefore', desc: '', args: []);
  }

  /// `after`
  String get condOpAfter {
    return Intl.message('after', name: 'condOpAfter', desc: '', args: []);
  }

  /// `{op} (does not suit this column)`
  String condOpUnsuited(String op) {
    return Intl.message(
      '$op (does not suit this column)',
      name: 'condOpUnsuited',
      desc: '',
      args: [op],
    );
  }

  /// `Match all`
  String get condMatchAll {
    return Intl.message('Match all', name: 'condMatchAll', desc: '', args: []);
  }

  /// `Match any`
  String get condMatchAny {
    return Intl.message('Match any', name: 'condMatchAny', desc: '', args: []);
  }

  /// `Keep them`
  String get condModeKeep {
    return Intl.message('Keep them', name: 'condModeKeep', desc: '', args: []);
  }

  /// `Remove them`
  String get condModeRemove {
    return Intl.message(
      'Remove them',
      name: 'condModeRemove',
      desc: '',
      args: [],
    );
  }

  /// `From`
  String get condLow {
    return Intl.message('From', name: 'condLow', desc: '', args: []);
  }

  /// `To`
  String get condHigh {
    return Intl.message('To', name: 'condHigh', desc: '', args: []);
  }

  /// `Between takes two numbers. The broker refuses this value.`
  String get condPairBad {
    return Intl.message(
      'Between takes two numbers. The broker refuses this value.',
      name: 'condPairBad',
      desc: '',
      args: [],
    );
  }

  /// `New item, Enter`
  String get condItemAdd {
    return Intl.message(
      'New item, Enter',
      name: 'condItemAdd',
      desc: '',
      args: [],
    );
  }

  /// `Remove the item`
  String get condItemRemove {
    return Intl.message(
      'Remove the item',
      name: 'condItemRemove',
      desc: '',
      args: [],
    );
  }

  /// `password {days, plural, one{every day} other{every {days} days}}`
  String securityPolicyPassword(num days) {
    return Intl.message(
      'password ${Intl.plural(days, one: 'every day', other: 'every $days days')}',
      name: 'securityPolicyPassword',
      desc: '',
      args: [days],
    );
  }

  /// `sign-in with {label} {days, plural, one{every day} other{every {days} days}}`
  String securityPolicySignIn(Object label, num days) {
    return Intl.message(
      'sign-in with $label ${Intl.plural(days, one: 'every day', other: 'every $days days')}',
      name: 'securityPolicySignIn',
      desc: '',
      args: [label, days],
    );
  }

  /// `a fresh sign-in with {label} from time to time`
  String securityPolicySignInNoDays(Object label) {
    return Intl.message(
      'a fresh sign-in with $label from time to time',
      name: 'securityPolicySignInNoDays',
      desc: '',
      args: [label],
    );
  }

  /// `a fresh sign-in from time to time`
  String get securityPolicyFresh {
    return Intl.message(
      'a fresh sign-in from time to time',
      name: 'securityPolicyFresh',
      desc: '',
      args: [],
    );
  }

  /// `{site} asks for a sign-in with {label} {days, plural, one{once a day} other{once every {days} days}}.`
  String unlockFactSignIn(Object site, Object label, num days) {
    return Intl.message(
      '$site asks for a sign-in with $label ${Intl.plural(days, one: 'once a day', other: 'once every $days days')}.',
      name: 'unlockFactSignIn',
      desc: '',
      args: [site, label, days],
    );
  }

  /// `{site} asks for a fresh sign-in with {label} from time to time.`
  String unlockFactSignInNoDays(Object site, Object label) {
    return Intl.message(
      '$site asks for a fresh sign-in with $label from time to time.',
      name: 'unlockFactSignInNoDays',
      desc: '',
      args: [site, label],
    );
  }

  /// `{site} asks for a fresh sign-in from time to time.`
  String unlockFactFresh(Object site) {
    return Intl.message(
      '$site asks for a fresh sign-in from time to time.',
      name: 'unlockFactFresh',
      desc: '',
      args: [site],
    );
  }

  /// `{site} asks for a sign-in with {label} {days, plural, one{every day} other{every {days} days}}`
  String unlockDueCompanyDaysTitle(Object site, Object label, num days) {
    return Intl.message(
      '$site asks for a sign-in with $label ${Intl.plural(days, one: 'every day', other: 'every $days days')}',
      name: 'unlockDueCompanyDaysTitle',
      desc: '',
      args: [site, label, days],
    );
  }

  /// `It was {days, plural, one{{days} day} other{{days} days}} since the last sign-in with {label} here. {name} works again after the sign-in.`
  String unlockDueSsoDaysNext(num days, Object label, Object name) {
    return Intl.message(
      'It was ${Intl.plural(days, one: '$days day', other: '$days days')} since the last sign-in with $label here. $name works again after the sign-in.',
      name: 'unlockDueSsoDaysNext',
      desc: '',
      args: [days, label, name],
    );
  }

  /// `It was {days, plural, one{{days} day} other{{days} days}} since the last sign-in with {label} here. Log in with the password; {name} works again after this login.`
  String unlockDueDirDaysNext(num days, Object label, Object name) {
    return Intl.message(
      'It was ${Intl.plural(days, one: '$days day', other: '$days days')} since the last sign-in with $label here. Log in with the password; $name works again after this login.',
      name: 'unlockDueDirDaysNext',
      desc: '',
      args: [days, label, name],
    );
  }

  /// `{site} asks for a fresh sign-in`
  String unlockDuePlainTitle(Object site) {
    return Intl.message(
      '$site asks for a fresh sign-in',
      name: 'unlockDuePlainTitle',
      desc: '',
      args: [site],
    );
  }

  /// `{name} works again after this login.`
  String unlockDuePlainText(Object name) {
    return Intl.message(
      '$name works again after this login.',
      name: 'unlockDuePlainText',
      desc: '',
      args: [name],
    );
  }

  /// `Opening the sign-in page of {label}…`
  String lockSsoStarting(Object label) {
    return Intl.message(
      'Opening the sign-in page of $label…',
      name: 'lockSsoStarting',
      desc: '',
      args: [label],
    );
  }

  /// `Finish signing in with {label} in your browser. Studio unlocks when the browser comes back.`
  String lockSsoWaiting(Object label) {
    return Intl.message(
      'Finish signing in with $label in your browser. Studio unlocks when the browser comes back.',
      name: 'lockSsoWaiting',
      desc: '',
      args: [label],
    );
  }

  /// `{count, plural, =1{{labels} needs a newer WYRM Studio.} other{{labels} need a newer WYRM Studio.}}`
  String signInNewer(num count, Object labels) {
    return Intl.plural(
      count,
      one: '$labels needs a newer WYRM Studio.',
      other: '$labels need a newer WYRM Studio.',
      name: 'signInNewer',
      desc: '',
      args: [count, labels],
    );
  }

  /// `The page {page} does not take this parameter: it must be a node under the one the page names.`
  String viewsResultBadParam(String page) {
    return Intl.message(
      'The page $page does not take this parameter: it must be a node under the one the page names.',
      name: 'viewsResultBadParam',
      desc: '',
      args: [page],
    );
  }

  /// `The page {file} asks to set {key} to {value}.`
  String artifactAskSet(String file, String key, String value) {
    return Intl.message(
      'The page $file asks to set $key to $value.',
      name: 'artifactAskSet',
      desc: '',
      args: [file, key, value],
    );
  }

  /// `The page {file} asks to run {action} on {key} with {args}.`
  String artifactAskRun(String file, String action, String key, String args) {
    return Intl.message(
      'The page $file asks to run $action on $key with $args.',
      name: 'artifactAskRun',
      desc: '',
      args: [file, action, key, args],
    );
  }

  /// `HTML page {file}`
  String artifactLabel(String file) {
    return Intl.message(
      'HTML page $file',
      name: 'artifactLabel',
      desc: '',
      args: [file],
    );
  }

  /// `An HTML page. It runs in the preview, not in the builder.`
  String get artifactInBuilder {
    return Intl.message(
      'An HTML page. It runs in the preview, not in the builder.',
      name: 'artifactInBuilder',
      desc: '',
      args: [],
    );
  }

  /// `The project has no such file.`
  String get artifactNoFile {
    return Intl.message(
      'The project has no such file.',
      name: 'artifactNoFile',
      desc: '',
      args: [],
    );
  }

  /// `This file is not drawn: it uses what a page may not.`
  String get artifactRefused {
    return Intl.message(
      'This file is not drawn: it uses what a page may not.',
      name: 'artifactRefused',
      desc: '',
      args: [],
    );
  }

  /// `This page opens in Studio on a computer.`
  String get artifactStudioOnly {
    return Intl.message(
      'This page opens in Studio on a computer.',
      name: 'artifactStudioOnly',
      desc: '',
      args: [],
    );
  }

  /// `HTML pages are not available here yet.`
  String get artifactUnavailable {
    return Intl.message(
      'HTML pages are not available here yet.',
      name: 'artifactUnavailable',
      desc: '',
      args: [],
    );
  }

  /// `HTML pages need macOS 14 or newer.`
  String get artifactNotLocked {
    return Intl.message(
      'HTML pages need macOS 14 or newer.',
      name: 'artifactNotLocked',
      desc: '',
      args: [],
    );
  }

  /// `Not started: at most six HTML pages run at a time.`
  String get artifactNoRoom {
    return Intl.message(
      'Not started: at most six HTML pages run at a time.',
      name: 'artifactNoRoom',
      desc: '',
      args: [],
    );
  }

  /// `Stopped: the page sent too many requests.`
  String get artifactFlood {
    return Intl.message(
      'Stopped: the page sent too many requests.',
      name: 'artifactFlood',
      desc: '',
      args: [],
    );
  }

  /// `Stopped: the page tried to leave its place.`
  String get artifactLeft {
    return Intl.message(
      'Stopped: the page tried to leave its place.',
      name: 'artifactLeft',
      desc: '',
      args: [],
    );
  }

  /// `Stopped: the session ended.`
  String get artifactEnded {
    return Intl.message(
      'Stopped: the session ended.',
      name: 'artifactEnded',
      desc: '',
      args: [],
    );
  }

  /// `Start again`
  String get artifactReload {
    return Intl.message(
      'Start again',
      name: 'artifactReload',
      desc: '',
      args: [],
    );
  }

  /// `HTML pages in a browser too`
  String get viewsArtifactsInBrowser {
    return Intl.message(
      'HTML pages in a browser too',
      name: 'viewsArtifactsInBrowser',
      desc: '',
      args: [],
    );
  }

  /// `On: the view's HTML pages open in the viewer too. Off: only in Studio on a computer. In a browser the code of a page could send what the page reads to another computer (in Chrome: by a name that it looks up). Turn this off for pages you do not trust.`
  String get viewsArtifactsInBrowserNote {
    return Intl.message(
      'On: the view\'s HTML pages open in the viewer too. Off: only in Studio on a computer. In a browser the code of a page could send what the page reads to another computer (in Chrome: by a name that it looks up). Turn this off for pages you do not trust.',
      name: 'viewsArtifactsInBrowserNote',
      desc: '',
      args: [],
    );
  }

  /// `Trust this HTML page?`
  String get pageTrustTitle {
    return Intl.message(
      'Trust this HTML page?',
      name: 'pageTrustTitle',
      desc: '',
      args: [],
    );
  }

  /// `{files} is code that a model wrote. Studio keeps its own copy, and nobody can change it afterwards without a new draft. In Studio on a computer the page has no network. {inBrowser}`
  String pageTrustDraft(Object files, Object inBrowser) {
    return Intl.message(
      '$files is code that a model wrote. Studio keeps its own copy, and nobody can change it afterwards without a new draft. In Studio on a computer the page has no network. $inBrowser',
      name: 'pageTrustDraft',
      desc: '',
      args: [files, inBrowser],
    );
  }

  /// `{files} is code. Studio keeps its own copy, and nobody can change it afterwards without a new import or a draft. In Studio on a computer the page has no network. {inBrowser}`
  String pageTrustFile(Object files, Object inBrowser) {
    return Intl.message(
      '$files is code. Studio keeps its own copy, and nobody can change it afterwards without a new import or a draft. In Studio on a computer the page has no network. $inBrowser',
      name: 'pageTrustFile',
      desc: '',
      args: [files, inBrowser],
    );
  }

  /// `In a browser the code of a page could send what the page reads to another computer (in Chrome: by a name that it looks up).`
  String get pageTrustInBrowser {
    return Intl.message(
      'In a browser the code of a page could send what the page reads to another computer (in Chrome: by a name that it looks up).',
      name: 'pageTrustInBrowser',
      desc: '',
      args: [],
    );
  }

  /// `Addresses that a plain search found in the page:`
  String get pageTrustFound {
    return Intl.message(
      'Addresses that a plain search found in the page:',
      name: 'pageTrustFound',
      desc: '',
      args: [],
    );
  }

  /// `A plain search found no address in the page.`
  String get pageTrustNone {
    return Intl.message(
      'A plain search found no address in the page.',
      name: 'pageTrustNone',
      desc: '',
      args: [],
    );
  }

  /// `and {count} more`
  String pageTrustMore(Object count) {
    return Intl.message(
      'and $count more',
      name: 'pageTrustMore',
      desc: '',
      args: [count],
    );
  }

  /// `Code can also build an address that this search does not see. Confirm only if you trust where the page came from.`
  String get pageTrustAfter {
    return Intl.message(
      'Code can also build an address that this search does not see. Confirm only if you trust where the page came from.',
      name: 'pageTrustAfter',
      desc: '',
      args: [],
    );
  }

  /// `I trust it`
  String get pageTrustConfirm {
    return Intl.message(
      'I trust it',
      name: 'pageTrustConfirm',
      desc: '',
      args: [],
    );
  }

  /// `+ HTML file…`
  String get viewEdImportPage {
    return Intl.message(
      '+ HTML file…',
      name: 'viewEdImportPage',
      desc: '',
      args: [],
    );
  }

  /// `An HTML file of the project, in a frame of its own`
  String get viewPartTipArtifact {
    return Intl.message(
      'An HTML file of the project, in a frame of its own',
      name: 'viewPartTipArtifact',
      desc: '',
      args: [],
    );
  }

  /// `May read`
  String get viewEdArtifactReads {
    return Intl.message(
      'May read',
      name: 'viewEdArtifactReads',
      desc: '',
      args: [],
    );
  }

  /// `May ask to set`
  String get viewEdArtifactWrites {
    return Intl.message(
      'May ask to set',
      name: 'viewEdArtifactWrites',
      desc: '',
      args: [],
    );
  }

  /// `Stored queries`
  String get viewEdArtifactQueries {
    return Intl.message(
      'Stored queries',
      name: 'viewEdArtifactQueries',
      desc: '',
      args: [],
    );
  }

  /// `nothing`
  String get viewEdArtifactNone {
    return Intl.message(
      'nothing',
      name: 'viewEdArtifactNone',
      desc: '',
      args: [],
    );
  }

  /// `Allow setting values`
  String get viewEdArtifactAllow {
    return Intl.message(
      'Allow setting values',
      name: 'viewEdArtifactAllow',
      desc: '',
      args: [],
    );
  }

  /// `Each write asks the person first. It is given for this file as it is now: a changed file has to be allowed again.`
  String get viewEdArtifactAllowNote {
    return Intl.message(
      'Each write asks the person first. It is given for this file as it is now: a changed file has to be allowed again.',
      name: 'viewEdArtifactAllowNote',
      desc: '',
      args: [],
    );
  }

  /// `The file changed since you allowed it. Allow it again.`
  String get viewEdArtifactChanged {
    return Intl.message(
      'The file changed since you allowed it. Allow it again.',
      name: 'viewEdArtifactChanged',
      desc: '',
      args: [],
    );
  }

  /// `This site forbids HTML pages to set values.`
  String get viewEdArtifactForbidden {
    return Intl.message(
      'This site forbids HTML pages to set values.',
      name: 'viewEdArtifactForbidden',
      desc: '',
      args: [],
    );
  }

  /// `The project has no file {file}.`
  String viewEdArtifactNoFile(String file) {
    return Intl.message(
      'The project has no file $file.',
      name: 'viewEdArtifactNoFile',
      desc: '',
      args: [file],
    );
  }

  /// `The page asks for no key to set.`
  String get viewEdArtifactNoWrites {
    return Intl.message(
      'The page asks for no key to set.',
      name: 'viewEdArtifactNoWrites',
      desc: '',
      args: [],
    );
  }

  /// `An HTML page`
  String get viewEdArtifactStage {
    return Intl.message(
      'An HTML page',
      name: 'viewEdArtifactStage',
      desc: '',
      args: [],
    );
  }

  /// `Take in the HTML file`
  String get errDeedImportPage {
    return Intl.message(
      'Take in the HTML file',
      name: 'errDeedImportPage',
      desc: '',
      args: [],
    );
  }

  /// `The file is empty.`
  String get errPageEmpty {
    return Intl.message(
      'The file is empty.',
      name: 'errPageEmpty',
      desc: '',
      args: [],
    );
  }

  /// `An HTML page of a view may be 1 MiB at most.`
  String get errPageTooLarge {
    return Intl.message(
      'An HTML page of a view may be 1 MiB at most.',
      name: 'errPageTooLarge',
      desc: '',
      args: [],
    );
  }

  /// `The file is not UTF-8 text.`
  String get errPageNoText {
    return Intl.message(
      'The file is not UTF-8 text.',
      name: 'errPageNoText',
      desc: '',
      args: [],
    );
  }

  /// `The file names RTCPeerConnection, holds a frame or a link element, or declares a shadow tree (shadowrootmode). Such a page is not drawn.`
  String get errPageForbidden {
    return Intl.message(
      'The file names RTCPeerConnection, holds a frame or a link element, or declares a shadow tree (shadowrootmode). Such a page is not drawn.',
      name: 'errPageForbidden',
      desc: '',
      args: [],
    );
  }

  /// `With this file the project would be larger than 8 MiB.`
  String get errProjectFull {
    return Intl.message(
      'With this file the project would be larger than 8 MiB.',
      name: 'errProjectFull',
      desc: '',
      args: [],
    );
  }

  /// `Drafts`
  String get inboxTitle {
    return Intl.message('Drafts', name: 'inboxTitle', desc: '', args: []);
  }

  /// `{count, plural, one{{count} draft waits} other{{count} drafts wait}}`
  String draftsWaiting(int count) {
    return Intl.plural(
      count,
      one: '$count draft waits',
      other: '$count drafts wait',
      name: 'draftsWaiting',
      desc: '',
      args: [count],
    );
  }

  /// `{count, plural, =0{Review drafts} other{Review drafts ({count})}}`
  String draftsOpen(int count) {
    return Intl.plural(
      count,
      zero: 'Review drafts',
      other: 'Review drafts ($count)',
      name: 'draftsOpen',
      desc: '',
      args: [count],
    );
  }

  /// `No drafts wait.`
  String get draftsNone {
    return Intl.message(
      'No drafts wait.',
      name: 'draftsNone',
      desc: '',
      args: [],
    );
  }

  /// `From the assistant`
  String get draftFromChat {
    return Intl.message(
      'From the assistant',
      name: 'draftFromChat',
      desc: '',
      args: [],
    );
  }

  /// `From {name}`
  String draftFromClient(String name) {
    return Intl.message(
      'From $name',
      name: 'draftFromClient',
      desc: '',
      args: [name],
    );
  }

  /// `Now`
  String get draftNow {
    return Intl.message('Now', name: 'draftNow', desc: '', args: []);
  }

  /// `Proposed`
  String get draftProposed {
    return Intl.message('Proposed', name: 'draftProposed', desc: '', args: []);
  }

  /// `New project`
  String get draftNewProject {
    return Intl.message(
      'New project',
      name: 'draftNewProject',
      desc: '',
      args: [],
    );
  }

  /// `New page`
  String get draftNewPage {
    return Intl.message('New page', name: 'draftNewPage', desc: '', args: []);
  }

  /// `New HTML page`
  String get draftNewArtifact {
    return Intl.message(
      'New HTML page',
      name: 'draftNewArtifact',
      desc: '',
      args: [],
    );
  }

  /// `New dataflow`
  String get draftNewFlow {
    return Intl.message(
      'New dataflow',
      name: 'draftNewFlow',
      desc: '',
      args: [],
    );
  }

  /// `Project settings`
  String get draftChangedProject {
    return Intl.message(
      'Project settings',
      name: 'draftChangedProject',
      desc: '',
      args: [],
    );
  }

  /// `Changed page`
  String get draftChangedPage {
    return Intl.message(
      'Changed page',
      name: 'draftChangedPage',
      desc: '',
      args: [],
    );
  }

  /// `Changed HTML page`
  String get draftChangedArtifact {
    return Intl.message(
      'Changed HTML page',
      name: 'draftChangedArtifact',
      desc: '',
      args: [],
    );
  }

  /// `Changed dataflow`
  String get draftChangedFlow {
    return Intl.message(
      'Changed dataflow',
      name: 'draftChangedFlow',
      desc: '',
      args: [],
    );
  }

  /// `{count, plural, one{{count} part added} other{{count} parts added}}`
  String draftPartsAdded(int count) {
    return Intl.plural(
      count,
      one: '$count part added',
      other: '$count parts added',
      name: 'draftPartsAdded',
      desc: '',
      args: [count],
    );
  }

  /// `{count, plural, one{{count} part removed} other{{count} parts removed}}`
  String draftPartsRemoved(int count) {
    return Intl.plural(
      count,
      one: '$count part removed',
      other: '$count parts removed',
      name: 'draftPartsRemoved',
      desc: '',
      args: [count],
    );
  }

  /// `{count, plural, one{{count} part changed} other{{count} parts changed}}`
  String draftPartsChanged(int count) {
    return Intl.plural(
      count,
      one: '$count part changed',
      other: '$count parts changed',
      name: 'draftPartsChanged',
      desc: '',
      args: [count],
    );
  }

  /// `Would read`
  String get draftReadsNew {
    return Intl.message(
      'Would read',
      name: 'draftReadsNew',
      desc: '',
      args: [],
    );
  }

  /// `Would write`
  String get draftWritesNew {
    return Intl.message(
      'Would write',
      name: 'draftWritesNew',
      desc: '',
      args: [],
    );
  }

  /// `{count, plural, one{{count} thing to know} other{{count} things to know}}`
  String draftFaults(int count) {
    return Intl.plural(
      count,
      one: '$count thing to know',
      other: '$count things to know',
      name: 'draftFaults',
      desc: '',
      args: [count],
    );
  }

  /// `Accept`
  String get draftAccept {
    return Intl.message('Accept', name: 'draftAccept', desc: '', args: []);
  }

  /// `Decline`
  String get draftDecline {
    return Intl.message('Decline', name: 'draftDecline', desc: '', args: []);
  }

  /// `What should be different? The author reads it.`
  String get draftDeclineWhy {
    return Intl.message(
      'What should be different? The author reads it.',
      name: 'draftDeclineWhy',
      desc: '',
      args: [],
    );
  }

  /// `Accepted`
  String get draftAccepted {
    return Intl.message('Accepted', name: 'draftAccepted', desc: '', args: []);
  }

  /// `Declined`
  String get draftDeclined {
    return Intl.message('Declined', name: 'draftDeclined', desc: '', args: []);
  }

  /// `Undo`
  String get draftUndo {
    return Intl.message('Undo', name: 'draftUndo', desc: '', args: []);
  }

  /// `This was changed after the draft was made.`
  String get draftStale {
    return Intl.message(
      'This was changed after the draft was made.',
      name: 'draftStale',
      desc: '',
      args: [],
    );
  }

  /// `Replace anyway`
  String get draftReplace {
    return Intl.message(
      'Replace anyway',
      name: 'draftReplace',
      desc: '',
      args: [],
    );
  }

  /// `Accept opens the dataflow in the editor. It runs only after you press Deploy.`
  String get draftFlowNote {
    return Intl.message(
      'Accept opens the dataflow in the editor. It runs only after you press Deploy.',
      name: 'draftFlowNote',
      desc: '',
      args: [],
    );
  }

  /// `The dataflow editor holds changes that are not deployed. Deploy or drop them first.`
  String get draftFlowBusy {
    return Intl.message(
      'The dataflow editor holds changes that are not deployed. Deploy or drop them first.',
      name: 'draftFlowBusy',
      desc: '',
      args: [],
    );
  }

  /// `Accepting publishes nothing.`
  String get draftNotPublished {
    return Intl.message(
      'Accepting publishes nothing.',
      name: 'draftNotPublished',
      desc: '',
      args: [],
    );
  }

  /// `The preview sets no values.`
  String get draftNoWrites {
    return Intl.message(
      'The preview sets no values.',
      name: 'draftNoWrites',
      desc: '',
      args: [],
    );
  }

  /// `What the author says`
  String get draftAuthorSays {
    return Intl.message(
      'What the author says',
      name: 'draftAuthorSays',
      desc: '',
      args: [],
    );
  }

  /// `View project {name}`
  String draftOfProject(String name) {
    return Intl.message(
      'View project $name',
      name: 'draftOfProject',
      desc: '',
      args: [name],
    );
  }

  /// `Dataflow {id} on {site}`
  String draftOfFlow(String id, String site) {
    return Intl.message(
      'Dataflow $id on $site',
      name: 'draftOfFlow',
      desc: '',
      args: [id, site],
    );
  }

  /// `What changes`
  String get draftDifference {
    return Intl.message(
      'What changes',
      name: 'draftDifference',
      desc: '',
      args: [],
    );
  }

  /// `Would load from these addresses`
  String get draftLoadsNew {
    return Intl.message(
      'Would load from these addresses',
      name: 'draftLoadsNew',
      desc: '',
      args: [],
    );
  }

  /// `Custom blocks added`
  String get draftBlocksAdded {
    return Intl.message(
      'Custom blocks added',
      name: 'draftBlocksAdded',
      desc: '',
      args: [],
    );
  }

  /// `Custom blocks removed`
  String get draftBlocksRemoved {
    return Intl.message(
      'Custom blocks removed',
      name: 'draftBlocksRemoved',
      desc: '',
      args: [],
    );
  }

  /// `Custom blocks changed`
  String get draftBlocksChanged {
    return Intl.message(
      'Custom blocks changed',
      name: 'draftBlocksChanged',
      desc: '',
      args: [],
    );
  }

  /// `Other fields change`
  String get draftFieldsChanged {
    return Intl.message(
      'Other fields change',
      name: 'draftFieldsChanged',
      desc: '',
      args: [],
    );
  }

  /// `Other parts change too.`
  String get draftRest {
    return Intl.message(
      'Other parts change too.',
      name: 'draftRest',
      desc: '',
      args: [],
    );
  }

  /// `New access`
  String get draftReach {
    return Intl.message('New access', name: 'draftReach', desc: '', args: []);
  }

  /// `Accept allows this and nothing else.`
  String get draftReachNote {
    return Intl.message(
      'Accept allows this and nothing else.',
      name: 'draftReachNote',
      desc: '',
      args: [],
    );
  }

  /// `It gives no new access.`
  String get draftReachNone {
    return Intl.message(
      'It gives no new access.',
      name: 'draftReachNone',
      desc: '',
      args: [],
    );
  }

  /// `Would ask these queries`
  String get draftQueriesNew {
    return Intl.message(
      'Would ask these queries',
      name: 'draftQueriesNew',
      desc: '',
      args: [],
    );
  }

  /// `Would run these actions`
  String get draftActsNew {
    return Intl.message(
      'Would run these actions',
      name: 'draftActsNew',
      desc: '',
      args: [],
    );
  }

  /// `Would set values and run any action here`
  String get draftCommandsNew {
    return Intl.message(
      'Would set values and run any action here',
      name: 'draftCommandsNew',
      desc: '',
      args: [],
    );
  }

  /// `off until a person allows it in the builder`
  String get draftOff {
    return Intl.message(
      'off until a person allows it in the builder',
      name: 'draftOff',
      desc: '',
      args: [],
    );
  }

  /// `on the page {page}`
  String draftOnPage(String page) {
    return Intl.message(
      'on the page $page',
      name: 'draftOnPage',
      desc: '',
      args: [page],
    );
  }

  /// `by the flow it places as {flow}`
  String draftByPlacedFlow(String flow) {
    return Intl.message(
      'by the flow it places as $flow',
      name: 'draftByPlacedFlow',
      desc: '',
      args: [flow],
    );
  }

  /// `in the block {block}`
  String draftInBlock(String block) {
    return Intl.message(
      'in the block $block',
      name: 'draftInBlock',
      desc: '',
      args: [block],
    );
  }

  /// `The most the dataflow may do: {level}`
  String draftMaxperm(String level) {
    return Intl.message(
      'The most the dataflow may do: $level',
      name: 'draftMaxperm',
      desc: '',
      args: [level],
    );
  }

  /// `The most the dataflow may do: {level} (now: {was})`
  String draftMaxpermWas(String level, String was) {
    return Intl.message(
      'The most the dataflow may do: $level (now: $was)',
      name: 'draftMaxpermWas',
      desc: '',
      args: [level, was],
    );
  }

  /// `An HTML page, {size}. Its text is shown: the page of a draft does not run.`
  String draftHtmlNote(String size) {
    return Intl.message(
      'An HTML page, $size. Its text is shown: the page of a draft does not run.',
      name: 'draftHtmlNote',
      desc: '',
      args: [size],
    );
  }

  /// `The HTML pages on this page do not run in the preview.`
  String get draftHtmlInside {
    return Intl.message(
      'The HTML pages on this page do not run in the preview.',
      name: 'draftHtmlInside',
      desc: '',
      args: [],
    );
  }

  /// `This dataflow was checked on another site. Open that site to accept it.`
  String get draftOtherSite {
    return Intl.message(
      'This dataflow was checked on another site. Open that site to accept it.',
      name: 'draftOtherSite',
      desc: '',
      args: [],
    );
  }

  /// `It cannot be undone here: what it changed was changed again.`
  String get draftUndoChanged {
    return Intl.message(
      'It cannot be undone here: what it changed was changed again.',
      name: 'draftUndoChanged',
      desc: '',
      args: [],
    );
  }

  /// `The new project is open in the builder. Close it there to undo.`
  String get draftUndoOpen {
    return Intl.message(
      'The new project is open in the builder. Close it there to undo.',
      name: 'draftUndoOpen',
      desc: '',
      args: [],
    );
  }

  /// `Reading what it changes…`
  String get draftReading {
    return Intl.message(
      'Reading what it changes…',
      name: 'draftReading',
      desc: '',
      args: [],
    );
  }

  /// `There is nothing here now.`
  String get draftNoPageNow {
    return Intl.message(
      'There is nothing here now.',
      name: 'draftNoPageNow',
      desc: '',
      args: [],
    );
  }

  /// `The changed blocks are listed under “What changes”. Accept opens the dataflow in the editor.`
  String get draftNoPicture {
    return Intl.message(
      'The changed blocks are listed under “What changes”. Accept opens the dataflow in the editor.',
      name: 'draftNoPicture',
      desc: '',
      args: [],
    );
  }

  /// `Preview of the page`
  String get draftPreview {
    return Intl.message(
      'Preview of the page',
      name: 'draftPreview',
      desc: '',
      args: [],
    );
  }

  /// `Name`
  String get draftFieldTitle {
    return Intl.message('Name', name: 'draftFieldTitle', desc: '', args: []);
  }

  /// `Description`
  String get draftFieldDescription {
    return Intl.message(
      'Description',
      name: 'draftFieldDescription',
      desc: '',
      args: [],
    );
  }

  /// `Tags`
  String get draftFieldTags {
    return Intl.message('Tags', name: 'draftFieldTags', desc: '', args: []);
  }

  /// `Style guide`
  String get draftFieldStyle {
    return Intl.message(
      'Style guide',
      name: 'draftFieldStyle',
      desc: '',
      args: [],
    );
  }

  /// `First page`
  String get draftFieldHome {
    return Intl.message(
      'First page',
      name: 'draftFieldHome',
      desc: '',
      args: [],
    );
  }

  /// `Menu`
  String get draftFieldMenu {
    return Intl.message('Menu', name: 'draftFieldMenu', desc: '', args: []);
  }

  /// `empty`
  String get draftFieldEmpty {
    return Intl.message('empty', name: 'draftFieldEmpty', desc: '', args: []);
  }

  /// `The wires between the blocks change.`
  String get draftWires {
    return Intl.message(
      'The wires between the blocks change.',
      name: 'draftWires',
      desc: '',
      args: [],
    );
  }

  /// `You answered: {text}`
  String draftSaid(String text) {
    return Intl.message(
      'You answered: $text',
      name: 'draftSaid',
      desc: '',
      args: [text],
    );
  }

  /// `For example: keep the old colours`
  String get draftDeclineHint {
    return Intl.message(
      'For example: keep the old colours',
      name: 'draftDeclineHint',
      desc: '',
      args: [],
    );
  }

  /// `Pick a draft to see what it changes. Nothing changes before you accept it.`
  String get draftsPickNote {
    return Intl.message(
      'Pick a draft to see what it changes. Nothing changes before you accept it.',
      name: 'draftsPickNote',
      desc: '',
      args: [],
    );
  }

  /// `Nothing changes here.`
  String get draftSame {
    return Intl.message(
      'Nothing changes here.',
      name: 'draftSame',
      desc: '',
      args: [],
    );
  }

  /// `Studio for Claude`
  String get mcpTitle {
    return Intl.message(
      'Studio for Claude',
      name: 'mcpTitle',
      desc: '',
      args: [],
    );
  }

  /// `Lets Claude on this computer read your view projects, propose changes and change some settings of Studio. It never writes to the plant.`
  String get mcpAbout {
    return Intl.message(
      'Lets Claude on this computer read your view projects, propose changes and change some settings of Studio. It never writes to the plant.',
      name: 'mcpAbout',
      desc: '',
      args: [],
    );
  }

  /// `Listen on this computer`
  String get mcpOn {
    return Intl.message(
      'Listen on this computer',
      name: 'mcpOn',
      desc: '',
      args: [],
    );
  }

  /// `Address`
  String get mcpAddress {
    return Intl.message('Address', name: 'mcpAddress', desc: '', args: []);
  }

  /// `Port {port} is taken; another one is used.`
  String mcpPortTaken(int port) {
    return Intl.message(
      'Port $port is taken; another one is used.',
      name: 'mcpPortTaken',
      desc: '',
      args: [port],
    );
  }

  /// `Clients`
  String get mcpClients {
    return Intl.message('Clients', name: 'mcpClients', desc: '', args: []);
  }

  /// `No client yet.`
  String get mcpNoClients {
    return Intl.message(
      'No client yet.',
      name: 'mcpNoClients',
      desc: '',
      args: [],
    );
  }

  /// `Add client`
  String get mcpAddClient {
    return Intl.message('Add client', name: 'mcpAddClient', desc: '', args: []);
  }

  /// `Name`
  String get mcpClientName {
    return Intl.message('Name', name: 'mcpClientName', desc: '', args: []);
  }

  /// `Copy it now: the token is shown only once.`
  String get mcpTokenOnce {
    return Intl.message(
      'Copy it now: the token is shown only once.',
      name: 'mcpTokenOnce',
      desc: '',
      args: [],
    );
  }

  /// `Command for Claude Code`
  String get mcpCommand {
    return Intl.message(
      'Command for Claude Code',
      name: 'mcpCommand',
      desc: '',
      args: [],
    );
  }

  /// `May see pages`
  String get mcpMaySee {
    return Intl.message('May see pages', name: 'mcpMaySee', desc: '', args: []);
  }

  /// `A picture of a page shows its live values to the client.`
  String get mcpMaySeeNote {
    return Intl.message(
      'A picture of a page shows its live values to the client.',
      name: 'mcpMaySeeNote',
      desc: '',
      args: [],
    );
  }

  /// `Last used {ago}`
  String mcpLastUsed(String ago) {
    return Intl.message(
      'Last used $ago',
      name: 'mcpLastUsed',
      desc: '',
      args: [ago],
    );
  }

  /// `Never used`
  String get mcpNeverUsed {
    return Intl.message('Never used', name: 'mcpNeverUsed', desc: '', args: []);
  }

  /// `Last calls`
  String get mcpCalls {
    return Intl.message('Last calls', name: 'mcpCalls', desc: '', args: []);
  }

  /// `Remove client`
  String get mcpRemoveClient {
    return Intl.message(
      'Remove client',
      name: 'mcpRemoveClient',
      desc: '',
      args: [],
    );
  }

  /// `{name} changed a setting: {setting}`
  String mcpSettingChanged(String name, String setting) {
    return Intl.message(
      '$name changed a setting: $setting',
      name: 'mcpSettingChanged',
      desc: '',
      args: [name, setting],
    );
  }

  /// `Only programs of this computer reach it, each with a token of its own. Use the address as it is shown: localhost in its place is refused.`
  String get mcpOnNote {
    return Intl.message(
      'Only programs of this computer reach it, each with a token of its own. Use the address as it is shown: localhost in its place is refused.',
      name: 'mcpOnNote',
      desc: '',
      args: [],
    );
  }

  /// `No port could be opened on this computer.`
  String get mcpFault {
    return Intl.message(
      'No port could be opened on this computer.',
      name: 'mcpFault',
      desc: '',
      args: [],
    );
  }

  /// `At most {count} clients. Remove one to add another.`
  String mcpMost(int count) {
    return Intl.message(
      'At most $count clients. Remove one to add another.',
      name: 'mcpMost',
      desc: '',
      args: [count],
    );
  }

  /// `Run both lines in the terminal where you start Claude Code. The second one waits for the token: paste it and press Enter; nothing is shown. Do that line again in each new terminal.`
  String get mcpCommandNote {
    return Intl.message(
      'Run both lines in the terminal where you start Claude Code. The second one waits for the token: paste it and press Enter; nothing is shown. Do that line again in each new terminal.',
      name: 'mcpCommandNote',
      desc: '',
      args: [],
    );
  }

  /// `Token`
  String get mcpDesktop {
    return Intl.message('Token', name: 'mcpDesktop', desc: '', args: []);
  }

  /// `For the command above. For Claude Desktop, open Settings › Extensions › WYRM there and put {address} and this token in the two Studio fields.`
  String mcpDesktopNote(String address) {
    return Intl.message(
      'For the command above. For Claude Desktop, open Settings › Extensions › WYRM there and put $address and this token in the two Studio fields.',
      name: 'mcpDesktopNote',
      desc: '',
      args: [address],
    );
  }

  /// `I have copied it`
  String get mcpTokenDone {
    return Intl.message(
      'I have copied it',
      name: 'mcpTokenDone',
      desc: '',
      args: [],
    );
  }

  /// `{name} stops working at once, and its token cannot be used again.`
  String mcpRemoveAsk(String name) {
    return Intl.message(
      '$name stops working at once, and its token cannot be used again.',
      name: 'mcpRemoveAsk',
      desc: '',
      args: [name],
    );
  }

  /// `No call since Studio started.`
  String get mcpNoCalls {
    return Intl.message(
      'No call since Studio started.',
      name: 'mcpNoCalls',
      desc: '',
      args: [],
    );
  }

  /// `answered`
  String get mcpAnswered {
    return Intl.message('answered', name: 'mcpAnswered', desc: '', args: []);
  }

  /// `refused: Studio was locked`
  String get mcpRefusedLocked {
    return Intl.message(
      'refused: Studio was locked',
      name: 'mcpRefusedLocked',
      desc: '',
      args: [],
    );
  }

  /// `refused: nobody was logged in`
  String get mcpRefusedLoggedOut {
    return Intl.message(
      'refused: nobody was logged in',
      name: 'mcpRefusedLoggedOut',
      desc: '',
      args: [],
    );
  }

  /// `refused: not allowed`
  String get mcpRefusedNotAllowed {
    return Intl.message(
      'refused: not allowed',
      name: 'mcpRefusedNotAllowed',
      desc: '',
      args: [],
    );
  }

  /// `refused: not found`
  String get mcpRefusedNotFound {
    return Intl.message(
      'refused: not found',
      name: 'mcpRefusedNotFound',
      desc: '',
      args: [],
    );
  }

  /// `refused: too big`
  String get mcpRefusedTooBig {
    return Intl.message(
      'refused: too big',
      name: 'mcpRefusedTooBig',
      desc: '',
      args: [],
    );
  }

  /// `refused: the document had changed`
  String get mcpRefusedStale {
    return Intl.message(
      'refused: the document had changed',
      name: 'mcpRefusedStale',
      desc: '',
      args: [],
    );
  }

  /// `refused: the arguments do not read`
  String get mcpRefusedInvalid {
    return Intl.message(
      'refused: the arguments do not read',
      name: 'mcpRefusedInvalid',
      desc: '',
      args: [],
    );
  }

  /// `refused: the person was busy in Studio`
  String get mcpRefusedBusy {
    return Intl.message(
      'refused: the person was busy in Studio',
      name: 'mcpRefusedBusy',
      desc: '',
      args: [],
    );
  }

  /// `did not work`
  String get mcpRefusedFailed {
    return Intl.message(
      'did not work',
      name: 'mcpRefusedFailed',
      desc: '',
      args: [],
    );
  }

  /// `theme`
  String get mcpSettingTheme {
    return Intl.message('theme', name: 'mcpSettingTheme', desc: '', args: []);
  }

  /// `language`
  String get mcpSettingLanguage {
    return Intl.message(
      'language',
      name: 'mcpSettingLanguage',
      desc: '',
      args: [],
    );
  }

  /// `density of the views lab`
  String get mcpSettingDensity {
    return Intl.message(
      'density of the views lab',
      name: 'mcpSettingDensity',
      desc: '',
      args: [],
    );
  }

  /// `width of a panel`
  String get mcpSettingPanel {
    return Intl.message(
      'width of a panel',
      name: 'mcpSettingPanel',
      desc: '',
      args: [],
    );
  }

  /// `preview window in front`
  String get mcpSettingPreview {
    return Intl.message(
      'preview window in front',
      name: 'mcpSettingPreview',
      desc: '',
      args: [],
    );
  }

  /// `Undo`
  String get mcpUndo {
    return Intl.message('Undo', name: 'mcpUndo', desc: '', args: []);
  }

  /// `Draft`
  String get chatDraft {
    return Intl.message('Draft', name: 'chatDraft', desc: '', args: []);
  }

  /// `A draft Studio could not read`
  String get chatDraftUnread {
    return Intl.message(
      'A draft Studio could not read',
      name: 'chatDraftUnread',
      desc: '',
      args: [],
    );
  }

  /// `Not taken`
  String get chatDraftRefused {
    return Intl.message(
      'Not taken',
      name: 'chatDraftRefused',
      desc: '',
      args: [],
    );
  }

  /// `{count} more`
  String chatDraftMore(int count) {
    return Intl.message(
      '$count more',
      name: 'chatDraftMore',
      desc: '',
      args: [count],
    );
  }

  /// `Nothing changes before you accept it.`
  String get chatDraftNote {
    return Intl.message(
      'Nothing changes before you accept it.',
      name: 'chatDraftNote',
      desc: '',
      args: [],
    );
  }

  /// `The assistant hears it with your next message about this task.`
  String get chatDraftToldNote {
    return Intl.message(
      'The assistant hears it with your next message about this task.',
      name: 'chatDraftToldNote',
      desc: '',
      args: [],
    );
  }

  /// `Studio did not take this draft. The assistant was told why and may send another one.`
  String get chatDraftRefusedNote {
    return Intl.message(
      'Studio did not take this draft. The assistant was told why and may send another one.',
      name: 'chatDraftRefusedNote',
      desc: '',
      args: [],
    );
  }

  /// `Review`
  String get chatDraftReview {
    return Intl.message('Review', name: 'chatDraftReview', desc: '', args: []);
  }

  /// `Show the draft`
  String get chatDraftSee {
    return Intl.message(
      'Show the draft',
      name: 'chatDraftSee',
      desc: '',
      args: [],
    );
  }

  /// `Open {name}`
  String chatOpen(String name) {
    return Intl.message('Open $name', name: 'chatOpen', desc: '', args: [name]);
  }

  /// `Open the view {name}`
  String chatOpenView(String name) {
    return Intl.message(
      'Open the view $name',
      name: 'chatOpenView',
      desc: '',
      args: [name],
    );
  }

  /// `Open the dataflow {name}`
  String chatOpenFlow(String name) {
    return Intl.message(
      'Open the dataflow $name',
      name: 'chatOpenFlow',
      desc: '',
      args: [name],
    );
  }

  /// `Let the assistant read my projects`
  String get mayReadProjects {
    return Intl.message(
      'Let the assistant read my projects',
      name: 'mayReadProjects',
      desc: '',
      args: [],
    );
  }

  /// `When this is on, the assistant may read all view projects kept in this Studio, and the texts it reads go to the model's provider.`
  String get mayReadProjectsNote {
    return Intl.message(
      'When this is on, the assistant may read all view projects kept in this Studio, and the texts it reads go to the model\'s provider.',
      name: 'mayReadProjectsNote',
      desc: '',
      args: [],
    );
  }
}

class AppLocalizationDelegate extends LocalizationsDelegate<S> {
  const AppLocalizationDelegate();

  List<Locale> get supportedLocales {
    return const <Locale>[
      Locale.fromSubtags(languageCode: 'en'),
      Locale.fromSubtags(languageCode: 'uk'),
    ];
  }

  @override
  bool isSupported(Locale locale) => _isSupported(locale);
  @override
  Future<S> load(Locale locale) => S.load(locale);
  @override
  bool shouldReload(AppLocalizationDelegate old) => false;

  bool _isSupported(Locale locale) {
    for (var supportedLocale in supportedLocales) {
      if (supportedLocale.languageCode == locale.languageCode) {
        return true;
      }
    }
    return false;
  }
}
