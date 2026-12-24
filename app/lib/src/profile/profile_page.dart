import 'package:material_ui/material_ui.dart';

import '../language.dart';
import '../lists/list_page.dart';
import '../lists/lists_page.dart';
import '../rust/api/about.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../sync/peers.dart';
import '../sync/sync.dart';
import '../ui/widgets.dart';
import 'copies.dart';
import 'data_files.dart';
import 'targets.dart';

/// Profil: me, the shopping lists, how I count, my goals and weight, and the data on
/// this device.
class ProfilePage extends StatelessWidget {
  const ProfilePage({super.key, required this.about});
  final About about;

  @override
  Widget build(BuildContext context) => Loader<(ProfileView, NavView)>(
    load: () async => (await core.profile(day: today()), await core.nav()),
    builder: (context, v) => AppPage(
      part: Part.profile,
      maxWidth: 640,
      floating: PageAction(context.l10n.newList, () => newListPage(context)),
      // all of it at once: sections that load anew when scrolled back to would make
      // the page jump
      head: [
        _Me(v.$2.name),
        const SizedBox(height: 18),
        const _Lists(),
        _Goals(v.$1),
        _More(about),
      ],
    ),
  );
}

/// A card on the page.
class ProfileCard extends StatelessWidget {
  const ProfileCard({super.key, this.icon, this.title, required this.children});
  final IconData? icon;
  final String? title;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(bottom: 16),
    child: Panel(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (title != null)
            Padding(
              padding: const EdgeInsets.only(bottom: 10),
              child: Row(
                spacing: 10,
                children: [
                  if (icon != null) Icon(icon, color: context.colors.primary),
                  Expanded(
                    child: Semantics(
                      header: true,
                      child: Text(
                        title!,
                        style: context.text.titleMedium!.copyWith(fontSize: 20),
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ...children,
        ],
      ),
    ),
  );
}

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

/// Handla: the latest lists.
class _Lists extends StatelessWidget {
  const _Lists();

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader<List<ListSummary>>(
      load: core.lists,
      builder: (context, all) {
        final lists = [...all]
          ..sort((a, b) => (b.edited ?? 0).compareTo(a.edited ?? 0));
        return ProfileCard(
          icon: Ic.cart,
          title: l.handla,
          children: [
            if (lists.isEmpty) Text(l.listsEmpty, style: context.small),
            for (final x in lists.take(4))
              LinkRow(
                icon: x.total > 0 && x.left == 0 ? Ic.check : Ic.list,
                title: x.name,
                detail: [
                  x.total == 0
                      ? l.emptyList
                      : x.left == 0
                      ? l.listDone
                      : l.leftOf('${x.left}', '${x.total}'),
                  if (x.shared.isNotEmpty) x.shared.join(', '),
                ].join(' · '),
                onTap: () => openList(context, x.id),
              ),
            const SizedBox(height: 12),
            OutlinedButton(
              onPressed: () => openLists(context),
              child: Text(
                lists.length > 4
                    ? l.allNLists('${lists.length}')
                    : l.manageLists,
              ),
            ),
          ],
        );
      },
    );
  }
}

/// A row that leads somewhere.
class LinkRow extends StatelessWidget {
  const LinkRow({
    super.key,
    required this.icon,
    required this.title,
    required this.onTap,
    this.detail = '',
  });
  final IconData icon;
  final String title, detail;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) => InkWell(
    onTap: onTap,
    borderRadius: BorderRadius.circular(8),
    child: Container(
      constraints: const BoxConstraints(minHeight: 54),
      padding: const EdgeInsets.symmetric(vertical: 8),
      child: Row(
        spacing: 12,
        children: [
          Icon(icon, size: 19, color: context.colors.primary),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(title, style: context.text.labelLarge),
                if (detail.isNotEmpty) Text(detail, style: context.small),
              ],
            ),
          ),
          Icon(Ic.chevronRight, size: 18, color: context.frisk.muted),
        ],
      ),
    ),
  );
}

class _More extends StatelessWidget {
  const _More(this.about);
  final About about;

