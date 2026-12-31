import 'package:material_ui/material_ui.dart';

import '../language.dart';
import '../log/body_form.dart' show openBody;
import '../rust/api/about.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../sync/peers.dart';
import '../sync/sync.dart';
import '../ui/widgets.dart';
import 'copies.dart';
import 'data_files.dart';
import 'targets.dart';

/// A page of Profil's.
Future<void> _open(
  BuildContext context,
  String title,
  List<Widget> Function(BuildContext context) children, {
  String? back,
}) => pushPage(
  context,
  (context) => AppPage(
    part: Part.profile,
    maxWidth: 640,
    back: back ?? context.l10n.navProfile,
    title: title,
    // all of it at once: sections that load anew when scrolled back to would make the
    // page jump
    head: children(context),
  ),
);

/// "Om dig": what one is, that goals and measurements are worked out from.
Future<void> openAboutMe(BuildContext context, {String? back}) => _open(
  context,
  context.l10n.aboutMe,
  (_) => [const _Mine(about: true)],
  back: back,
);

/// "180 cm · 33 år · man", or what is missing.
String aboutLine(L10n l, ProfileView p) {
  final said = [
    if (p.height != null) '${numText(p.height)} cm',
    if (p.age != null) l.yearsOld('${p.age}'),
    if (p.sex != null) (p.sex == 'male' ? l.male : l.female).toLowerCase(),
  ].join(' · ');
  return said.isEmpty ? l.notSet : said;
}

/// Profil: a short list where each row says what is chosen, and opens its own page.
class ProfilePage extends StatelessWidget {
  const ProfilePage({super.key, required this.about});
  final About about;

  @override
  Widget build(BuildContext context) => Loader<(ProfileView, NavView)>(
    load: () async =>
        (await core.profile(day: today()), await core.nav(today: today())),
    builder: (context, v) {
      final l = context.l10n;
      final p = v.$1;
      return AppPage(
        part: Part.profile,
        maxWidth: 640,
        head: [
          _Me(v.$2.name),
          _Label(l.sectionYou),
          LinkRow(
            icon: Ic.user,
            title: l.aboutMe,
            detail: aboutLine(l, p),
            onTap: () => openAboutMe(context),
          ),
          LinkRow(
            icon: Ic.yield,
            title: l.goalsRow,
            detail: goalsLine(l, p),
            onTap: () =>
                _open(context, l.goalsRow, (_) => [const _Mine(about: false)]),
          ),
          LinkRow(
            icon: Ic.calculator,
            title: l.howYouCount,
            detail: p.showKcal && p.tracking != 'kcal'
                ? l.countWithKcal(_tracking(l, p.tracking))
                : _tracking(l, p.tracking),
            onTap: () =>
                _open(context, l.howYouCount, (_) => [const _Counting()]),
          ),
          _Label(l.sectionApp),
          LinkRow(
            icon: Ic.download,
            title: l.copiesAndFiles,
            live: copiesLine,
            onTap: () => _open(
              context,
              l.copiesAndFiles,
              (_) => const [DataSection(), CopiesSection()],
            ),
          ),
          LinkRow(
            icon: Ic.devices,
            title: l.devicesAndPeople,
            live: peersLine,
            onTap: () => _open(
              context,
              l.devicesAndPeople,
              (_) => const [PeersSection(), SyncSection()],
            ),
          ),
          LinkRow(
            icon: Ic.globe,
            title: l.language,
            detail: switch (Language.choice.value) {
              'sv' => 'Svenska',
              'en' => 'English',
              _ => l.languageDevice,
            },
            onTap: () => _language(context),
          ),
          const SizedBox(height: 24),
          Text(
            '${l.version(about.coreVersion)} · SQLite ${about.sqliteVersion}',
            style: context.small,
            textAlign: TextAlign.center,
          ),
        ],
      );
    },
  );

  Future<void> _language(BuildContext context) => showAppSheet<void>(
    context,
    (sheet) => Chips(
      children: [
        for (final (key, name) in [
          (null, context.l10n.languageDevice),
          ('sv', 'Svenska'),
          ('en', 'English'),
        ])
          Pick(
            name,
            on: Language.choice.value == key,
            onTap: () {
              Navigator.pop(sheet);
              Language.choose(key);
            },
          ),
      ],
    ),
    title: context.l10n.language,
  );
}

/// Over some of the rows.
class _Label extends StatelessWidget {
  const _Label(this.text);
  final String text;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(4, 26, 4, 2),
    child: Semantics(
      header: true,
      child: Text(
        text,
        style: context.small.copyWith(fontWeight: FontWeight.w700),
      ),
    ),
  );
}

