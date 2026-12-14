import 'dart:convert';
import 'dart:io';

import 'package:basic_utils/basic_utils.dart';
import 'package:crypto/crypto.dart';

/// Studio's own certificate for sharing views off this computer
/// (ADR 0057 decision 4): a P-256 key pair and a certificate it signs
/// itself. A browser cannot check it against an authority, so it warns;
/// the person compares the [fingerprint] the warning shows with the one
/// Studio shows.
final class ViewerCertificate {
  const ViewerCertificate({required this.certPem, required this.keyPem});

  final String certPem;

  /// The private key. It is written to no log and shown nowhere.
  final String keyPem;

  /// SHA-256 of the certificate (its DER), as browsers print it:
  /// `AB:CD:…`, 32 octets.
  String get fingerprint {
    final body = const LineSplitter()
        .convert(certPem)
        .map((l) => l.trim())
        .where((l) => l.isNotEmpty && !l.startsWith('-----'))
        .join();
    final digest = sha256.convert(base64.decode(body)).bytes;
    return [
      for (final b in digest) b.toRadixString(16).padLeft(2, '0'),
    ].join(':').toUpperCase();
  }

  /// What a server presents with it.
  SecurityContext context() => SecurityContext()
    ..useCertificateChainBytes(utf8.encode(certPem))
    ..usePrivateKeyBytes(utf8.encode(keyPem));

  @override
  String toString() => 'ViewerCertificate($fingerprint)';
}

/// How long a certificate Studio makes is good for.
const viewerCertificateDays = 825;

/// A new key pair and its self-signed certificate for [names] (the
/// computer's names; the first is the subject), good from one day before
/// [now].
ViewerCertificate makeViewerCertificate(
  List<String> names, {
  required DateTime now,
}) {
  final pair = CryptoUtils.generateEcKeyPair();
  final private = pair.privateKey as ECPrivateKey;
  final subject = {'CN': names.first, 'O': 'WYRM Studio'};
  final csr = X509Utils.generateEccCsrPem(
    subject,
    private,
    pair.publicKey as ECPublicKey,
    san: names,
  );
  return ViewerCertificate(
    certPem: X509Utils.generateSelfSignedCertificate(
      private,
      csr,
      viewerCertificateDays,
      sans: names,
      serialNumber: '${now.microsecondsSinceEpoch}',
      notBefore: now.subtract(const Duration(days: 1)),
    ),
    keyPem: CryptoUtils.encodeEcPrivateKeyToPem(private),
  );
}

/// The certificate kept in [directory] (`viewer.crt`, `viewer.key`), made
/// and kept there on the first call; a pair that no longer reads is made
/// again. With no [directory] it is made for this run only.
ViewerCertificate keptViewerCertificate(
  String? directory,
  List<String> names, {
  required DateTime now,
}) {
  if (directory == null) {
    return makeViewerCertificate(names, now: now);
  }
  final cert = File('$directory/viewer.crt');
  final key = File('$directory/viewer.key');
  if (cert.existsSync() && key.existsSync()) {
    final kept = ViewerCertificate(
      certPem: cert.readAsStringSync(),
      keyPem: key.readAsStringSync(),
    );
    try {
      if (!ownerOnly(key)) {
        // somebody else could read it: not used, a new pair below
        throw FileSystemException('the key file is not private', key.path);
      }
      kept
        ..context()
        ..fingerprint;
      return kept;
    } on Object {
      // made again below
    }
  }
  final made = makeViewerCertificate(names, now: now);
  Directory(directory).createSync(recursive: true);
  // The key goes into a new file that is the owner's alone before the key
  // is in it, then takes the name: a file somebody else may read never
  // holds it. Windows has no mode; the file takes the rights of the
  // user's own settings directory.
  final fresh = File('${key.path}.new');
  if (fresh.existsSync()) {
    fresh.deleteSync();
  }
  fresh.writeAsStringSync('');
  try {
    if (!Platform.isWindows) {
      final done = Process.runSync('chmod', ['600', fresh.path]);
      if (done.exitCode != 0 || !ownerOnly(fresh)) {
        throw FileSystemException('the key file is not private', key.path);
      }
    }
    fresh
      ..writeAsStringSync(made.keyPem, flush: true)
      ..renameSync(key.path);
  } on Object {
    if (fresh.existsSync()) {
      fresh.deleteSync();
    }
    rethrow;
  }
  cert.writeAsStringSync(made.certPem, flush: true);
  return made;
}

/// Whether only its owner may read or write [file] (no mode on Windows:
/// true).
bool ownerOnly(File file) =>
    Platform.isWindows || file.statSync().mode & 0x3F == 0;