  void _page(BuildContext context, String title, List<Widget> children) =>
      pushPage(
        context,
        (context) => AppPage(
          part: Part.profile,
          maxWidth: 640,
          back: context.l10n.navProfile,
          title: title,
          head: children,
        ),
      );

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        ProfileCard(
          title: l.moreTitle,
          children: [
            LinkRow(
              icon: Ic.download,
              title: l.copiesAndFiles,
              detail: l.copiesAndFilesHelp,
              onTap: () => _page(context, l.copiesAndFiles, const [
                DataSection(),
                CopiesSection(),
              ]),
            ),
            LinkRow(
              icon: Ic.devices,
              title: l.devicesAndPeople,
              detail: l.devicesAndPeopleHelp,
              onTap: () => _page(context, l.devicesAndPeople, const [
                PeersSection(),
                SyncSection(),
              ]),
            ),
            LinkRow(
              icon: Ic.globe,
              title: l.language,
              detail: switch (Language.choice.value) {
                'sv' => 'Svenska',
                'en' => 'English',
                _ => l.languageDevice,
              },
              onTap: () => showAppSheet<void>(
                context,
                (sheet) => Chips(
                  children: [
                    for (final (key, name) in [
                      (null, l.languageDevice),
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
                title: l.language,
              ),
            ),
          ],
        ),
        Text(
          '${l.version(about.coreVersion)} · SQLite ${about.sqliteVersion}',
          style: context.small,
          textAlign: TextAlign.center,
        ),
      ],
    );
  }
}

/// How I count, my goals and my weight: choices are saved as they are made.
class _Goals extends StatefulWidget {
  const _Goals(this.p);
  final ProfileView p;