String _tracking(L10n l, String key) => switch (key) {
  'points' => l.trackPoints,
  'balance' => l.trackBalance,
  _ => l.trackKcal,
};

/// "2 200 kcal · −0,25 kg i veckan"
String goalsLine(L10n l, ProfileView p) {
  final kcal = p.kcal;
  if (kcal == null) return l.notSet;
  final goal = l.kcalValue(n0(kcal));
  if (!p.auto) return goal;
  return p.pace == 0
      ? '$goal · ${l.goalKeep.toLowerCase()}'
      : l.goalsRowPace(goal, _pace(p.pace));
}

/// To the nearest ten: more would claim too much.
String _tens(double v) => n0((v / 10).round() * 10);

String _pace(double p) => '${p < 0 ? '−' : '+'}${numText(p.abs())}';

/// Who this is: seen by those I share with. Nothing to sign in to.
class _Me extends StatelessWidget {
  const _Me(this.name);
  final String name;

  Future<void> _rename(BuildContext context) async {
    final l = context.l10n;
    final to = await askText(context, l.yourName, label: l.name, initial: name);
    if (to != null && context.mounted) {
      await change(context, () => core.setMyName(name: to));
    }
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return InkWell(
      borderRadius: radius,
      onTap: () => _rename(context),
      child: Row(
        spacing: 16,
        children: [
          CircleAvatar(
            radius: 32,
            backgroundColor: context.colors.primary,
            child: name.isEmpty
                ? Icon(Ic.user, size: 28, color: context.colors.onPrimary)
                : Text(
                    name.characters.first.toUpperCase(),
                    style: context.text.headlineMedium!.copyWith(
                      color: context.colors.onPrimary,
                    ),
                  ),
          ),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                PageTitle(name.isEmpty ? l.navProfile : name),
                Text(
                  name.isEmpty ? '${l.yourName} …' : l.yourNameHelp,
                  style: context.small,
                ),
              ],
            ),
          ),
          Icon(Ic.edit, size: 18, color: context.frisk.muted),
        ],
      ),
    );
  }
}

/// A row that leads somewhere, and says how it is there.
class LinkRow extends StatelessWidget {
  const LinkRow({
    super.key,
    this.icon,
    required this.title,
    required this.onTap,
    this.detail = '',
    this.live,
  });
  final IconData? icon;
  final String title, detail;

  /// In place of `detail`, when it takes a moment to know.
  final Future<String> Function(L10n l)? live;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    Widget line(String s) => Text(
      s,
      maxLines: 1,
      overflow: TextOverflow.ellipsis,
      style: context.small,
    );
    return InkWell(
      onTap: onTap,
      child: Container(
        constraints: const BoxConstraints(minHeight: 62),
        padding: const EdgeInsets.symmetric(vertical: 9, horizontal: 4),
        decoration: BoxDecoration(
          border: Border(bottom: BorderSide(color: context.frisk.line)),
        ),
        child: Row(
          spacing: 14,
          children: [
            if (icon != null)
              Icon(icon, size: 20, color: context.colors.primary),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(title, style: context.text.labelLarge),
                  if (live case final live?)
                    Loader<String>(
                      load: () => live(context.l10n),
                      loading: line(' '),
                      builder: (_, s) => line(s),
                    )
                  else if (detail.isNotEmpty)
                    line(detail),
                ],
              ),
            ),
            Icon(Ic.chevronRight, size: 18, color: context.frisk.muted),
          ],
        ),
      ),
    );
  }
}

/// The profile with something else in it.
Future<void> _save(
  BuildContext context,
  ProfileView p, {
  String? sex,
  String? birthDate,
  String? activity,
  double? pace,
  bool? auto,
  bool? adaptive,
  String? tracking,
  bool? showKcal,
  ProfileView Function(ProfileView)? typed,
}) {
  final to = ProfileView(
    sex: sex ?? p.sex,
    height: p.height,
    birthDate: birthDate ?? p.birthDate,
    activity: activity ?? p.activity,
    pace: pace ?? p.pace,
    proteinPerKg: p.proteinPerKg,
    fatPct: p.fatPct,
    auto: auto ?? p.auto,
    adaptive: adaptive ?? p.adaptive,
    tracking: tracking ?? p.tracking,
    showKcal: showKcal ?? p.showKcal,
    kcal: p.kcal,
    protein: p.protein,
    carbs: p.carbs,
    fat: p.fat,
    goalWeight: p.goalWeight,
    goalBodyFat: p.goalBodyFat,
    goalWaist: p.goalWaist,
    missing: p.missing,
    floored: p.floored,
    measures: p.measures,
  );
  return change(
    context,
    () => core.saveProfile(profile: typed?.call(to) ?? to),
  );
}

