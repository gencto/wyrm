import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:crypto/crypto.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:logging/logging.dart';
import 'package:models/view_share.dart';
import 'package:models/view_share_fault.dart';
import 'package:models/viewer_record.dart';
import 'package:models/viewer_record_problem.dart';
import 'package:storage/storage.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../../common/services/interface.dart';
import '../../../wyrm/views/viewer_handoff.dart';
import '../../../wyrm/views/viewer_handoff_page.dart';
import '../../../wyrm/views/viewer_known.dart';
import '../../../wyrm/views/viewer_server.dart';
import '../../../wyrm/views/viewer_tls.dart';

final _log = Logger('studio.viewer');

/// What the sharing service tells whoever listens: the port it listens on
/// now (null: it does not) and why not, when it should.
abstract class ViewerShareServiceListener {
  /// [host] and [fingerprint] are there while it listens for other
  /// computers (over TLS).
  void onShare({
    int? port,
    ViewShareFault? fault,
    String? host,
    String? fingerprint,
    bool certified = false,
  });

  /// What this Studio is to the gateway in use (ADR 0078): whether the
  /// gateway registers viewer servers, this Studio's record there, and the
  /// names a registration proposes.
  void onRecord({
    required bool offered,
    required List<String> proposed,
    ViewerRecord? record,
  });
}

/// A certificate request with the name of the new key that signed it.
final class ViewerRequest {
  const ViewerRequest({required this.csr, required this.keySha256});

  /// PEM.
  final String csr;

  /// The record a gateway makes of it carries the same.
  final String keySha256;
}

/// Studio's sharing of published views in a browser (ADR 0057): it runs
/// [ViewerServer] while *Share views* is on and somebody is logged in on a
/// gateway, in front of that gateway, and stops it otherwise.
class ViewerShareService extends DisposableServiceInterface {
  ViewerShareService({
    required this._listener,
    required this._project,
    this._webRoot,
    this._port = ViewShare.defaultPort,
    this._tlsDirectory,
    this._clock = DateTime.now,
    this._pageParent,
    this._records,
    ViewerKeys? keys,
  }) : _keys =
           keys ??
           switch (_tlsDirectory) {
             final directory? => FileViewerKeys(directory),
             null => MemoryViewerKeys(),
           };

  final ViewerShareServiceListener _listener;
  final ServedProject _project;

  /// The directory of the viewer's web build; null: none is packed.
  final Directory? _webRoot;

  /// The port the server is to listen on; 0: any free one.
  int _port;

  /// Where Studio keeps its own certificate; null: one per run.
  final String? _tlsDirectory;
  final DateTime Function() _clock;

  /// Where the pages of *Open in browser* are made; null: the system's
  /// temporary directory.
  final Directory? _pageParent;

  /// This Studio's records at gateways; null: it is no viewer server here
  /// (a preview window, the viewer's page), and nothing below asks for one.
  final ViewerServers? _records;

  /// Their private keys, each under the record's `keySha256`; the key of a
  /// registration on its way is [_pending].
  final ViewerKeys _keys;
  static const _pending = 'new';

  /// The record at the gateway in use, and what that gateway says of
  /// itself.
  KeptViewerServer? _record;
  Future<GatewayInfo?> Function()? _info;
  var _offered = false;

  /// This computer's addresses as last seen.
  List<String> _own = const [];

  /// The projects sessions were handed over for (*Open in browser*), by
  /// the session's SHA-256: never the session itself. Kept while the
  /// person is logged in, over a new start of the server.
  final _handed = <String, String>{};

  var _on = false;
  var _network = false;
  final _pages = <File>{};

  /// The fingerprint of Studio's own certificate while it serves with it.
  String? _served;
  Timer? _renew;
  Uri? _gateway;
  HttpClient Function()? _client;
  ViewerServer? _server;

  /// The server of this computer's own browser beside [_server], while
  /// that one presents a certificate of the site's CA: it names no
  /// loopback address, so *Open in browser* needs a place of its own. It
  /// listens on loopback alone.
  ViewerServer? _near;
  HttpClient? _open;
  Future<void> _turn = Future.value();

  /// The *Share views* setting.
  Future<void> setOn({required bool on}) {
    _on = on;
    return _apply();
  }

