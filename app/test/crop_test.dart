import 'dart:ui';

import 'package:flutter_test/flutter_test.dart';
import 'package:frisk/src/photos/crop.dart';
import 'package:frisk/src/rust/third_party/frisk_core/app/view.dart';

void main() {
  const photo = Size(4000, 3000);
  const box = CropBox(x: 0.1, y: 0.2, w: 0.5, h: 0.4);
  Matcher near(double x, double y, double w, double h) => isA<CropBox>()
      .having((c) => c.x, 'x', closeTo(x, 1e-9))
      .having((c) => c.y, 'y', closeTo(y, 1e-9))
      .having((c) => c.w, 'w', closeTo(w, 1e-9))
      .having((c) => c.h, 'h', closeTo(h, 1e-9));

  test('a crop turns with the photo, and back', () {
    final right = turnCrop(box, right: true);
    expect(right, near(0.4, 0.1, 0.4, 0.5));
    expect(turnCrop(right, right: false), near(0.1, 0.2, 0.5, 0.4));
  });

  test('a shape takes as much of the photo as it can', () {
    expect(shapeCrop(wholePhoto, 4 / 3, photo), near(0, 0, 1, 1));
    expect(shapeCrop(wholePhoto, 1, photo), near(0.125, 0, 0.75, 1));
    // near where the crop was
    expect(shapeCrop(box, 1, photo), near(0, 0, 0.75, 1));
  });

  test('dragging stays inside the photo', () {
    CropBox drag(Grip g, Offset by, [double? shape]) =>
        dragCrop(box, g, by, shape: shape, photo: photo);
    expect(drag(Grip.move, const Offset(9, 0.1)), near(0.5, 0.3, 0.5, 0.4));
    expect(
      drag(Grip.bottomRight, const Offset(0.1, 9)),
      near(0.1, 0.2, 0.6, 0.8),
    );
    expect(drag(Grip.topLeft, const Offset(-9, 0.1)), near(0, 0.3, 0.6, 0.3));
    // not turned inside out
    expect(
      drag(Grip.topLeft, const Offset(9, 9)),
      near(0.52, 0.52, 0.08, 0.08),
    );
    // a square stays one, and inside: 0.6 of the height is left below the corner
    final c = drag(Grip.bottomRight, const Offset(9, 0), 1);
    expect(c.w * photo.width, closeTo(c.h * photo.height, 1e-6));
    expect(c.y + c.h, closeTo(1, 1e-9));
  });
}
