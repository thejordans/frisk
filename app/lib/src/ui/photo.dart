import 'dart:io';
import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../rust/third_party/frisk_core/app/view.dart';
import 'theme.dart';

/// A photo from the blob folder, turned and cropped as in the editor, filling its
/// place. Null (or a file that can't be read): a picture of a plate.
class Photo extends StatelessWidget {
  const Photo(this.photo, {super.key, this.pixels = 640});

  final PhotoView? photo;

  /// How wide it is decoded: no more than it is shown, to save memory.
  final int pixels;

  @override
  Widget build(BuildContext context) {
    final none = ColoredBox(
      color: context.colors.primaryContainer,
      child: Center(
        child: Icon(
          Icons.restaurant,
          color: context.colors.primary.withValues(alpha: 0.5),
        ),
      ),
    );
    final p = photo;
    if (p == null) return none;
    if (p.crop != null) return _Cropped(p, pixels: pixels, none: none);
    return RotatedBox(
      quarterTurns: p.quarterTurns,
      child: Image.file(
        File(p.path),
        fit: BoxFit.cover,
        width: double.infinity,
        height: double.infinity,
        cacheWidth: pixels,
        excludeFromSemantics: true,
        errorBuilder: (_, _, _) => none,
      ),
    );
  }
}

/// The same with only a part of it shown.
class _Cropped extends StatefulWidget {
  const _Cropped(this.photo, {required this.pixels, required this.none});
  final PhotoView photo;
  final int pixels;
  final Widget none;

  @override
  State<_Cropped> createState() => _CroppedState();
}

class _CroppedState extends State<_Cropped> {
  ImageStream? _stream;
  ImageInfo? _image;
  late final _listener = ImageStreamListener(
    (i, _) => setState(() {
      _image?.dispose();
      _image = i;
    }),
    onError: (_, _) {}, // the plate stays
  );

  void _load() {
    final whole = (widget.pixels / widget.photo.crop!.w).round();
    final stream = ResizeImage(
      FileImage(File(widget.photo.path)),
      width: math.min(whole, 2048),
    ).resolve(createLocalImageConfiguration(context));
    if (stream.key == _stream?.key) return;
    _stream?.removeListener(_listener);
    _stream = stream..addListener(_listener);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _load();
  }

  @override
  void didUpdateWidget(_Cropped old) {
    super.didUpdateWidget(old);
    _load();
  }

  @override
  void dispose() {
    _stream?.removeListener(_listener);
    _image?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => _image == null
      ? widget.none
      : CustomPaint(
          size: Size.infinite,
          painter: _CropPainter(
            _image!.image,
            widget.photo.quarterTurns,
            widget.photo.crop!,
          ),
        );
}

class _CropPainter extends CustomPainter {
  const _CropPainter(this.image, this.turns, this.crop);
  final ui.Image image;
  final int turns;
  final CropBox crop;

  @override
  void paint(Canvas canvas, Size size) {
    final own = Size(image.width.toDouble(), image.height.toDouble());
    final turned = turns.isOdd ? own.flipped : own;
    final part = Rect.fromLTWH(
      crop.x * turned.width,
      crop.y * turned.height,
      crop.w * turned.width,
      crop.h * turned.height,
    );
    canvas
      ..clipRect(Offset.zero & size)
      ..translate(size.width / 2, size.height / 2)
      ..scale(math.max(size.width / part.width, size.height / part.height))
      ..translate(
        turned.width / 2 - part.center.dx,
        turned.height / 2 - part.center.dy,
      )
      ..rotate(turns * math.pi / 2)
      ..drawImage(
        image,
        Offset(-own.width / 2, -own.height / 2),
        Paint()..filterQuality = FilterQuality.medium,
      );
  }

  @override
  bool shouldRepaint(_CropPainter old) =>
      old.image != image || old.turns != turns || old.crop != crop;
}