  /// The *Open to the network* setting: other computers, over HTTPS.
  Future<void> setNetwork({required bool on}) {
    _network = on;
    return _apply(restart: true);
  }

  /// The port to listen on from now on; the server moves there at once.
  Future<void> setPort(int port) {
    if (port == _port) {
      return Future.value();
    }
    _port = port;
    return _apply(restart: true);
  }

  /// Studio locked: a link of *Open in browser* that nobody used yet
  /// opens nothing any more, for it carries the session of the person who
  /// left. The views stay shared: each viewer has a log-in of their own.
  void dropLinks() {
    _server?.handoffs.clear();
    _near?.handoffs.clear();
    _dropPages();
  }

  /// Somebody is logged in on [gateway]; [client] makes the client that
  /// reaches it (the one that trusts its pinned CA), [info] asks it what it
  /// serves (null: no answer).
  Future<void> attach(
    Uri gateway,
    HttpClient Function() client, {
    Future<GatewayInfo?> Function()? info,
  }) async {
    if (_gateway != null && _gateway?.origin != gateway.origin) {
      _handed.clear();
    }
    _gateway = gateway;
    _client = client;
    _info = info;
    _offered = false;
    _record = null;
    if (_webRoot != null) {
      _renew ??= Timer.periodic(renewCheck, (_) => unawaited(renewIfDue()));
    }
    final records = _records;
    if (records == null) {
      return _apply(restart: true);
    }
    final kept = await records.read();
    if (_gateway != gateway) {
      return;
    }
    _record = kept.where((r) => r.origin == gateway.origin).firstOrNull;
    await _apply(restart: true);
    unawaited(renewIfDue());
  }

  /// Nobody is logged in.
  Future<void> detach() {
    _gateway = null;
    _client = null;
    _info = null;
    _record = null;
    _offered = false;
    _handed.clear();
    return _apply();
  }

  /// One change at a time: a start never crosses a stop.
  Future<void> _apply({bool restart = false}) =>
      _turn = _turn.then((_) => _settle(restart: restart));

  Future<void> _settle({required bool restart}) async {
    final gateway = _gateway;
    final client = _client;
    final wanted = _on && gateway != null && client != null;
    if (_server != null && (!wanted || restart)) {
      await _stop();
    }
    _tellRecord();
    if (!wanted) {
      _listener.onShare();
      return;
    }
    if (_server != null) {
      // as it was told when it started
      return;
    }
    final root = _webRoot;
    if (root == null || !File('${root.path}/index.html').existsSync()) {
      _listener.onShare(fault: ViewShareFault.noViewer);
      return;
    }
    final open = client();
    final known = _knownNow();
    ViewerServer make() => ViewerServer(
      gateway: gateway,
      client: open,
      project: _project,
      webRoot: root,
      known: known,
      handedTo: (session) => _handed[_digest(session)],
    );
    final server = make();
    ViewerServer? near;
    try {
      if (!_network) {
        final at = await server.start(port: _port);
        _server = server;
        _open = open;
        _listener.onShare(port: at);
        return;
      }
      _own = await _lanAddresses();
      _tellRecord();
      if (_siteCertificate(known)
          case _SiteCertificate(
                :final host,
                :final context,
              )?) {
        near = make();
        await near.start();
        final at = await server.start(port: _port, tls: context);
        _server = server;
        _near = near;
        _open = open;
        _listener.onShare(port: at, host: host, certified: true);
        return;
      }
      final own = _own;
      final host = own.isEmpty ? Platform.localHostname : own.first;
      final certificate = _certificate(own);
      final at = await server.start(port: _port, tls: certificate.context());
      _server = server;
      _open = open;
      _served = certificate.fingerprint;
      _listener.onShare(
        port: at,
        host: host,
        fingerprint: certificate.fingerprint,
      );
    } on SocketException catch (e) {
      await near?.stop();
      open.close(force: true);
      _log.warning('share views: port $_port: ${e.osError?.message}');
      // "Not permitted" and "access denied" (the system does not let
      // Studio listen) are not a busy port.
      final refused = const {1, 13, 10013}.contains(e.osError?.errorCode);
      _listener.onShare(
        fault: refused ? ViewShareFault.failed : ViewShareFault.portBusy,
      );
    } on Object catch (e) {
      await near?.stop();
      open.close(force: true);
      _log.warning('share views: ${e.runtimeType}');
      _listener.onShare(fault: ViewShareFault.failed);
    }
  }

