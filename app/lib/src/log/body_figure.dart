import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../ui/widgets.dart';

/// Where to put the tape: a body with a line at each place, and each in words.
class BodyFigure extends StatelessWidget {
  const BodyFigure({super.key});

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 6,
      children: [
        ExcludeSemantics(
          child: Center(
            child: CustomPaint(
              size: const Size(230, 330),
              painter: _Figure(
                names: [
                  l.mNeck,
                  l.mChest,
                  l.mArm,
                  l.mWaist,
                  l.mHips,
                  l.mThigh,
                  l.mCalf,
                ],
                fill: context.colors.primaryContainer,
                edge: context.colors.primary,
                tape: context.frisk.copper,
                line: context.frisk.line,
                text: context.text.labelMedium!,
                scaler: MediaQuery.textScalerOf(context),
              ),
            ),
          ),
        ),
        const SizedBox(height: 4),
        for (final (name, how) in [
          (l.mWaist, l.howWaist),
          (l.mHips, l.howHips),
          (l.mNeck, l.howNeck),
          (l.mChest, l.howChest),
          (l.mArm, l.howArm),
          (l.mThigh, l.howThigh),
          (l.mCalf, l.howCalf),
        ])
          Text.rich(
            TextSpan(
              text: '$name: ',
              style: context.small.copyWith(
                fontWeight: FontWeight.w700,
                color: context.colors.onSurface,
              ),
              children: [TextSpan(text: how, style: context.small)],
            ),
          ),
      ],
    );
  }
}

/// A body from the front (or the back), in a box of 240 × 430; the head by itself.
final bodyShape = Path()
  ..moveTo(108, 66)
  ..lineTo(108, 82)
  ..quadraticBezierTo(80, 86, 72, 100)
  ..lineTo(52, 190)
  ..lineTo(44, 238)
  ..quadraticBezierTo(52, 246, 60, 238)
  ..lineTo(70, 194)
  ..lineTo(84, 138)
  ..quadraticBezierTo(88, 176, 82, 204)
  ..quadraticBezierTo(74, 236, 78, 270)
  ..lineTo(84, 340)
  ..lineTo(86, 412)
  ..quadraticBezierTo(98, 420, 108, 412)
  ..lineTo(114, 340)
  ..lineTo(120, 262)
  ..lineTo(126, 340)
  ..lineTo(132, 412)
  ..quadraticBezierTo(142, 420, 154, 412)
  ..lineTo(156, 340)
  ..lineTo(162, 270)
  ..quadraticBezierTo(166, 236, 158, 204)
  ..quadraticBezierTo(152, 176, 156, 138)
  ..lineTo(170, 194)
  ..lineTo(180, 238)
  ..quadraticBezierTo(188, 246, 196, 238)
  ..lineTo(188, 190)
  ..lineTo(168, 100)
  ..quadraticBezierTo(160, 86, 132, 82)
  ..lineTo(132, 66)
  ..quadraticBezierTo(120, 72, 108, 66)
  ..close();
const headAt = Offset(120, 42);
const headSize = 26.0;

/// Drawn in a box of 300 × 430.
class _Figure extends CustomPainter {
  const _Figure({
    required this.names,
    required this.fill,
    required this.edge,
    required this.tape,
    required this.line,
    required this.text,
    required this.scaler,
  });
  final List<String> names;
  final Color fill, edge, tape, line;
  final TextStyle text;
  final TextScaler scaler;

  /// Where each tape begins, and how wide it is; and how high its name stands.
  static const _tapes = [
    (108.0, 76.0, 24.0, 76.0),
    (85.0, 118.0, 71.0, 110.0),
    (61.0, 150.0, 20.0, 144.0),
    (86.0, 172.0, 68.0, 178.0),
    (79.0, 224.0, 82.0, 224.0),
    (80.0, 278.0, 38.0, 278.0),
    (85.0, 356.0, 28.0, 356.0),
  ];

  @override
  void paint(Canvas canvas, Size size) {
    final k = size.width / 300;
    canvas.scale(k);
    final inside = Paint()..color = fill;
    final around = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 2.2
      ..strokeJoin = StrokeJoin.round
      ..color = edge;
    for (final p in [inside, around]) {
      canvas
        ..drawPath(bodyShape, p)
        ..drawCircle(headAt, headSize, p);
    }
    final thin = Paint()
      ..strokeWidth = 1.4
      ..color = line;
    final band = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 3
      ..strokeCap = StrokeCap.round
      ..color = tape;
    for (final (i, (x, y, w, at)) in _tapes.indexed) {
      canvas
        ..drawLine(Offset(x + w + 6, y + 1), Offset(204, at), thin)
        ..drawPath(
          Path()
            ..moveTo(x, y)
            ..relativeQuadraticBezierTo(w / 2, 7, w, 0),
          band,
        );
      final name = TextPainter(
        text: TextSpan(
          text: names[i],
          style: text.copyWith(fontSize: text.fontSize! / k * 0.95),
        ),
        textDirection: ui.TextDirection.ltr,
        textScaler: scaler.clamp(maxScaleFactor: 1.2),
      )..layout();
      name.paint(canvas, Offset(210, at - name.height / 2));
      name.dispose();
    }
  }

  @override
  bool shouldRepaint(_Figure old) =>
      old.edge != edge || old.names.first != names.first;
}
