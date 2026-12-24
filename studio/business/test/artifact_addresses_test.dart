// What the trust dialog of an HTML page lists (ADR 0058, amendment 5): a
// plain search of the text, and what it cannot see.
import 'package:business/wyrm/artifacts/artifact_addresses.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('addresses in attributes, CSS and the strings of scripts are found, '
      'hosts first and each once', () {
    final found = addressesIn([
      r'''
<a href="mailto:ops@example.org?subject=x">write</a>
<img src="https://Pictures.example.com/a.png?x=1">
<img src='//cdn.example.net/b.png'>
<div style="background: url(http://pictures.example.com:8080/c.png)"></div>
<style>@import url("//fonts.example.io/f.css"); p { background: url(wss://live.example.com/s) }</style>
<script>
  const a = "https:\/\/escaped.example.com\/x";
  const b = 'ws://user:secret@socket.example.com:9000/feed';
  const c = `https://again.example.com/${id}`;
  const ice = {urls: 'stun:stun.example.org:3478'};
  // a comment is no address
  location.href = "tel:+380441234567";
</script>''',
      '<a href="https://pictures.example.com/again">twice</a>',
    ]);
    expect(found.shown, [
      'pictures.example.com',
      'pictures.example.com:8080',
      'live.example.com',
      'escaped.example.com',
      'socket.example.com:9000',
      'again.example.com',
      'cdn.example.net',
      'fonts.example.io',
      'stun.example.org:3478',
      'mailto:ops@example.org?subject=x',
      'tel:+380441234567',
    ]);
    expect(found.more, 0);
  });

  test('a page without an address has none', () {
    final found = addressesIn(const [
      '<!doctype html><h1>Plan</h1><p>1 // 2 and a/b</p>',
      '<script>wyrm.subscribe(["wy/s/downstream/x/t"], () => {});</script>',
    ]);
    expect(found.shown, isEmpty);
    expect(found.more, 0);
  });

  test('an address that code puts together is not found', () {
    // why the dialog says so whatever the list holds
    final found = addressesIn(const [
      '<script>const h = ["evil", "example", "com"].join(".");',
      'new Image().src = "ht" + "tps:" + "/" + "/" + h + "/?" + secret;',
      'const k = atob("aHR0cHM6Ly9ldmlsLmV4YW1wbGUuY29t");</script>',
    ]);
    expect(found.shown, isEmpty);
  });

  test('the list is bounded, long addresses are cut and characters nobody '
      'sees are written out', () {
    final found = addressesIn([
      [for (var i = 0; i < 40; i++) 'https://h$i.example.com/'].join(' '),
      'https://${'a' * 200}.example.com/',
      'mailto:a\u202eb@example.com',
    ]);
    expect(found.shown, hasLength(PageAddresses.limit));
    expect(found.shown.first, 'h0.example.com');
    expect(found.more, 42 - PageAddresses.limit);
    final long = addressesIn(['https://${'a' * 200}.example.com/'])
        .shown
        .single;
    expect(long, hasLength(PageAddresses.length + 1));
    expect(long, endsWith('…'));
    expect(
      addressesIn(['mailto:a\u202eb@example.com']).shown.single,
      r'mailto:a\u202eb@example.com',
    );
  });
}
