---
name: release
description: Makes a new version of Frisk (v0.1.0, v0.2.0 …) and writes its description. Use it whenever the user wants a release, a version, a tag, a version number, release notes or a changelog entry, asks what has changed since the last version, or says they are happy with what was built and wants it merged, in a pull request or in main, also when they don't say the word version. The number and the description go into the pull request; the tag is made by GitHub when it has been merged and everything passed.
---

# A new version of Frisk

A version is a number, a description and a file to install, and the three are made once: the number and the
description are part of the pull request, so the user reads them before saying yes, and merging it makes the version.
The job `version` in `.github/workflows/apple.yml` sees that `main` has a number without a tag and, when the Apple
builds and tests have passed, makes the tag and the release page, both with the description. So don't tag by hand: a
tag made before that could name something that doesn't work, and one that others have fetched can't be taken back.

What is merged without a new number makes no version. That is right for what nobody notices in the app: documents,
tests, CI.

## 1. See what has changed

```sh
git fetch --tags origin main
last=$(git describe --tags --abbrev=0 --match 'v[0-9]*' origin/main)   # fails before the first version
git log --no-merges --format='%h %s%n%b' "$last"..HEAD
git diff --stat "$last"..HEAD -- app/lib crates
git diff "$last"..HEAD -- crates/core/src/store/schema.rs | grep '^[+-].*MIGRATIONS'
```

Commit messages say what was done, not what it is like to use. Where one doesn't make that clear, look at the change
or at the strings in `app/lib/l10n/app_en.arb`. Leave out what was both broken and mended since the last version: nobody
had it.

If `MIGRATIONS` grew, or a `VERSION` in `app/sync.rs`, `app/share.rs` or `app/training_share.rs` did, a device with the
older version can't sync with a newer one, or open what it shares. Then the description has to say so.

## 2. Choose the number

| Raise | When | From 0.1.0 |
|---|---|---|
| the last | only things that were wrong are right now | 0.1.1 |
| the middle | one can do something new, or something looks or works differently | 0.2.0 |
| the first | the user says so. 1.0.0 is when Frisk has replaced Food; after that, when what one had no longer works as it did | 1.0.0 |

If there is some of each, the highest one wins. Say which number and why in a sentence; don't ask, the user sees it in the pull
request and can change it. Then set it, which changes the three files it stands in:

```sh
python3 scripts/version.py 0.2.0
```

## 3. Write the description

It goes first in `CHANGELOG.md`, under `## 0.2.0`. It is read by someone who uses Frisk and wonders whether to
install this and what to look for: the user, their family, friends. They don't know the code and don't need to.

```markdown
## 0.2.0

One or two sentences: what this version is about, and why one would want it.

### New
- **Where it is**: what one can do now.

### Changed
- What was there before and works differently, and how.

### Fixed
- What went wrong, as one saw it, and that it doesn't any more.

### Good to know
- What one has to do or be aware of: update all one's devices, allow something, what isn't done yet.
```

Leave out a heading with nothing under it. What matters most comes first under each.

- **Say what one notices, not what was done.** What can't be noticed isn't in it, however much work it was.
- **Use the app's own words** for its pages and buttons, from `app_en.arb`, since one looks for them there. English, as
  everything in the repo.
- **Be as sure as the tests are.** What has only been seen in a simulator isn't said to work on every phone: that goes
  under "Good to know".
- Calm and plain as the app speaks (`docs/DESIGN.md`, "How it speaks"): no exclamation marks, no "various improvements".
- The repo is public: nothing of who uses it, their health, training or devices.

| From the commits | In the description |
|---|---|
| The signals are planned anew once one lets the phone say them | The first workout after installing has its beeps, not only after a pause. |
| One bar for the round of now on the locked phone | (part of something new: not a line of its own) |
| CI: the locked iPhone has a check of its own | (not in it) |

Then `python3 scripts/version.py --check` (CI runs it too), and read `--notes` once as the one who will get it: is there
a word they wouldn't know, or a line they wouldn't miss?

## 4. Open the pull request

Commit it ("Version 0.2.0") last on the branch, after the README's checks, and open a pull request into `main` titled
"Frisk 0.2.0: what it is about". Its text is what `--notes` says, which has each paragraph on one line as GitHub wants it, and after it a line saying that merging it makes the version. Show
the user the description in the chat too, in full, and ask if they want it merged: merging puts it out for everybody.

When they say yes and the checks have passed, merge with a **merge commit**, not a squash. A squash puts every commit's message
in the new one, and a `[skip ci]` or `[lab]` among them then stops the builds, and with them the version. The
branch can also go on from there.

```sh
gh api -X PUT repos/thejordans/frisk/pulls/<number>/merge -f merge_method=merge
```

(`gh pr` and `gh release` don't work in a cloud session; `gh api` does everywhere.)

## 5. See that it came out

The builds on `main` take about half an hour, longer when GitHub has no Mac free; merge nothing more until they are
done, since a new push stops them. Then:

```sh
gh api repos/thejordans/frisk/releases/latest --jq '.tag_name, .html_url, .body, .assets[].name'
git fetch --tags origin && git tag -n99 -l v0.2.0
```

Tell the user that it is out, with the link, and only then: merged is not out. Take the branch to where `main` is
(`git merge --ff-only origin/main`) before building on.

- **A Mac job was cancelled with no steps run**: no Mac was free. Run the failed jobs again; the version is made then.
- **A job failed**: nothing is out, and the number is still free. Mend it on the branch, and merge that: the same number goes
  out.
- **Something is wrong in a version that is out**: make a new one (0.2.1). Don't move a tag or swap its file, as somebody may
  have it already. A mistake in the words alone can be put right on the release page and in `CHANGELOG.md`.
