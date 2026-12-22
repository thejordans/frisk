import 'dart:math' as math;
import 'dart:ui';

import '../rust/third_party/frisk_core/app/view.dart';

/// The arithmetic of cropping: a box in fractions of the turned photo, whose size
/// (`photo`) is only needed to keep a shape.

const wholePhoto = CropBox(x: 0, y: 0, w: 1, h: 1);

/// The smallest a side can be made.
const _min = 0.08;

/// What of the crop box is dragged: all of it, or a corner.
enum Grip {
  move(0, 0),
  topLeft(-1, -1),
  topRight(1, -1),
  bottomLeft(-1, 1),
  bottomRight(1, 1);

  const Grip(this.dx, this.dy);
  final int dx, dy;
}

/// The crop when the photo is turned a quarter: it turns along.
CropBox turnCrop(CropBox c, {required bool right}) => right
    ? CropBox(x: 1 - (c.y + c.h), y: c.x, w: c.h, h: c.w)
    : CropBox(x: c.y, y: 1 - (c.x + c.w), w: c.h, h: c.w);

/// The largest box of a shape (width / height) in the photo, centred as near the
/// old one as there is room for.
CropBox shapeCrop(CropBox c, double shape, Size photo) {
  final w = math.min(photo.width, photo.height * shape);
  final h = w / shape;
  final x = (c.x + c.w / 2) * photo.width - w / 2;
  final y = (c.y + c.h / 2) * photo.height - h / 2;
  return CropBox(
    x: x.clamp(0, photo.width - w) / photo.width,
    y: y.clamp(0, photo.height - h) / photo.height,
    w: w / photo.width,
    h: h / photo.height,
  );
}

/// `start` after `grip` was dragged `by` (fractions of the photo).
CropBox dragCrop(
  CropBox start,
  Grip grip,
  Offset by, {
  double? shape,
  required Size photo,
}) {
  final CropBox(:x, :y, :w, :h) = start;
  if (grip == Grip.move) {
    return CropBox(
      x: (x + by.dx).clamp(0.0, math.max(0.0, 1 - w)),
      y: (y + by.dy).clamp(0.0, math.max(0.0, 1 - h)),
      w: w,
      h: h,
    );
  }
  // the opposite corner stays; there is this much room from it
  final roomW = grip.dx > 0 ? 1 - x : x + w;
  final roomH = grip.dy > 0 ? 1 - y : y + h;
  double nw = (w + by.dx * grip.dx)
      .clamp(math.min(_min, roomW), roomW)
      .toDouble();
  double nh = (h + by.dy * grip.dy)
      .clamp(math.min(_min, roomH), roomH)
      .toDouble();
  if (shape != null) {
    // the height follows the width
    nw = math.min(nw, roomH * photo.height * shape / photo.width);
    nh = nw * photo.width / shape / photo.height;
  }
  return CropBox(
    x: grip.dx > 0 ? x : x + w - nw,
    y: grip.dy > 0 ? y : y + h - nh,
    w: nw,
    h: nh,
  );
}

bool isWhole(CropBox c) =>
    c.x < 0.001 && c.y < 0.001 && c.w > 0.999 && c.h > 0.999;
