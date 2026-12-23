# Arabic Game Localization Tools

> **Status: early prototype.** `arfix` works on the test strings in this repository, but it has not been tried in any game yet, and there is no release or user base.

## arfix

Many games and engines draw text left to right and do not join Arabic letters, so Arabic shows up reversed and disconnected. `arfix` converts a normal Arabic string into one that such an engine can draw.

![Arabic text before and after arfix, drawn by a renderer with no right-to-left support](docs/before-after.png)

The image simulates such a renderer; it is not a screenshot of a game.

What it does:

- joins letters using Arabic presentation forms, including lam-alef
- reorders text for left-to-right drawing, keeping English words and numbers readable
- keeps placeholders such as `{0}`, `{name}`, and `%s` intact
- keeps paired rich-text tags such as `<color=red>...</color>` opening before they close
- wraps long lines before reordering (`--wrap N`), so lines do not appear in the wrong order

### Usage

It has no dependencies. With [Rust](https://rustup.rs) installed:

```sh
cargo run --release -- "مرحبا بك"
cargo run --release -- --wrap 30 < strings.txt
cargo test
```

Each input line is converted to one output line. Wrapped lines are joined with `\n`.

### Limitations

- Do not use it on engines that already support Arabic, or the text will be reversed again.
- The game's font must include the Arabic presentation forms.
- Reordering is a simplified version of the Unicode Bidirectional Algorithm (UAX #9).
- Signed numbers stay as typed (`-5`, `+10`, `50%`), which can differ from UAX #9.
- Letters beyond Arabic are limited to پ چ ژ ڤ گ.
- Wrapping counts characters, not the pixel width of the font.

### Related work

Arabic reshaping libraries already exist, such as [ar-reshaper](https://github.com/YouKnow-sys/ar-reshaper) in Rust and [python-arabic-reshaper](https://github.com/mpcabd/python-arabic-reshaper) in Python. `arfix` focuses on what game strings need: placeholders, tags, and line wrapping.

## Next steps

- [ ] Try `arfix` in one game whose license allows it
- [ ] Extract text into a translator-friendly format
- [ ] Later: rewrite selected resource-heavy open-source desktop apps in Rust, measuring before claiming any gain

## No game files

This repository will not include game files, game assets, extracted game text, or translated scripts taken from a game. Anyone using the tools needs their own copy of the game.

The workflow `prepare-unitypy.yml` packages UnityPy for offline use in future text extraction work. It contains no game data.

## License

[MIT](LICENSE). A rewrite that ports code from a project under a different license (for example GPL) has to follow that license and will be kept separate.

## Feedback

Bug reports with example strings are welcome through GitHub Issues.

## عن المشروع

هدفي أن تظهر العربية في الألعاب بشكل صحيح. البداية أداة arfix لإصلاح ظهور النص العربي، وخطوتي القادمة أدوات تساعد في استخراج النص وترجمته. المشروع في بدايته، وأرحّب بأي ملاحظة أو مثال لنص يظهر بشكل خاطئ.
