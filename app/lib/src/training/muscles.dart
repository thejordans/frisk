import 'package:material_ui/material_ui.dart';

import '../log/body_figure.dart';
import '../ui/widgets.dart';

/// The muscles as they are drawn on the left side (the right is its mirror), by their keys
/// in the core: from the front, and from the back.
final _front = <String, Path>{
  'shoulders': Path()
    ..moveTo(73, 101)
    ..quadraticBezierTo(84, 90, 95, 94)
    ..quadraticBezierTo(82, 102, 79, 122)
    ..lineTo(69, 122)
    ..close(),
  'chest': Path()
    ..moveTo(118, 102)
    ..quadraticBezierTo(99, 96, 88, 106)
    ..quadraticBezierTo(81, 124, 93, 132)
    ..quadraticBezierTo(110, 136, 118, 126)
    ..close(),
  'biceps': Path()
    ..moveTo(69, 128)
    ..lineTo(79, 128)
    ..lineTo(71, 162)
    ..lineTo(62, 162)
    ..close(),
  'forearms': Path()
    ..moveTo(61, 168)
    ..lineTo(70, 168)
    ..lineTo(62, 204)
    ..lineTo(53, 204)
    ..close(),
  'abs': Path()
    ..moveTo(104, 140)
    ..lineTo(118, 140)
    ..lineTo(118, 196)
    ..lineTo(108, 196)
    ..quadraticBezierTo(100, 170, 104, 140)
    ..close(),
  'hips': Path()
    ..moveTo(86, 208)
    ..quadraticBezierTo(100, 204, 118, 208)
    ..lineTo(114, 220)
    ..quadraticBezierTo(100, 212, 84, 222)
    ..close(),
  'quads': Path()
    ..moveTo(84, 228)
    ..quadraticBezierTo(100, 218, 115, 234)
    ..lineTo(112, 300)
    ..quadraticBezierTo(100, 322, 90, 306)
    ..quadraticBezierTo(82, 262, 84, 228)
    ..close(),
};
final _back = <String, Path>{
  'shoulders': Path()
    ..moveTo(73, 101)
    ..quadraticBezierTo(84, 90, 95, 94)
    ..quadraticBezierTo(82, 102, 79, 120)
    ..lineTo(69, 120)
    ..close(),
  'back': Path()
    ..moveTo(118, 96)
    ..quadraticBezierTo(100, 94, 88, 108)
    ..lineTo(90, 146)
    ..quadraticBezierTo(92, 160, 104, 168)
    ..lineTo(118, 172)
    ..close(),
  'triceps': Path()
    ..moveTo(69, 126)
    ..lineTo(79, 126)
    ..lineTo(71, 162)
    ..lineTo(62, 162)
    ..close(),
  'forearms': Path()
    ..moveTo(61, 168)
    ..lineTo(70, 168)
    ..lineTo(62, 204)
    ..lineTo(53, 204)
    ..close(),
  'lower_back': Path()
    ..moveTo(118, 176)
    ..lineTo(104, 174)
    ..quadraticBezierTo(100, 188, 100, 200)
    ..lineTo(118, 204)
    ..close(),
  'glutes': Path()
    ..moveTo(118, 210)
    ..quadraticBezierTo(96, 202, 86, 218)
    ..quadraticBezierTo(82, 242, 100, 246)
    ..quadraticBezierTo(116, 244, 118, 236)
    ..close(),
  'hamstrings': Path()
    ..moveTo(85, 254)
    ..quadraticBezierTo(100, 246, 114, 256)
    ..lineTo(111, 318)
    ..quadraticBezierTo(100, 330, 91, 318)
    ..close(),
  'calves': Path()
    ..moveTo(88, 336)
    ..quadraticBezierTo(98, 328, 109, 338)
    ..lineTo(106, 384)
    ..quadraticBezierTo(98, 394, 91, 384)
    ..close(),
};

/// A body from the front and the back, with what is trained in green: 0–1, by muscle.
class MuscleFigure extends StatelessWidget {
  const MuscleFigure(this.share, {super.key, this.height = 230});
  final Map<String, double> share;
  final double height;

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: Row(
      mainAxisAlignment: MainAxisAlignment.center,
      spacing: 14,
      children: [
        for (final side in [_front, _back])
          CustomPaint(
            size: Size(height * 172 / 412, height),
            painter: _Body(
              side,
              share,
              fill: context.colors.primaryContainer,
              edge: context.colors.primary,
            ),
          ),
      ],
    ),
  );
}

class _Body extends CustomPainter {
  const _Body(
    this.muscles,
    this.share, {
    required this.fill,
    required this.edge,
  });
  final Map<String, Path> muscles;
  final Map<String, double> share;
  final Color fill, edge;

  @override
  void paint(Canvas canvas, Size size) {
    canvas
      ..scale(size.height / 412)
      ..translate(-34, -10);
    final inside = Paint()..color = fill;
    final around = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 2.4
      ..strokeJoin = StrokeJoin.round
      ..color = edge;
    for (final p in [inside, around]) {
      canvas
        ..drawPath(bodyShape, p)
        ..drawCircle(headAt, headSize, p);
    }
    for (final MapEntry(:key, :value) in muscles.entries) {
      final much = (share[key] ?? 0).clamp(0.0, 1.0);
      final p = Paint()
        // one not trained can still be seen
        ..color = edge.withValues(alpha: much == 0 ? 0.14 : 0.35 + 0.65 * much);
      canvas
        ..drawPath(value, p)
        ..save()
        ..translate(240, 0)
        ..scale(-1, 1)
        ..drawPath(value, p)
        ..restore();
    }
  }

  @override
  bool shouldRepaint(_Body old) =>
      old.share != share || old.edge != edge || old.fill != fill;
}
