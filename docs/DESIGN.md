# Frisk — design rules

How Frisk looks, works and speaks, for every screen there is and every one to come. The rules were settled with the
user in design sessions (2026-12-24 to 2026-12-26), after a comparison with Food and with Apple's, Google's and
Nielsen Norman Group's guidelines. Read this before drawing or building anything that shows. How it is built is in
[ARCHITECTURE.md](ARCHITECTURE.md); a rule that changes is changed here.

## What everything is measured against

1. **Simple first.** What one does every day takes few taps and needs no reading. What one does now and then is one
   step in. What nobody misses is taken away.
2. **Calm.** A page keeps its shape: nothing jumps, blinks or grows because a number changed, and content never appears
   away from what opened it.
3. **One way to do a thing.** The same kind of thing looks the same, sits in the same place and has the same name in
   every section. A new section is built of the parts there are; a new part only when two places need it.
4. **Begin with what is likely.** Last time's amount, one's own things before the library's, today. One changes what is
   wrong instead of filling in what is known.
5. **Say no more than is known.** What is worked out says "ca" and is rounded to what it is worth; the small i says how,
   and how sure it is. Too little to go on: say what is missing, not a number.
6. **Nothing is lost.** Taking away is undone with "Ångra"; what was done keeps its values when what it was made from
   changes; a form with changes asks before it closes.
7. **Works alone.** Everything works without a network or an account. What needs one (a barcode's product, another
   device) says so there, and the rest goes on.

## Where things are

- **The menu only goes places**: Logg, Mat, Träning, Profil, and "Just nu", what is going on at the moment. Always at
  the side on a computer, a drawer on a phone. What can be *done* is on the page.
- **Logg is what has happened**, Mat and Träning what there is and what is planned, Profil what one has chosen. Träning is
  built as Mat: an exercise is like an ingredient, a workout like a recipe.
- **A page** (`AppPage`) has, in this order: the way back, its name, its tools, one green button, what is on it.
  - **One green button** (`PageAction`), for what one comes to the page to do. At the bottom right on a phone, last in
    the page's head on a computer. On a page that lists what there is it is "Lägg till", in all of Mat and Träning; on the
    page of one thing it uses it: "Logga" on an ingredient, "Starta" on an exercise and a workout. A button that does one
    thing says which ("Nytt redskap"). Several ways to do it: a small menu at it, or a window when they are many.
  - **A + after a heading** adds to just what is under it ("Lunch +"), never something new to a list that sorts itself
    ("Mina övningar").
  - **A pencil** changes the thing shown. **⋯** has the rest, and "Ta bort" is last there.
- **Parts of a page** are tabs (`PageTabs`), at most four.
- **What one is, what one wants, what one did** are three places: "Om dig" and "Mål" in Profil, and Logg. What is worked out says
  what it is missing with the way to where it is filled in.
- **How far one has come** stands together in the day's card, never among what was logged: the day first, and under a line what is
  counted in weeks.
- **Nothing is seen under the phone's own clock**: what is scrolled up there fades out (`_UnderClock`).
- **One's own first**, then everything. One search per section, over all its parts.
- **A list row** says what it is, where or when, and one value at the end. What the value is per is in the heading.
- **A summary keeps its height** whatever it says, so what is under it stays.

## What to use when

| To | Use |
|---|---|
| Do one short thing: log, pick, set an amount | `showAppSheet`: from below on a phone, in the middle on a computer |
| Filter, or look at something beside the page | `showBeside`: the same from below on a phone, a panel at the right on a computer |
| Fill in a long form | `FormPage` (`openForm`): a page, with "Spara" always showing |
| Choose between commands for one thing, or ways to do it | `Cmd`s in a small menu at the button |
| Take something away | `takeAway`: at once, with "Ångra". `confirm` only for what can't be undone or others share |
| Take the whole screen, away from the menu | `pushFull`: the camera, and a workout (`TrainPage`): what one does with the phone at a distance. What goes on is put aside to a bar under the pages, not closed |
| Switch between parts of a page | `PageTabs` |
| Switch between ways to show or count one thing | `Segmented` |
| Choose one of a few values in a form or a filter | `Pick` in `Chips` |
| Choose one of more than six, or with long names | `Select`; one's own things, which can be many, are never put in it but searched for |
| Turn something on, or tick it | `CheckRow`; with a line about it when it needs one, then in a box of its own |
| Set how much | `AmountRow` (− number + unit, with a cross that empties it), or `Counter` where the number is all. How far: `DistanceRow` |
| Add one of many, or something new, or just words | One field to search in, and under what is found "Ny …: …" and "Bara text: …"; what is chosen stands as `Picked` with "Byt" over the rest of the form (`openRecipeLine`, `openRow`) |
| Explain | a line at most, and the small i (`Info`, `Why`): a small window with a few lines |
| Say what happened | `say`, at the bottom; in the flow with `Notice` when it is to be read before going on |

