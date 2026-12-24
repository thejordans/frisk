import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:frisk/src/ui/icons.dart';

/// The room on each side of what an icon draws, of 240.
Future<({int left, int top, int right, int bottom})> _room(
  IconData icon,
) async {
  const size = 240;
  final recorder = ui.PictureRecorder();
  TextPainter(
      textDirection: TextDirection.ltr,
      text: TextSpan(
        text: String.fromCharCode(icon.codePoint),
        style: TextStyle(
          fontFamily: icon.fontFamily,
          fontSize: size.toDouble(),
          height: 1,
          color: const Color(0xFF000000),
        ),
      ),
    )
    ..layout()
    ..paint(Canvas(recorder), Offset.zero);
  final image = await recorder.endRecording().toImage(size, size);
  final pixels = (await image.toByteData())!;
  var (left, top, right, bottom) = (size, size, size, size);
  for (var y = 0; y < size; y++) {
    for (var x = 0; x < size; x++) {
      if (pixels.getUint8((y * size + x) * 4 + 3) < 128) continue;
      if (x < left) left = x;
      if (y < top) top = y;
      if (size - 1 - x < right) right = size - 1 - x;
      if (size - 1 - y < bottom) bottom = size - 1 - y;
    }
  }
  return (left: left, top: top, right: right, bottom: bottom);
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  // the font once said that every icon begins at its left edge, and all of them were
  // drawn that much beside their place
  test('icons are drawn in the middle of their place', () async {
    final font = File('assets/fonts/FriskIcons.ttf').readAsBytesSync();
    await (FontLoader(
      'FriskIcons',
    )..addFont(Future.value(ByteData.sublistView(font)))).load();
    for (final (name, icon) in [
      ('menu', Ic.menu),
      ('bookmark', Ic.bookmark),
      ('bookmarkFill', Ic.bookmarkFill),
      ('dice', Ic.dice),
      ('close', Ic.close),
      ('plus', Ic.plus),
      ('minusBold', Ic.minusBold),
      ('settings', Ic.settings),
      ('scale', Ic.scale),
      ('more', Ic.more),
    ]) {
      final r = await _room(icon);
      expect(r.left, lessThan(100), reason: '$name is drawn');
      expect(r.left, closeTo(r.right, 2), reason: '$name, from side to side');
      expect(r.top, closeTo(r.bottom, 2), reason: '$name, up and down');
    }
  });
}