  /// The address of the project [id] for a tab on this computer that
  /// takes over the session [held]; null while the views are not served.
  Uri? openLink(String id, GatewaySession held) {
    final link = (_near ?? _server)?.openLink(id, heldSessionText(held));
    if (link != null) {
      // the oldest go first; a gateway keeps eight of a person's anyway
      while (_handed.length >= _maxHanded) {
        _handed.remove(_handed.keys.first);
      }
      _handed[_digest(held.session)] = id;
    }
    return link;
  }

  static const _maxHanded = 64;

  static String _digest(String session) =>
      '${sha256.convert(utf8.encode(session))}';

  /// What the system browser is to open for [openLink]: a file only its
  /// owner reads that leads to the link, so the one-time code is in no
  /// argument of a process. The file goes when the code is too old. Null
  /// while the views are not served.
  Uri? openPage(String id, GatewaySession held) {
    final link = openLink(id, held);
    if (link == null) {
      return null;
    }
    final page = writeHandoffPage(link, parent: _pageParent);
    _pages.add(page);
    Timer(viewerHandoffLife, () {
      _pages.remove(page);
      dropHandoffPage(page);
    });
    return page.uri;
  }

  /// The certificate for this computer's names and [own] addresses.
  ViewerCertificate _certificate(List<String> own) => keptViewerCertificate(
    _tlsDirectory,
    _names,
    addresses: _addresses(own),
    now: _clock().toUtc(),
  );

  static List<String> get _names => [Platform.localHostname, 'localhost'];

  /// Loopback first: it is always named, however many [own] there are.
  static List<String> _addresses(List<String> own) => [
    InternetAddress.loopbackIPv4.address,
    ...own,
  ];

  /// The addresses other computers reach this one at: its IPv4 addresses
  /// that are not loopback.
  static Future<List<String>> _lanAddresses() async {
    final all = await NetworkInterface.list(type: InternetAddressType.IPv4);
    return [
      for (final i in all)
        for (final a in i.addresses)
          if (!a.isLoopback && !a.isLinkLocal) a.address,
    ];
  }

  // ---- ADR 0078: this Studio as a viewer server the gateway knows ----

  /// The record while it stands: enabled here and not refused there.
  KeptViewerServer? get _standing => switch (_record) {
    final r? when r.enabled && !r.refused => r,
    _ => null,
  };

  bool _ended(KeptViewerServer r) =>
      r.notAfter <= _clock().millisecondsSinceEpoch ~/ 1000;

  /// Who signs the requests passed on; null without a record or its key.
  KnownViewer? _knownNow() {
    final r = _standing;
    final key = r == null ? null : _keys.read(r.keySha256);
    return r == null || key == null
        ? null
        : KnownViewer(
            id: r.id,
            site: r.site,
            names: r.names,
            port: r.port,
            key: key,
            clock: _clock,
          );
  }

  /// The host other computers open and what the server presents there with
  /// the certificate of the site's CA; null: Studio's own certificate
  /// serves (no record, its end, no address of it left here).
  _SiteCertificate? _siteCertificate(KnownViewer? known) {
    final r = _standing;
    final host = r == null ? null : _hostOf(r);
    final key = r == null ? null : _keys.read(r.keySha256);
    if (known == null ||
        r == null ||
        host == null ||
        key == null ||
        _ended(r)) {
      return null;
    }
    try {
      final pair = ViewerCertificate(certPem: r.certificate, keyPem: key.pem);
      return _SiteCertificate(host, pair.context());
    } on Object catch (e) {
      _log.warning('the certificate of the site: ${e.runtimeType}');
      return null;
    }
  }

  /// The first name of [r] other computers can still use: a DNS name, or
  /// an address this computer has now.
  String? _hostOf(KeptViewerServer r) => r.names
      .where((n) => InternetAddress.tryParse(n) == null || _own.contains(n))
      .firstOrNull;

  ViewerRecordProblem? _problemOf(KeptViewerServer r) => switch (r) {
    _ when r.refused => .refused,
    _ when _ended(r) => .expired,
    _ when r.refusedName.isNotEmpty => .nameRefused,
    _
        when r.names.any((n) => InternetAddress.tryParse(n) != null) &&
            !r.names.any(_own.contains) =>
      .address,
    _ when _port != 0 && r.port != _port => .port,
    _ => null,
  };