- **Never a window on a window.** One opened from another becomes a step in it, with an arrow back, and what was filled
  in before is kept. A form opened from a window is a page over it. To a page from a window: `leaveFor`, which closes the
  windows first.
- **A window** has its name, a cross (an arrow in a step), what it is for, and its buttons side by side at the bottom:
  the green one first, taking away last. Much to write in it (`form`): a tap beside it doesn't close it.
- **Choices in Profil are saved as they are made.** Forms have "Spara".

- **A thing describes itself**; what is personal is said where it is used: how much of an ingredient in the recipe, how
  many reps of an exercise in the workout. What one said last is filled in, and can be changed.
- **A number is a number**: when any would do (days, minutes, reps) one writes it or steps to it, with what it comes to said under
  it ("säger den till fredag 1 januari"). `Pick` is for things that are few by nature, never for a handful of numbers of ours.
- **No end** is below one: stepped down from 1 the number is ∞, and nothing is below that. Never a tick of its own beside it.
- **What one changes stays changed.** A way back is only there where one sees what one goes back to (a goal beside what is
  suggested), never "as it was at first": nobody remembers what that was.
- **Something there may or may not be** (a weight) comes with a "+ …" right where it will stand, not in a window, and goes
  with its cross or when it is stepped down to nothing. Added again, it is what it was.
- **While training** a number is written where it stands. A window is only for a set that is done.

## Four signs, one meaning each

| Sign | Means | Made with |
|---|---|---|
| ⌄ | opens right here, under the row tapped; for groups one looks through | `Fold` |
| › | leads further in, to a window or a page | `Hit(goes: true)`, `LinkRow`, `ThinBar` |
| i | explains, and does nothing else | `Info`, `Why` |
| ⋯ | what more can be done | `PageTool.more`, `Cmd` |

- A **+** always adds. It never means "open".
- What is a line or two is shown, not folded.
- `Fold` has three sizes: `large` for a page's main groups, `medium` for groups in a card or a window, `small` for "more
  of this" in the middle of something.

## How it looks

Food's design is where it comes from (`thejordans/food`): white, a calm deep green, and copper as small details.

- **Colours** from the theme only (`context.colors`, `context.frisk`), never written out in a screen (but what lies on a
  photo), so light and dark both work. Green is what can be done and what is chosen. **Copper** is stars and what is over a goal, never decoration.
  Red is only for taking away and for what went wrong. Protein, fat, carbohydrates and alcohol have a colour each, told
  apart also by the colour-blind; a colour is never alone in saying something.
- **Type** is Figtree, in the theme's sizes: a page's name 30 (40 on a computer), a window's 22, a heading 18, text 16,
  small 13 and muted. Only a count in a dot, a tag in capitals and the names on a chart's axes are smaller (10.5–12).
- **Amounts** that change or stand in a column have digits of one width (`context.even`). Swedish decimals have a comma.
- **Shapes**: buttons, chips and tabs are pills, fields have corners of 10, cards 12, windows 18. Lines are 1–1.5 px, and
  there are no shadows but under what floats.
- **Width**: a page is 760 wide at most, a form 640. Up to 900 wide counts as a phone (`context.narrow`).
- **Icons** are `Ic`, Food's own, drawn with one line. One with text beside it goes before the text, centred on it; one
  alone has a name for the tooltip and the screen reader. A new one is a line in `app/art/icons.txt`.
- **Photos** are one's own. Without one: a green tile with an icon. Nothing whose licence isn't known is bundled.
- **To hit**: at least 44 × 44, larger for what is used with wet, busy or shaking hands: while training the one button is
  66 high, the steps 58, and the number between them 38 (`BigStep`).
