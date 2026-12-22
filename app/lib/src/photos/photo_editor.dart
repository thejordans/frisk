import 'dart:io';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'crop.dart';

typedef PhotoEdit = ({int turns, CropBox? crop});

/// Turning and cropping a photo; always from the untouched one, so "Original" undoes
/// it however long ago it was done. Null when nothing was chosen.
Future<PhotoEdit?> editPhoto(BuildContext context, DraftPhoto p) =>
    Navigator.push<PhotoEdit>(
      context,
      MaterialPageRoute(
        fullscreenDialog: true,
        builder: (_) => _PhotoEditor(p),
      ),
    );

class _PhotoEditor extends StatefulWidget {
  const _PhotoEditor(this.p);
  final DraftPhoto p;

  @override
  State<_PhotoEditor> createState() => _PhotoEditorState();
}

class _PhotoEditorState extends State<_PhotoEditor> {
  /// Half of a handle's touch area: the room kept around the photo.
  static const _reach = 24.0;

  late final _image = FileImage(File(widget.p.path!));
  late int _turns = widget.p.quarterTurns;
  late CropBox _box = widget.p.crop ?? wholePhoto;

  /// Width / height; null = any.
  double? _shape;

  /// The photo as it is, not turned.
  Size? _size;
  bool _failed = false;

  late final _stream = _image.resolve(ImageConfiguration.empty);
  late final _listener = ImageStreamListener((i, _) {
    final s = Size(i.image.width.toDouble(), i.image.height.toDouble());
    i.dispose();
    if (mounted) setState(() => _size = s);
  }, onError: (_, _) => mounted ? setState(() => _failed = true) : null);

  // ---- while dragging
  late CropBox _start;
  Offset _moved = Offset.zero;

  @override
  void initState() {
    super.initState();
    _stream.addListener(_listener);
  }

  @override
  void dispose() {
    _stream.removeListener(_listener);
    super.dispose();
  }

  Size get _turned => _turns.isOdd ? _size!.flipped : _size!;

  void _turn(bool right) => setState(() {
    _box = turnCrop(_box, right: right);
    _turns = (_turns + (right ? 1 : 3)) % 4;
    if (_shape != null) _shape = 1 / _shape!;
  });

  void _setShape(double? s) => setState(() {
    _shape = s;
    if (s != null) _box = shapeCrop(_box, s, _turned);
  });

  Widget _grip(Grip grip, Size on, Widget child) => GestureDetector(
    behavior: HitTestBehavior.opaque,
    onPanStart: (_) {
      _start = _box;
      _moved = Offset.zero;
    },
    onPanUpdate: (d) => setState(() {
      _moved += Offset(d.delta.dx / on.width, d.delta.dy / on.height);
      _box = dragCrop(_start, grip, _moved, shape: _shape, photo: _turned);
    }),
    child: child,
  );

