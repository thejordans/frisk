import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:image_picker/image_picker.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';

/// Asks the device for photos: its camera, or its photo library (files on a
/// computer). Replaced in tests. No permission is asked for the library: we only get
/// what is picked, and not where it was taken.
Future<List<Uint8List>> Function({required bool camera}) pickPhotos =
    ({required camera}) async {
      final picker = ImagePicker();
      final files = camera
          ? [
              ?await picker.pickImage(
                source: ImageSource.camera,
                requestFullMetadata: false,
              ),
            ]
          : await picker.pickMultiImage(requestFullMetadata: false);
      return [for (final f in files) await f.readAsBytes()];
    };

/// Reads a photo as the platform can (HEIC on Apple's too), upright and no larger
/// than kept, and gives its pixels to the core.
Future<DraftPhoto> preparePhoto(Uint8List file) async {
  final max = core.photoMax();
  final codec = await ui.instantiateImageCodecWithSize(
    await ui.ImmutableBuffer.fromUint8List(file),
    getTargetSize: (w, h) => w <= max && h <= max
        ? const ui.TargetImageSize()
        : w > h
        ? ui.TargetImageSize(width: max)
        : ui.TargetImageSize(height: max),
  );
  final image = (await codec.getNextFrame()).image;
  try {
    final data = await image.toByteData();
    return await core.draftPhoto(
      rgba: data!.buffer.asUint8List(),
      width: image.width,
      height: image.height,
    );
  } finally {
    image.dispose();
    codec.dispose();
  }
}