  @override
  State<_Goals> createState() => _GoalsState();
}

class _GoalsState extends State<_Goals> {
  late ProfileView _p = widget.p;
  final _height = TextEditingController();
  final _goalWeight = TextEditingController();
  final _kcal = TextEditingController();
  final _protein = TextEditingController();
  final _carbs = TextEditingController();
  final _fat = TextEditingController();
  final _perKg = TextEditingController();
  final _fatPct = TextEditingController();
  late final _all = [
    _height,
    _goalWeight,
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
  void didUpdateWidget(_Goals old) {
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
  Future<void> _save({
    String? sex,
    String? birthDate,
    String? activity,
    double? pace,
    bool? auto,
    bool? adaptive,
    String? tracking,
    bool? showKcal,
  }) async {
    double? n(TextEditingController c, double? was) =>
        c.text == numText(was) ? was : core.readNumber(text: c.text);
    final p = ProfileView(
      sex: sex ?? _p.sex,
      height: n(_height, _p.height),
      birthDate: birthDate ?? _p.birthDate,
      activity: activity ?? _p.activity,
      pace: pace ?? _p.pace,
      proteinPerKg: n(_perKg, _p.proteinPerKg) ?? _p.proteinPerKg,
      fatPct: n(_fatPct, _p.fatPct) ?? _p.fatPct,
      auto: auto ?? _p.auto,
      adaptive: adaptive ?? _p.adaptive,
      tracking: tracking ?? _p.tracking,
      showKcal: showKcal ?? _p.showKcal,
      kcal: n(_kcal, _p.kcal),
      protein: n(_protein, _p.protein),
      carbs: n(_carbs, _p.carbs),
      fat: n(_fat, _p.fat),
      goalWeight: n(_goalWeight, _p.goalWeight),
      missing: _p.missing,
      floored: _p.floored,
    );
    await change(context, () => core.saveProfile(profile: p));
  }

  Widget _number(TextEditingController c, String label, {Color? dot}) => Focus(
    skipTraversal: true,
    canRequestFocus: false,
    onFocusChange: (on) {
      if (!on && mounted) _save();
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
    if (d != null) await _save(birthDate: dayText(d));
  }

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [_tracking(context), _goals(context), _weight(context)],
  );

  Widget _tracking(BuildContext context) {
    final l = context.l10n;
    return ProfileCard(
      title: l.howYouCount,
      children: [
        Align(
          alignment: Alignment.centerLeft,
          child: Segmented<String>(
            value: _p.tracking,
            options: [
              ('kcal', l.trackKcal),
              ('points', l.trackPoints),
              ('balance', l.trackBalance),
            ],
            onChanged: (t) => _save(tracking: t),
          ),
        ),
        const SizedBox(height: 10),
        Text(switch (_p.tracking) {
          'points' => l.trackPointsHelp,
          'balance' => l.trackBalanceHelp,
          _ => l.trackKcalHelp,
        }, style: context.small),
        if (_p.tracking != 'kcal') ...[
          const SizedBox(height: 6),
          CheckRow(
            l.showKcal,
            on: _p.showKcal,
            onChanged: (on) => _save(showKcal: on),
          ),
        ],
        const SizedBox(height: 6),
        Text(l.trackHistory, style: context.small),
        Targets(tracking: _p.tracking),
      ],
    );
  }

  Widget _goals(BuildContext context) {
    final l = context.l10n;
    const gap = SizedBox(height: 16);
    return ProfileCard(
      title: l.kcalAndMacros,
      children: [
        Align(
          alignment: Alignment.centerLeft,
          child: Segmented<bool>(
            value: _p.auto,
            options: [(true, l.goalAuto), (false, l.goalManual)],
            onChanged: (on) => _save(auto: on),
          ),
        ),
        const SizedBox(height: 10),
        Text(_p.auto ? l.goalAutoHelp : l.goalManualHelp, style: context.small),
        gap,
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
                    onTap: () => _save(sex: key),
                  ),
              ],
            ),
          ),
          gap,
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
          gap,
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
              onChanged: (a) => _save(activity: a),
            ),
          ),
          gap,
          Field(
            l.goalPace,
            child: Chips(
              children: [
                for (final p in const [-0.75, -0.5, -0.25, 0.0, 0.25])
                  Pick(
                    p == 0
                        ? l.goalKeep
                        : '${p < 0 ? '−' : '+'}${numText(p.abs())}',
                    on: _p.pace == p,
                    onTap: () => _save(pace: p),
                  ),
              ],
            ),
          ),
          const SizedBox(height: 8),
          Fold(
            size: FoldSize.small,
            title: l.goalMacros,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: 8,
              children: [
                FieldGrid(
                  minWidth: 200,
                  children: [
                    _number(
                      _perKg,
                      l.goalProteinPerKg,
                      dot: context.frisk.protein,
                    ),
                    _number(_fatPct, l.goalFatPct, dot: context.frisk.fat),
                  ],
                ),
                Text(l.goalMacrosHelp, style: context.small),
              ],
            ),
          ),
          const SizedBox(height: 8),
          _result(context),
          gap,
          CheckRow(
            l.goalAdaptive,
            help: _p.measuredBurn == null
                ? l.goalAdaptiveHelp
                : l.goalAdaptiveReady(n0(_p.measuredBurn!)),
            on: _p.adaptive,
            onChanged: (on) => _save(adaptive: on),
          ),
        ],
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
        action: _p.missing.contains('weight')
            ? TextButton(
                onPressed: () => Frame.instance.go(Part.log),
                child: Text('${l.openLog} →'),
              )
            : null,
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
        color: context.frisk.surface,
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
                  ? l.goalFromMeasured(n0(measured))
                  : l.goalFromFormula(n0(_p.burn ?? 0), numText(_p.weight?.kg)),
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

  Widget _weight(BuildContext context) {
    final l = context.l10n;
    final w = _p.weight;
    final moved = _p.weightChange;
    final goal = _p.goalWeight;
    final left = w == null || goal == null ? null : (w.kg - goal).abs();
    String kg(double v) => numText((v * 10).round() / 10);
    return ProfileCard(
      icon: Ic.scale,
      title: l.weight,
      children: [
        if (w == null)
          Align(
            alignment: Alignment.centerLeft,
            child: Wrap(
              crossAxisAlignment: WrapCrossAlignment.center,
              children: [
                Text(l.weightNone, style: context.small),
                TextButton(
                  onPressed: () => Frame.instance.go(Part.log),
                  child: Text('${l.openLog} →'),
                ),
              ],
            ),
          )
        else ...[
          Text.rich(
            TextSpan(
              text: '${kg(w.kg)} kg',
              style: context.text.headlineMedium!.copyWith(fontSize: 28),
              children: [
                TextSpan(text: ' ${shortDay(w.day)}', style: context.muted),
              ],
            ),
          ),
          const SizedBox(height: 4),
          Text(
            [
              if (moved != null)
                l.weightChange(
                  '${moved.kg > 0
                      ? '+'
                      : moved.kg < 0
                      ? '−'
                      : '±'}${kg(moved.kg.abs())}',
                  '${moved.days}',
                ),
              if (left != null)
                left < 0.1 ? l.weightReached : l.weightLeft(kg(left)),
            ].join(' · '),
            style: context.small,
          ),
        ],
        const SizedBox(height: 14),
        FieldGrid(children: [_number(_goalWeight, l.goalWeight)]),
      ],
    );
  }
}