/// "Så räknar du": kcal, points or Balans, and what the chosen one counts against.
class _Counting extends StatelessWidget {
  const _Counting();

  @override
  Widget build(BuildContext context) => Loader<ProfileView>(
    load: () => core.profile(day: today()),
    builder: (context, p) {
      final l = context.l10n;
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Segmented<String>(
            value: p.tracking,
            options: [
              for (final k in const ['kcal', 'points', 'balance'])
                (k, _tracking(l, k)),
            ],
            onChanged: (t) => _save(context, p, tracking: t),
          ),
          const SizedBox(height: 6),
          switch (p.tracking) {
            'points' => Why(
              l.trackPointsShort,
              title: l.trackPoints,
              more: '${l.trackPointsHelp}\n\n${l.trackHistory}',
            ),
            'balance' => Why(
              l.trackBalanceShort,
              title: l.trackBalance,
              more: '${l.trackBalanceHelp}\n\n${l.trackHistory}',
            ),
            _ => Why(l.trackKcalHelp, title: l.trackKcal, more: l.trackHistory),
          },
          const SizedBox(height: 10),
          if (p.tracking != 'kcal')
            CheckRow(
              l.showKcal,
              on: p.showKcal,
              onChanged: (on) => _save(context, p, showKcal: on),
            ),
          if (p.tracking == 'points') const PointsTarget(),
          if (p.tracking == 'balance')
            LinkRow(
              title: l.targetsTitle,
              live: targetsLine,
              onTap: () => _targets(context),
            ),
        ],
      );
    },
  );

  static Future<void> _targets(BuildContext context) => pushPage(
    context,
    (context) => AppPage(
      part: Part.profile,
      maxWidth: 640,
      back: context.l10n.howYouCount,
      title: context.l10n.targetsTitle,
      head: const [BalanceTargets()],
    ),
  );
}

/// "Om dig": what one is. Or "Mål": what to eat a day, worked out from that or typed, and what
/// one wants the body to be. Choices are saved as they are made.
class _Mine extends StatelessWidget {
  const _Mine({required this.about});
  final bool about;

  @override
  Widget build(BuildContext context) => Loader<ProfileView>(
    load: () => core.profile(day: today()),
    builder: (_, p) => _MineFields(p, about),
  );
}

class _MineFields extends StatefulWidget {
  const _MineFields(this.p, this.about);
  final ProfileView p;
  final bool about;

  @override
  State<_MineFields> createState() => _MineFieldsState();
}

class _MineFieldsState extends State<_MineFields> {
  late ProfileView _p = widget.p;
  final _height = TextEditingController();
  final _goalWeight = TextEditingController();
  final _goalBodyFat = TextEditingController();
  final _goalWaist = TextEditingController();
  final _kcal = TextEditingController();
  final _protein = TextEditingController();
  final _carbs = TextEditingController();
  final _fat = TextEditingController();
  final _perKg = TextEditingController();
  final _fatPct = TextEditingController();
  late final _all = [
    _height,
    _goalWeight,
    _goalBodyFat,
    _goalWaist,
    _kcal,
    _protein,
    _carbs,
    _fat,
    _perKg,
    _fatPct,
  ];

  @override
  void initState() {
    super.initState();
    _fill(null);
  }

  @override
  void didUpdateWidget(_MineFields old) {
    super.didUpdateWidget(old);
    if (old.p == widget.p) return;
    _p = widget.p;
    _fill(old.p);
  }

  /// Puts the profile's numbers in the fields, but not over one being typed in.
  void _fill(ProfileView? was) {
    void set(TextEditingController c, double? now, double? before) {
      if (was == null || c.text == numText(before)) c.text = numText(now);
    }

    final p = widget.p;
    set(_height, p.height, was?.height);
    set(_goalWeight, p.goalWeight, was?.goalWeight);
    set(_goalBodyFat, p.goalBodyFat, was?.goalBodyFat);
    set(_goalWaist, p.goalWaist, was?.goalWaist);
    set(_kcal, p.kcal, was?.kcal);
    set(_protein, p.protein, was?.protein);
    set(_carbs, p.carbs, was?.carbs);
    set(_fat, p.fat, was?.fat);
    set(_perKg, p.proteinPerKg, was?.proteinPerKg);
    set(_fatPct, p.fatPct, was?.fatPct);
  }

  @override
  void dispose() {
    for (final c in _all) {
      c.dispose();
    }
    super.dispose();
  }

