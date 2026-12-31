import 'dart:io';
import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

import '../../l10n/l10n.dart';
import '../rust/third_party/frisk_core/app/view.dart';

/// The sounds and buzzes of a workout, and what the phone shows and says when it is locked
/// or another app shows. The phones have a part of their own for it (`frisk/training`: Swift in
/// `ios/Runner/Signals.swift` and `ios/Widgets`, Kotlin in `Signals.kt` and `Going.kt`); a
/// computer beeps as it does.
class Signals {
  Signals._();
  static const _channel = MethodChannel('frisk/training');
  static final _phone = Platform.isIOS || Platform.isAndroid;
  static final _plays = _phone || Platform.isMacOS;

  /// Tones as (Hz, seconds), one after another.
  static const _notes = <String, List<(double, double)>>{
    'tick': [(660, 0.09)],
    'go': [(990, 0.34)],
    'mark': [(880, 0.12), (0, 0.05), (880, 0.12)],
    'stop': [(880, 0.14), (660, 0.3)],
    'end': [(660, 0.13), (880, 0.13), (990, 0.42)],
  };
  static final _tones = {
    for (final MapEntry(key: kind, value: tone) in _notes.entries)
      kind: _wav(tone),
  };

  /// Gives an iPhone the sounds, for when it is locked and gives the signals itself: each alone,
  /// and with the last three seconds counted before it.
  static Future<void> hand() async {
    if (!Platform.isIOS) return;
    const second = [(660.0, 0.09), (0.0, 0.91)];
    await _ask('sounds', {
      for (final MapEntry(key: kind, value: tone) in _notes.entries)
        if (kind != 'tick') ...{
          kind: _tones[kind],
          'count-$kind': _wav([...second, ...second, ...second, ...tone]),
        },
    });
  }

  /// go | mark | stop | end, and tick for the last seconds before.
  static Future<void> give(String kind, {required bool sound}) async {
    if (_phone) {
      kind == 'tick'
          ? HapticFeedback.lightImpact()
          : HapticFeedback.heavyImpact();
      if (kind != 'tick') HapticFeedback.vibrate();
    }
    if (!sound) return;
    if (_plays) {
      await _ask('sound', _tones[kind]);
    } else if (kind != 'tick') {
      await SystemSound.play(SystemSoundType.alert);
    }
  }

  /// Asks for leave to say something when the phone is locked, and waits for the answer; the
  /// phone asks only once.
  static Future<void> allow() => _phone ? _ask('allow') : Future.value();

  /// Whether one has let it.
  static Future<bool> allowed() async {
    if (!_phone) return true;
    try {
      return await _channel.invokeMethod<bool>('allowed') ?? true;
    } catch (_) {
      return true;
    }
  }

  /// How the workout stands: what the phone shows while it is locked, and what it says by
  /// itself if the app can't, in place of what it was told before. Without a workout: nothing.
  static Future<void> plan(
    TrainingView? v,
    L10n l, {
    required bool sound,
    required bool dark,
  }) => !_phone
      ? Future.value()
      : _ask('plan', {
          'sound': sound,
          'alarms': [
            for (final a in v?.alarms ?? const <AlarmView>[])
              {'at': a.at, 'kind': a.kind, 'title': a.title, 'body': a.body},
          ],
          if (v != null)
            'show': {
              'name': v.title,
              'timer': v.timer,
              'dark': dark,
              'lost': l.openFrisk,
              'started': v.started,
              'paused': v.paused,
              'moments': [
                for (final g in v.glance)
                  {
                    'title': g.title,
                    'detail': g.detail,
                    'kind': g.clock?.kind ?? '',
                    'from': g.clock?.from,
                    'until': g.clock?.until,
                    'ends': g.ends,
                    'act': g.act,
                    'index': g.index,
                    'other': g.other,
                  },
              ],
              'words': {
                'done': l.doneSet,
                'clock': l.startClock,
                'skip': l.skipRest,
                'pause': l.pause,
                'go': l.goOn,
                'stop': l.stopTimer,
                'again': l.updateShown,
              },
            },
        });

  /// What is to happen when something is tapped on what the phone shows: what
  /// (`GlanceView.act`), and which set it was about.
  /// `again`: the phone wants to be told once more.
  static void listen({
    required Future<void> Function(String act, int index) onTap,
    required Future<void> Function() again,
  }) {
    if (!_phone) return;
    _channel.setMethodCallHandler((call) async {
      switch (call.method) {
        case 'act':
          final a = call.arguments as Map;
          await onTap(a['act'] as String, a['index'] as int);
        case 'again':
          await again();
        default:
          throw MissingPluginException();
      }
    });
  }

  /// What the phone is to say when one hasn't trained for a while; without a time, nothing.
  static Future<void> remind(DateTime? at, String title, String body) => !_phone
      ? Future.value()
      : _ask('remind', {
          'at': at?.millisecondsSinceEpoch,
          'title': title,
          'body': body,
        });

  /// Never stands in the way of the workout.
  static Future<void> _ask(String method, [Object? with_]) async {
    try {
      await _channel.invokeMethod<void>(method, with_);
    } catch (e) {
      debugPrint('signals: $e');
    }
  }
}

/// Tones as a sound file: 16 bits, 22 050 Hz, soft at the edges so they don't click.
Uint8List _wav(List<(double, double)> tones) {
  const rate = 22050;
  final samples = <int>[];
  for (final (hz, seconds) in tones) {
    final n = (rate * seconds).round();
    for (var i = 0; i < n; i++) {
      final edge = math.min(1.0, math.min(i, n - i) / (rate * 0.012));
      samples.add(
        (math.sin(2 * math.pi * hz * i / rate) * 0.55 * edge * 32767).round(),
      );
    }
  }
  final data = ByteData(44 + samples.length * 2);
  void text(int at, String s) {
    for (final (i, c) in s.codeUnits.indexed) {
      data.setUint8(at + i, c);
    }
  }

  void n32(int at, int v) => data.setUint32(at, v, Endian.little);
  void n16(int at, int v) => data.setUint16(at, v, Endian.little);
  text(0, 'RIFF');
  n32(4, 36 + samples.length * 2);
  text(8, 'WAVEfmt ');
  n32(16, 16);
  n16(20, 1);
  n16(22, 1);
  n32(24, rate);
  n32(28, rate * 2);
  n16(32, 2);
  n16(34, 16);
  text(36, 'data');
  n32(40, samples.length * 2);
  for (final (i, s) in samples.indexed) {
    data.setInt16(44 + i * 2, s, Endian.little);
  }
  return data.buffer.asUint8List();
}