  void _tellRecord() {
    if (_records == null) {
      return;
    }
    final r = _record;
    _listener.onRecord(
      offered: _offered,
      proposed: [
        ..._own,
        if (dnsNames([Platform.localHostname]) case [final name]
            when name.toLowerCase() != 'localhost')
          name.toLowerCase(),
      ],
      record: r == null
          ? null
          : ViewerRecord(
              id: r.id,
              name: r.name,
              names: r.names.lock,
              port: r.port,
              notAfter: r.notAfter,
              caFingerprint: certificateFingerprint(base64.decode(r.ca)),
              enabled: r.enabled,
              problem: _problemOf(r),
              refusedName: r.refusedName,
            ),
    );
  }

  /// Asks the gateway what it serves, and takes the record made at another
  /// address of the same broker (its site and its CA are the same).
  Future<void> refresh() async {
    if (_records == null) {
      return;
    }
    final gateway = _gateway;
    _own = await _lanAddresses();
    final info = await _info?.call();
    if (gateway == null || _gateway != gateway) {
      return;
    }
    if (info != null) {
      _offered = info.features.viewers;
      final ca = switch (info.ca) {
        final der? => base64.encode(der),
        null => null,
      };
      if (_record == null && ca != null) {
        final kept = await _records.read();
        if (_gateway != gateway || _record != null) {
          return;
        }
        _record = kept
            .where((r) => r.site == info.site && r.ca == ca)
            .firstOrNull;
        if (_record != null) {
          await _apply(restart: true);
          return;
        }
      }
    }
    _tellRecord();
  }

  /// A certificate request of a new key, for a registration. A
  /// registration whose answer was lost is asked again with the same key,
  /// so the gateway names the record it already has.
  ViewerRequest newRequest() {
    final key = _keys.read(_pending) ?? ViewerKey.make();
    _keys.write(_pending, key);
    return ViewerRequest(csr: key.request(), keySha256: key.sha256Hex);
  }

  /// Keeps the record the gateway made of [newRequest]'s key, in the place
  /// of the one before, whose id it answers.
  Future<void> keep(ViewerRegistered made, {required String site}) async {
    final gateway = _gateway;
    final key = _keys.read(_pending);
    if (gateway == null ||
        key == null ||
        key.sha256Hex != made.viewer.keySha256) {
      throw StateError('the record is not of the key asked with');
    }
    _keys
      ..write(key.sha256Hex, key)
      ..delete(_pending);
    final old = _record;
    await _put(
      KeptViewerServer(
        origin: gateway.origin,
        site: site,
        id: made.viewer.id,
        name: made.viewer.name,
        names: made.viewer.names,
        port: made.viewer.port,
        keySha256: key.sha256Hex,
        certificate: made.issue.certificate,
        ca: base64.encode(made.issue.ca),
        notAfter: made.issue.notAfter,
        enabled: made.viewer.enabled,
      ),
    );
    if (old != null) {
      _keys.delete(old.keySha256);
    }
  }

  /// The person enabled or disabled the record.
  Future<void> setEnabled({required bool enabled}) async {
    if (_record case final r?) {
      await _put(r.copyWith(enabled: enabled, refused: false));
    }
  }

  /// The record is removed: its key goes too.
  Future<void> forget() async {
    final r = _record;
    if (r != null) {
      await _put(null);
      _keys.delete(r.keySha256);
    }
  }

  /// What the gateway's list of records says of this one.
  Future<void> saw(List<GatewayViewer> all) async {
    final r = _record;
    if (r == null) {
      return;
    }
    final there = all.where((v) => v.id == r.id).firstOrNull;
    final now = there == null
        ? r.copyWith(refused: true)
        : r.copyWith(enabled: there.enabled, refused: false);
    if (now.enabled != r.enabled || now.refused != r.refused) {
      await _put(now);
    }
  }

  /// The site CA of the record in use (DER), for a file.
  Uint8List? get siteCa => switch (_record) {
    final r? => base64.decode(r.ca),
    null => null,
  };