  /// Choices are saved as they are made; typed numbers when leaving the field.
  Future<void> _set({
    String? sex,
    String? birthDate,
    String? activity,
    double? pace,
    bool? auto,
    bool? adaptive,
  }) {
    double? n(TextEditingController c, double? was) =>
        c.text == numText(was) ? was : core.readNumber(text: c.text);
    return _save(
      context,
      _p,
      sex: sex,
      birthDate: birthDate,
      activity: activity,
      pace: pace,
      auto: auto,
      adaptive: adaptive,
      typed: (to) => ProfileView(
        sex: to.sex,
        height: n(_height, _p.height),
        birthDate: to.birthDate,
        activity: to.activity,
        pace: to.pace,
        proteinPerKg: n(_perKg, _p.proteinPerKg) ?? _p.proteinPerKg,
        fatPct: n(_fatPct, _p.fatPct) ?? _p.fatPct,
        auto: to.auto,
        adaptive: to.adaptive,
        tracking: to.tracking,
        showKcal: to.showKcal,
        kcal: n(_kcal, _p.kcal),
        protein: n(_protein, _p.protein),
        carbs: n(_carbs, _p.carbs),
        fat: n(_fat, _p.fat),
        goalWeight: n(_goalWeight, _p.goalWeight),
        goalBodyFat: n(_goalBodyFat, _p.goalBodyFat),
        goalWaist: n(_goalWaist, _p.goalWaist),
        missing: _p.missing,
        floored: _p.floored,
        measures: _p.measures,
      ),
    );
  }

  Widget _number(TextEditingController c, String label, {Color? dot}) => Focus(
    skipTraversal: true,
    canRequestFocus: false,
    onFocusChange: (on) {
      if (!on && mounted) _set();
    },
    child: NumberField(controller: c, label: label, dot: dot),
  );

  Future<void> _birthDate() async {
    final d = await showDatePicker(
      context: context,
      initialDate: _p.birthDate == null ? DateTime(1990) : dayOf(_p.birthDate!),
      firstDate: DateTime(1900),
      lastDate: DateTime.now(),
      initialEntryMode: DatePickerEntryMode.input,
    );
    if (d != null) await _set(birthDate: dayText(d));
  }

  @override
  Widget build(BuildContext context) =>
      widget.about ? _about(context) : _goals(context);

