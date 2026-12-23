import 'dart:io';

// Files only the person who runs Studio reads: its keys.

/// Makes [folder] the owner's alone before a key is in it: no other user
/// can open a file there at any moment, whatever mode a new file gets.
/// Throws when it cannot.
void privateFolder(Directory folder) {
  folder.createSync(recursive: true);
  if (!Platform.isWindows) {
    final done = Process.runSync('chmod', ['700', folder.path]);
    if (done.exitCode != 0 || folder.statSync().mode & 0x3F != 0) {
      throw FileSystemException('the key folder is not private', folder.path);
    }
  }
}

/// Writes [text] to [file] so that only its owner ever reads it: a new
/// file is made private while it is empty, and takes [file]'s place.
void writePrivate(File file, String text) {
  final fresh = File('${file.path}.new');
  if (fresh.existsSync()) {
    fresh.deleteSync();
  }
  fresh.writeAsStringSync('');
  try {
    if (!Platform.isWindows) {
      final done = Process.runSync('chmod', ['600', fresh.path]);
      if (done.exitCode != 0 || !ownerOnly(fresh)) {
        throw FileSystemException('the key file is not private', file.path);
      }
    }
    fresh
      ..writeAsStringSync(text, flush: true)
      ..renameSync(file.path);
  } on Object {
    if (fresh.existsSync()) {
      fresh.deleteSync();
    }
    rethrow;
  }
}

/// Whether [file] is a plain file only its owner may read or write (no
/// mode on Windows: any plain file).
bool ownerOnly(File file) {
  // a file itself, not a link to one somewhere else
  if (FileSystemEntity.typeSync(file.path, followLinks: false) !=
      FileSystemEntityType.file) {
    return false;
  }
  return Platform.isWindows || file.statSync().mode & 0x3F == 0;
}