  Widget _stage(BoxConstraints room) {
    final photo = _turned;
    final scale = math.max(
      0.0,
      math.min(
        (room.maxWidth - 2 * _reach) / photo.width,
        (room.maxHeight - 2 * _reach) / photo.height,
      ),
    );
    final on = photo * scale;
    final r = Rect.fromLTWH(
      _reach + _box.x * on.width,
      _reach + _box.y * on.height,
      _box.w * on.width,
      _box.h * on.height,
    );
    return SizedBox(
      width: on.width + 2 * _reach,
      height: on.height + 2 * _reach,
      child: Stack(
        children: [
          Positioned.fill(
            left: _reach,
            top: _reach,
            right: _reach,
            bottom: _reach,
            child: RotatedBox(
              quarterTurns: _turns,
              child: Image(
                image: _image,
                fit: BoxFit.fill,
                gaplessPlayback: true,
                excludeFromSemantics: true,
              ),
            ),
          ),
          Positioned.fill(
            child: IgnorePointer(
              child: CustomPaint(painter: _Shade(r, _reach)),
            ),
          ),
          Positioned.fromRect(
            rect: r,
            child: _grip(Grip.move, on, const SizedBox.expand()),
          ),
          for (final g in Grip.values.skip(1))
            Positioned.fromRect(
              rect: Rect.fromCircle(
                center: Offset(
                  g.dx < 0 ? r.left : r.right,
                  g.dy < 0 ? r.top : r.bottom,
                ),
                radius: _reach,
              ),
              child: _grip(
                g,
                on,
                Center(
                  child: Container(
                    key: ValueKey(g),
                    width: 18,
                    height: 18,
                    decoration: BoxDecoration(
                      color: Colors.white,
                      shape: BoxShape.circle,
                      border: Border.all(
                        color: context.colors.primary,
                        width: 3,
                      ),
                    ),
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final untouched = _turns == 0 && isWhole(_box);
    final shape = switch (_shape) {
      null => 'free',
      1 => '1:1',
      _ => '4:3',
    };
    return Scaffold(
      appBar: AppBar(
        title: Text(l.cropPhoto),
        actions: [
          Padding(
            padding: const EdgeInsets.only(right: 12),
            child: FilledButton(
              onPressed: _size == null
                  ? null
                  : () => Navigator.pop<PhotoEdit>(context, (
                      turns: _turns,
                      crop: isWhole(_box) ? null : _box,
                    )),
              child: Text(l.ready),
            ),
          ),
        ],
      ),
      body: SafeArea(
        child: Column(
          children: [
            Expanded(
              child: Center(
                child: _failed
                    ? Text(l.errPhoto)
                    : _size == null
                    ? const CircularProgressIndicator()
                    : LayoutBuilder(builder: (_, room) => _stage(room)),
              ),
            ),
            if (_size != null)
              Padding(
                padding: const EdgeInsets.fromLTRB(12, 4, 12, 16),
                child: Wrap(
                  alignment: WrapAlignment.center,
                  crossAxisAlignment: WrapCrossAlignment.center,
                  spacing: 8,
                  runSpacing: 8,
                  children: [
                    IconButton(
                      icon: const Icon(Icons.rotate_left),
                      tooltip: l.turnLeft,
                      onPressed: () => _turn(false),
                    ),
                    IconButton(
                      icon: const Icon(Icons.rotate_right),
                      tooltip: l.turnRight,
                      onPressed: () => _turn(true),
                    ),
                    for (final (key, name, value) in [
                      ('free', l.shapeFree, null),
                      ('4:3', '4:3', 4 / 3),
                      ('1:1', '1:1', 1.0),
                    ])
                      ChoiceChip(
                        label: Text(name),
                        selected: shape == key,
                        showCheckmark: false,
                        onSelected: (_) => _setShape(value),
                      ),
                    TextButton.icon(
                      onPressed: untouched
                          ? null
                          : () => setState(() {
                              _turns = 0;
                              _box = wholePhoto;
                              _shape = null;
                            }),
                      icon: const Icon(Icons.undo),
                      label: Text(l.originalPhoto),
                    ),
                  ],
                ),
              ),
          ],
        ),
      ),
    );
  }
}

/// Darkens what is cut away and draws the crop's edge.
class _Shade extends CustomPainter {
  const _Shade(this.crop, this.inset);
  final Rect crop;
  final double inset;

  @override
  void paint(Canvas canvas, Size size) {
    canvas
      ..drawPath(
        Path()
          ..fillType = PathFillType.evenOdd
          ..addRect((Offset.zero & size).deflate(inset))
          ..addRect(crop),
        Paint()..color = const Color(0x99000000),
      )
      ..drawRect(
        crop,
        Paint()
          ..color = Colors.white
          ..style = PaintingStyle.stroke
          ..strokeWidth = 2,
      );
  }

  @override
  bool shouldRepaint(_Shade old) => old.crop != crop || old.inset != inset;
}