  Widget _about(BuildContext context) {
    final l = context.l10n;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(l.aboutMeHelp, style: context.muted),
        const SizedBox(height: 16),
        FieldGrid(
          children: [
            _number(_height, l.height),
            Field(
              l.birthDate,
              child: OutlinedButton.icon(
                style: OutlinedButton.styleFrom(
                  alignment: Alignment.centerLeft,
                  minimumSize: const Size(0, 50),
                  padding: const EdgeInsets.symmetric(horizontal: 14),
                  foregroundColor: context.colors.onSurface,
                  textStyle: context.text.bodyLarge,
                  shape: RoundedRectangleBorder(borderRadius: radius),
                ),
                onPressed: _birthDate,
                icon: const Icon(Ic.calendar),
                label: Text(_p.birthDate ?? l.notSet),
              ),
            ),
          ],
        ),
        const SizedBox(height: 16),
        Field(
          l.goalSex,
          child: Chips(
            children: [
              for (final (key, name) in [
                ('female', l.female),
                ('male', l.male),
              ])
                Pick(
                  name,
                  on: _p.sex == key,
                  onTap: () => _set(sex: key),
                ),
            ],
          ),
        ),
        const SizedBox(height: 16),
        Field(
          l.goalActivity,
          child: Select<String>(
            value: _p.activity,
            options: [
              ('sedentary', l.actSedentaryLong),
              ('light', l.actLightLong),
              ('moderate', l.actModerateLong),
              ('active', l.actActiveLong),
              ('very', l.actVeryLong),
            ],
            onChanged: (a) => _set(activity: a),
          ),
        ),
      ],
    );
  }

  Widget _goals(BuildContext context) {
    final l = context.l10n;
    const gap = SizedBox(height: 16);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Segmented<bool>(
          value: _p.auto,
          options: [(true, l.goalAuto), (false, l.goalManual)],
          onChanged: (on) => _set(auto: on),
        ),
        const SizedBox(height: 6),
        _p.auto
            ? Why(l.goalAutoShort, title: l.goalAuto, more: l.goalAutoHelp)
            : Padding(
                padding: const EdgeInsets.symmetric(vertical: 9),
                child: Why(l.goalManualHelp),
              ),
        const SizedBox(height: 8),
        if (!_p.auto)
          FieldGrid(
            children: [
              _number(_kcal, l.kcal),
              _number(_protein, '${l.protein} (g)', dot: context.frisk.protein),
              _number(_fat, '${l.fat} (g)', dot: context.frisk.fat),
              _number(_carbs, '${l.carbs} (g)', dot: context.frisk.carbs),
            ],
          )
        else ...[
          _result(context),
          if (_p.missing.isEmpty)
            LinkRow(
              icon: Ic.user,
              title: l.countedOn,
              detail: aboutLine(l, _p),
              onTap: () => openAboutMe(context, back: l.goalsRow),
            ),
          gap,
          Field(
            l.goalPace,
            child: Chips(
              children: [
                for (final p in const [-0.75, -0.5, -0.25, 0.0, 0.25])
                  Pick(
                    p == 0 ? l.goalKeep : _pace(p),
                    on: _p.pace == p,
                    onTap: () => _set(pace: p),
                  ),
              ],
            ),
          ),
          const SizedBox(height: 10),
          Row(
            children: [
              Expanded(
                child: CheckRow(
                  l.goalAdaptive,
                  on: _p.adaptive,
                  onChanged: (on) => _set(adaptive: on),
                ),
              ),
              Info(l.goalAdaptive, l.goalAdaptiveHelp),
            ],
          ),
          Text(l.goalAdaptiveShort, style: context.small),
          const SizedBox(height: 18),
          Row(
            children: [
              Text(l.goalMacros, style: context.text.titleMedium),
              Info(l.goalMacros, l.goalMacrosHelp),
            ],
          ),
          const SizedBox(height: 4),
          FieldGrid(
            minWidth: 200,
            children: [
              _number(_perKg, l.goalProteinPerKg, dot: context.frisk.protein),
              _number(_fatPct, l.goalFatPct, dot: context.frisk.fat),
            ],
          ),
        ],
        Heading(l.bodyGoals),
        FieldGrid(
          children: [
            _number(_goalWeight, l.goalWeight),
            _number(_goalBodyFat, l.goalBodyFat),
            _number(_goalWaist, l.goalWaist),
          ],
        ),
        const SizedBox(height: 8),
        Text(l.bodyGoalsHelp, style: context.small),
      ],
    );
  }

  /// What it came to, or what is needed first.
  Widget _result(BuildContext context) {
    final l = context.l10n;
    if (_p.missing.isNotEmpty) {
      return Notice(
        l.missing(
          [
            for (final m in _p.missing)
              switch (m) {
                'sex' => l.missSex,
                'height' => l.missHeight,
                'birth_date' => l.missBirth,
                _ => l.missWeight,
              },
          ].join(', '),
        ),
        action: Wrap(
          children: [
            if (_p.missing.any((m) => m != 'weight'))
              TextButton(
                onPressed: () => openAboutMe(context, back: l.goalsRow),
                child: Text('${l.aboutMe} →'),
              ),
            if (_p.missing.contains('weight'))
              TextButton(
                onPressed: () => openBody(context, today()),
                child: Text('${l.weight} →'),
              ),
          ],
        ),
      );
    }
    final measured = _p.adaptive ? _p.measuredBurn : null;
    final pace = (_p.pace.abs() * 7700 / 7).round();
    Widget macro(Color color, double? grams, String name) => Row(
      mainAxisSize: MainAxisSize.min,
      spacing: 6,
      children: [
        Dot(color),
        Text(l.macroG(n0(grams ?? 0), name.toLowerCase())),
      ],
    );
    return Container(
      padding: const EdgeInsets.all(16),
      decoration: BoxDecoration(
        color: context.frisk.soft,
        borderRadius: radius,
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 8,
        children: [
          Text.rich(
            TextSpan(
              text: n0(_p.kcal ?? 0),
              style: context.text.headlineMedium!.copyWith(fontSize: 30),
              children: [
                TextSpan(text: ' ${l.goalPerDay}', style: context.muted),
              ],
            ),
          ),
          Wrap(
            spacing: 16,
            runSpacing: 6,
            children: [
              macro(context.frisk.protein, _p.protein, l.protein),
              macro(context.frisk.fat, _p.fat, l.fat),
              macro(context.frisk.carbs, _p.carbs, l.carbs),
            ],
          ),
          Text(
            [
              measured != null
                  ? l.goalFromLog(_tens(measured), _tens(_p.burn ?? 0))
                  : l.goalFromFormula(
                      _tens(_p.burn ?? 0),
                      numText(_p.weight?.kg),
                    ),
              if (_p.pace < 0) l.goalPaceLose('$pace'),
              if (_p.pace > 0) l.goalPaceGain('$pace'),
            ].join(' '),
            style: context.small,
          ),
          if (_p.floored) Notice(l.floored),
        ],
      ),
    );
  }
}