- **Charts** start in the shape that suits them. Snitt, Linje, Staplar and Tabell are under ⋯, the one there is ticked,
  and each chart remembers its own (`TrendCard`). Averages are only over days with something logged.

## How it speaks

- **Swedish and English**, every string in both `app_sv.arb` and `app_en.arb`. Write the Swedish first, as one would say
  it: "Mina recept", not "Receptbibliotek". Speak to "du". No exclamation marks, praise or blame.
- **Buttons are verbs**: "Lägg till", "Spara", "Logga", "Starta". The same thing has one name everywhere, also in the
  menu, the window it opens and the message afterwards.
- **A question** says what happens: "Ta bort listan?" with "Ta bort" and "Avbryt", not "Är du säker?" with "Ja" and "Nej".
- **An error** says what was wrong and what to do about it, never a code.
- **An empty page** says in a line what will be there and how it gets there (`Empty`).
- Capitals only first in a sentence, except the small green ones over a part of a list (`Kicker`) and in a `Tag`.

## For everyone

- With larger text rows grow and nothing is cut; to a screen reader everything has a name; on a computer the keyboard is
  enough: Enter saves, Escape goes back, and rows that are dragged can be moved with Alt and the arrows. (Larger text and
  screen readers have not been tried on every screen yet.)
- The screen stays on only where one reads with busy hands (a recipe, a workout), and not for ever (`ui/awake.dart`).
- What a clock says is heard and felt too, over the music, and can be turned off; it is right also after the phone slept.
- **What goes on shows on the locked phone** and over other apps: what it is, which set, its clock, and one button for what one
  would do next. No more: the rest is in the app. It goes when the workout does, and one who swipes it away is left alone.
  It looks as the app does, light or dark, where the phone lets us choose (the iPhone's locked screen; its island is always
  black, and Android draws its notifications itself).
- The app says nothing by itself unless asked to: a reminder is off until one picks when, how many days and what time, and never
  comes more often than that.
- What a device remembers of how things are shown (theme, folded menu, a chart's shape) stays on it (`choice`); what one
  has decided about oneself syncs.

## Making a new screen

1. Where is it: which section, which part, what is its one green button?
2. Which screen is it like? A recipe, an ingredient, a day in Logg, a form. Build it the same way.
3. Which parts from `app/lib/src/ui/` is it made of? Rules and sums go in the core, never in Dart.
4. What does it say when it is empty, when something is missing, and when it goes wrong?
5. Photograph it on a phone (393 × 852) and a computer (1440 × 900), light and dark, beside the screen it is like, and
   look at them at full size: a weight, a gap or an icon beside its place doesn't show in a small picture. Never commit
   the photos.
6. A step for it in `integration_test/core_test.dart`, run at all three sizes.

## The parts

In `app/lib/src/ui/`, each with a comment saying what it is for.

| File | What is in it |
|---|---|
| `frame.dart` | `AppPage`, `PageAction`, `PageTool`, `PageTabs`, `pushPage`, `pushFull`; `Frame`, which knows the section and page showing |
| `form_page.dart` | `FormPage`, `openForm` |
| `cmds.dart` | `Cmd`, the small menu at a button |
| `widgets.dart` | windows (`showAppSheet`, `showBeside`, `SheetActions`), `Info`, `Why`, `Fold`, rows (`Hit`, `ChoiceRow`, `CheckRow`), fields (`TextBox`, `NumberField`, `SearchField`, `AddField`, `Select`, `Pick`), `AmountRow`, `Counter`, `Segmented`, `Panel`, `Heading`, `Kicker`, `Tag`, `Notice`, `Empty`, `Loader`, `change`, `takeAway`, `confirm`, `say` |
| `trend_chart.dart` | `TrendCard` and its chart |
| `search_head.dart` | the top of a section with a search, on a phone |
| `movable.dart`, `hints.dart` | rows to drag; suggestions under a field |
| `photo.dart`, `nutrition_table.dart` | a photo or its green tile; the nutrition of anything |
| `theme.dart`, `icons.dart` | colours, type and shapes; `Ic` |

A new part gets a comment, a line here, and a place in the table above ("What to use when") if it is a new way to do
something.