  /// Keeps [next] as the record in use (null: none) and starts the server
  /// again with it.
  Future<void> _put(KeptViewerServer? next) async {
    final old = _record;
    _record = next;
    if (_records case final records?) {
      await records.write([
        for (final r in await records.read())
          if (r.id != old?.id && r.origin != next?.origin) r,
        ?next,
      ]);
    }
    await _apply(restart: true);
  }

  /// A record with less than [viewerCertificateRenewDays] left gets a new
  /// certificate for its key, by a request that key signs: no session and
  /// no admin is needed. A gateway that does not answer is asked again at
  /// the next [renewCheck].
  Future<void> _renewSite() async {
    final r = _standing;
    final gateway = _gateway;
    final client = _client?.call();
    final left = Duration(
      seconds: (r?.notAfter ?? 0) - _clock().millisecondsSinceEpoch ~/ 1000,
    );
    if (r == null ||
        gateway == null ||
        client == null ||
        left >= const Duration(days: viewerCertificateRenewDays)) {
      client?.close(force: true);
      return;
    }
    KeptViewerServer? next;
    try {
      final key = _keys.read(r.keySha256);
      if (key == null) {
        _log.warning('the key of the viewer server record is gone');
        next = r.copyWith(refused: true);
      } else {
        final issue = await WyrmGateway.viewerCertificate(
          gateway,
          r.id,
          key.request(),
          http: client,
        ).timeout(ViewerServer.quiet);
        next = r.copyWith(
          certificate: issue.certificate,
          ca: base64.encode(issue.ca),
          notAfter: issue.notAfter,
          refusedName: '',
        );
      }
    } on WyrmException catch (e) {
      _log.warning('renew the certificate of the site: ${e.code ?? e.status}');
      next = switch (e.viewerRefusal) {
        ViewerRefusal.viewerRefused => r.copyWith(refused: true),
        ViewerRefusal.nameRefused => r.copyWith(
          refusedName: e.facts.name ?? r.names.first,
        ),
        _ => null,
      };
    } on Object catch (e) {
      _log.warning('renew the certificate of the site: ${e.runtimeType}');
    } finally {
      client.close(force: true);
    }
    final same = _record?.id == r.id && _gateway == gateway;
    if (next != null &&
        same &&
        (next.notAfter != r.notAfter ||
            next.refused != r.refused ||
            next.refusedName != r.refusedName)) {
      await _put(next);
    }
  }

  /// While somebody is logged in: what the gateway serves, the record's
  /// certificate, and, while Studio's own certificate serves other
  /// computers, that one: one that came close to its end, or a computer
  /// that got another address, starts the server again. Called every
  /// [renewCheck].
  Future<void> renewIfDue() async {
    final host = _siteCertificate(_knownNow())?.host;
    await refresh();
    await _renewSite();
    if (_server == null || !_network) {
      return;
    }
    if (_records == null) {
      _own = await _lanAddresses();
    }
    // The site's certificate serves or not, and at which name: it ended,
    // or the computer got another address (or its old one back).
    final now = _siteCertificate(_knownNow())?.host;
    if (now != host || (now != null) != (_near != null)) {
      return _apply(restart: true);
    }
    if (_served == null) {
      return;
    }
    // Only asked here; the new pair is made in the service's own turn,
    // when the server starts again.
    final due = switch (_tlsDirectory) {
      final directory? => viewerCertificateDue(
        directory,
        _names,
        addresses: _addresses(_own),
        now: _clock().toUtc(),
      ),
      null => false,
    };
    if (due) {
      await _apply(restart: true);
    }
  }

  /// How often [renewIfDue] runs.
  static const renewCheck = Duration(hours: 1);

  void _dropPages() => _pages
    ..forEach(dropHandoffPage)
    ..clear();

  Future<void> _stop() async {
    final (server, near) = (_server, _near);
    _server = null;
    _near = null;
    _served = null;
    _dropPages();
    await server?.stop();
    await near?.stop();
    _open?.close(force: true);
    _open = null;
  }

  @override
  Future<void> dispose() async {
    await super.dispose();
    _renew?.cancel();
    _renew = null;
    _on = false;
    await _apply();
  }
}

/// The certificate of the site's CA as it serves: the name other computers
/// open, and what the server presents.
final class _SiteCertificate {
  const _SiteCertificate(this.host, this.context);

  final String host;
  final SecurityContext context;
}
